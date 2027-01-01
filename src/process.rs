//! Child processes and signals: `spawn`, `system`, `` ` ``, `IO.popen`, `fork`,
//! `exec`, the `Process` module, `Signal` and `trap`.

use crate::builtins::{
    errno_class, raise_exc, raise_exc_with, set_last_status, strerror_text, to_int, type_name_for,
};
use crate::host::{call_proc, io_id, with_host, RKey};
use crate::io::{self, errno_error, last_errno, Mode, Stream};
use crate::thread;
use fusevm::Value;
use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::io::RawFd;
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

// ---- Commands -----------------------------------------------------------------

/// Where one of the child's descriptors goes.
#[derive(Clone)]
enum Redirect {
    /// A descriptor of this process.
    Fd(RawFd),
    /// A descriptor of the child, as redirected so far.
    Child(RawFd),
    Open(String, Mode),
    Close,
}

/// A parsed command: environment changes, the program and its arguments, and
/// the options it runs with.
pub struct ProcessCommand {
    env: Vec<(String, Option<OsString>)>,
    /// The program and its arguments. One element holding the whole line when
    /// it goes through `/bin/sh -c`.
    argv: Vec<OsString>,
    /// `argv[0]` as the program sees it (`[program, argv0]`).
    arg0: Option<OsString>,
    shell: bool,
    chdir: Option<OsString>,
    exception: bool,
    redirects: Vec<(RawFd, Redirect)>,
    umask: Option<libc::mode_t>,
    pgroup: Option<libc::pid_t>,
    clear_env: bool,
}

/// A String argument of a process call, as the exact bytes the OS receives,
/// or MRI's implicit-conversion TypeError.
fn command_arg(v: &Value) -> Result<OsString, String> {
    match with_host(|h| h.as_str(v).map(|_| h.string_bytes(v))) {
        Some(bytes) => Ok(OsString::from_vec(bytes)),
        None if crate::builtins::defines_own(v, "to_path")
            || crate::builtins::defines_own(v, "to_str") =>
        {
            io::path_arg(v).map(OsString::from)
        }
        None => Err(raise_exc(
            "TypeError",
            &format!("no implicit conversion of {} into String", type_name_for(v)),
        )),
    }
}

/// The Errno exception for a command that could not be executed:
/// `No such file or directory - prog`.
fn exec_error(prog: &str, code: i32) -> String {
    raise_exc_with(
        errno_class(code).unwrap_or("SystemCallError"),
        &format!("{} - {prog}", strerror_text(code)),
        &[("errno", Value::Int(i64::from(code)))],
    )
}

/// The descriptor a redirection key or target names.
fn redirect_fd(v: &Value) -> Result<Option<RawFd>, String> {
    if let Value::Int(fd) = v {
        if *fd < 0 {
            return Err(raise_exc("ArgumentError", "negative file descriptor"));
        }
        return Ok(Some(*fd as RawFd));
    }
    if io_id(v).is_some() {
        io::flush(v)?;
        return io::fileno(v).map(Some);
    }
    Ok(with_host(|h| h.as_symbol(v)).and_then(|s| standard_fd(&s)))
}

fn standard_fd(name: &str) -> Option<RawFd> {
    match name {
        "in" => Some(0),
        "out" => Some(1),
        "err" => Some(2),
        _ => None,
    }
}

/// The target of a redirection of the child's descriptor `fd`
/// (`check_exec_redirect`).
fn redirect_target(fd: RawFd, v: &Value) -> Result<Redirect, String> {
    if let Some(n) = redirect_fd(v)? {
        return Ok(Redirect::Fd(n));
    }
    let mode_for = |fd: RawFd| if fd == 0 { "r" } else { "w" };
    if let Some(s) = with_host(|h| h.as_symbol(v)) {
        if s == "close" {
            return Ok(Redirect::Close);
        }
        return Err(raise_exc(
            "ArgumentError",
            &format!("wrong exec redirect symbol: {s}"),
        ));
    }
    if let Some(items) = with_host(|h| h.as_array(v)) {
        let is_child = items
            .first()
            .and_then(|f| with_host(|h| h.as_symbol(f)))
            .is_some_and(|s| s == "child");
        if is_child {
            let target = items.get(1).cloned().unwrap_or(Value::Undef);
            return match redirect_fd(&target)? {
                Some(n) => Ok(Redirect::Child(n)),
                None => Err(raise_exc("ArgumentError", "wrong exec redirect action")),
            };
        }
        let path = io::path_at(&items, 0)?;
        let mode = match items.get(1) {
            Some(_) => io::mode_from_args(&items[1..])?,
            None => Mode::read_only(),
        };
        return Ok(Redirect::Open(path, mode));
    }
    if with_host(|h| h.as_str(v)).is_some() || crate::builtins::defines_own(v, "to_path") {
        return Ok(Redirect::Open(io::path_arg(v)?, Mode::parse(mode_for(fd))?));
    }
    if crate::builtins::defines_own(v, "to_io") {
        let io = io::to_io(v)?;
        return redirect_target(fd, &io);
    }
    Err(raise_exc("ArgumentError", "wrong exec redirect action"))
}

impl ProcessCommand {
    /// Parse `[env,] command... [, options]` (process.c `rb_exec_getargs`).
    /// A single command string runs through `/bin/sh -c` only when it needs a
    /// shell — a metacharacter, a leading `NAME=value`, or a shell reserved word
    /// or special builtin first (`rb_exec_fillarg`); otherwise it is split on
    /// whitespace and executed directly, so a missing program is ENOENT, not
    /// sh's exit 127. `from_array` is `IO.popen([...])`, which never uses one.
    pub fn parse(args: &[Value], from_array: bool) -> Result<Self, String> {
        let mut cmd = Self {
            env: Vec::new(),
            argv: Vec::new(),
            arg0: None,
            shell: false,
            chdir: None,
            exception: false,
            redirects: Vec::new(),
            umask: None,
            pgroup: None,
            clear_env: false,
        };
        let mut args = args;
        if let Some(map) = args.first().and_then(|a| with_host(|h| h.as_hash(a))) {
            for (k, v) in map {
                let key = match k {
                    RKey::Str(s) | RKey::ByteStr(s, _) => s,
                    _ => return Err(raise_exc("TypeError", "no implicit conversion into String")),
                };
                let val = match v {
                    Value::Undef => None,
                    v => Some(command_arg(&v)?),
                };
                cmd.env.push((key, val));
            }
            args = &args[1..];
        }
        if let Some(opts) = args
            .last()
            .filter(|a| with_host(|h| h.as_hash(a)).is_some())
        {
            cmd.set_options(opts)?;
            args = &args[..args.len() - 1];
        }
        if args.is_empty() {
            return Err(raise_exc(
                "ArgumentError",
                "wrong number of arguments (given 0, expected 1+)",
            ));
        }
        // `[program, argv0]` in place of the program.
        let named = with_host(|h| h.as_array(&args[0])).filter(|p| p.len() == 2);
        let mut strs = Vec::with_capacity(args.len());
        match &named {
            Some(pair) => {
                strs.push(command_arg(&pair[0])?);
                cmd.arg0 = Some(command_arg(&pair[1])?);
            }
            None => strs.push(command_arg(&args[0])?),
        }
        for a in &args[1..] {
            strs.push(command_arg(a)?);
        }
        if strs.len() > 1 || named.is_some() || from_array {
            cmd.argv = strs;
            return Ok(cmd);
        }
        let bytes = strs[0].as_bytes();
        let line = &bytes[bytes.iter().take_while(|b| b.is_ascii_whitespace()).count()..];
        cmd.shell = needs_shell(line);
        cmd.argv = if cmd.shell {
            vec![OsString::from_vec(line.to_vec())]
        } else {
            line.split(u8::is_ascii_whitespace)
                .filter(|w| !w.is_empty())
                .map(|w| OsString::from_vec(w.to_vec()))
                .collect()
        };
        Ok(cmd)
    }

    fn set_options(&mut self, opts: &Value) -> Result<(), String> {
        let pairs = crate::builtins::hash_pairs(opts);
        for (key, v) in pairs {
            // A redirection: one descriptor, or an Array of them.
            let fds = match with_host(|h| h.as_array(&key)) {
                Some(keys) => {
                    let mut fds = Vec::new();
                    for k in &keys {
                        match redirect_fd(k)? {
                            Some(fd) => fds.push(fd),
                            None => {
                                return Err(raise_exc(
                                    "ArgumentError",
                                    "wrong exec redirect action",
                                ))
                            }
                        }
                    }
                    fds
                }
                None => redirect_fd(&key)?.into_iter().collect(),
            };
            if let Some((first, rest)) = fds.split_first() {
                let target = redirect_target(*first, &v)?;
                self.redirects.push((*first, target.clone()));
                for fd in rest {
                    // The others share the first one's open file.
                    let shared = match &target {
                        Redirect::Open(..) => Redirect::Child(*first),
                        t => t.clone(),
                    };
                    self.redirects.push((*fd, shared));
                }
                continue;
            }
            let Some(name) = with_host(|h| h.as_symbol(&key)) else {
                return Err(raise_exc("ArgumentError", "wrong exec redirect action"));
            };
            let truthy = with_host(|h| h.truthy(&v));
            match name.as_str() {
                "exception" => self.exception = truthy,
                "chdir" => self.chdir = Some(command_arg(&v)?),
                "umask" => self.umask = Some(to_int(&v)? as libc::mode_t),
                "unsetenv_others" => self.clear_env = truthy,
                "pgroup" => {
                    self.pgroup = match &v {
                        Value::Bool(true) => Some(0),
                        Value::Int(n) if *n >= 0 => Some(*n as libc::pid_t),
                        Value::Int(n) => {
                            return Err(raise_exc(
                                "ArgumentError",
                                &format!("negative process group ID : {n}"),
                            ))
                        }
                        _ => None,
                    }
                }
                // Descriptors are close-on-exec here, which is what it asks.
                "close_others" | "new_pgroup" => {}
                _ => {
                    return Err(raise_exc(
                        "ArgumentError",
                        &format!("wrong exec option symbol: {name}"),
                    ))
                }
            }
        }
        Ok(())
    }

    /// The program name an exec failure reports.
    fn prog(&self) -> String {
        self.argv
            .first()
            .map_or_else(String::new, |p| p.to_string_lossy().into_owned())
    }

    /// The `Command` for this line and the descriptors its redirections hold
    /// open here until it has started.
    fn build(&self) -> Result<(Command, HeldFds), String> {
        let mut cmd = if self.shell {
            let mut c = Command::new("/bin/sh");
            c.arg("-c").arg(&self.argv[0]);
            c
        } else {
            let Some((prog, rest)) = self.argv.split_first() else {
                return Err(exec_error("", libc::ENOENT));
            };
            let mut c = Command::new(prog);
            c.args(rest);
            c
        };
        if let Some(a) = &self.arg0 {
            cmd.arg0(a);
        }
        if self.clear_env {
            cmd.env_clear();
        }
        for (k, v) in &self.env {
            match v {
                Some(v) => cmd.env(k, v),
                None => cmd.env_remove(k),
            };
        }
        if let Some(dir) = &self.chdir {
            cmd.current_dir(dir);
        }
        // Sources are copied out of the way of the targets first, so a swap
        // (`out: :err, err: :out`) reads the originals.
        let mut held = HeldFds::default();
        let mut plan: Vec<(RawFd, Redirect)> = Vec::new();
        for (to, r) in &self.redirects {
            let source = match r {
                Redirect::Fd(fd) => held.hold(*fd)?,
                Redirect::Open(path, mode) => {
                    let base = self.chdir.as_ref().map(std::path::PathBuf::from);
                    let full = base.unwrap_or_default().join(path);
                    let fd = io::sys_open(&full.to_string_lossy(), mode).map_err(|_| {
                        exec_error(path, last_errno_of_pending().unwrap_or(libc::ENOENT))
                    })?;
                    let copy = held.hold(fd);
                    // SAFETY: opened above; `held` has its own copy.
                    unsafe { libc::close(fd) };
                    copy?
                }
                other => {
                    plan.push((*to, other.clone()));
                    continue;
                }
            };
            plan.push((*to, Redirect::Fd(source)));
        }
        // `[:child, fd]` refers to the redirected descriptors, so it goes last.
        plan.sort_by_key(|(_, r)| matches!(r, Redirect::Child(_)));
        let (umask, pgroup) = (self.umask, self.pgroup);
        // SAFETY: only async-signal-safe calls between fork and exec.
        unsafe {
            cmd.pre_exec(move || {
                let check = |r: libc::c_int| match r {
                    -1 => Err(std::io::Error::last_os_error()),
                    _ => Ok(()),
                };
                for (to, r) in &plan {
                    match r {
                        Redirect::Fd(from) | Redirect::Child(from) => {
                            check(libc::dup2(*from, *to))?;
                        }
                        _ => {
                            libc::close(*to);
                        }
                    }
                }
                if let Some(m) = umask {
                    libc::umask(m);
                }
                if let Some(g) = pgroup {
                    check(libc::setpgid(0, g))?;
                }
                Ok(())
            });
        }
        Ok((cmd, held))
    }

    /// Start the command and answer its pid.
    fn start(&self) -> Result<libc::pid_t, String> {
        let (mut cmd, held) = self.build()?;
        io::flush_all();
        let child = cmd.spawn();
        drop(held);
        match child {
            Ok(c) => Ok(c.id() as libc::pid_t),
            Err(e) => Err(exec_error(
                &self.prog(),
                e.raw_os_error().unwrap_or(libc::ENOENT),
            )),
        }
    }
}

/// The errno of the exception just raised by a failed open.
fn last_errno_of_pending() -> Option<i32> {
    let exc = with_host(|h| h.take_pending_exc())?;
    match with_host(|h| h.ivar_of(&exc, "errno")) {
        Value::Int(n) => Some(n as i32),
        _ => None,
    }
}

/// Close-on-exec copies of descriptors, closed when dropped.
#[derive(Default)]
struct HeldFds(Vec<RawFd>);

impl HeldFds {
    fn hold(&mut self, fd: RawFd) -> Result<RawFd, String> {
        // SAFETY: duplicates a descriptor; an invalid one is reported.
        let copy = unsafe { libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 64) };
        if copy < 0 {
            return Err(errno_error(last_errno(), "", None));
        }
        self.0.push(copy);
        Ok(copy)
    }
}

impl Drop for HeldFds {
    fn drop(&mut self) {
        for fd in &self.0 {
            // SAFETY: owned copies.
            unsafe { libc::close(*fd) };
        }
    }
}

/// Whether a one-string command must go through `/bin/sh` (`rb_exec_fillarg`).
fn needs_shell(line: &[u8]) -> bool {
    const META: &[u8] = b"*?{}[]<>()~&|\\$;'`\"\n#";
    const SHELL_WORDS: &[&str] = &[
        "case", "do", "done", "elif", "else", "esac", "fi", "for", "if", "in", "then", "until",
        "while", "!", ".", ":", "break", "continue", "eval", "exec", "exit", "export", "readonly",
        "return", "set", "shift", "times", "trap", "unset",
    ];
    if line.iter().any(|b| META.contains(b)) {
        return true;
    }
    let first = line
        .split(u8::is_ascii_whitespace)
        .next()
        .unwrap_or_default();
    first.contains(&b'=') || SHELL_WORDS.iter().any(|w| w.as_bytes() == first)
}

/// Wait for a child, letting other threads run and taking interrupts. `None`
/// when there was none to report (`WNOHANG`, or the wait was unwound).
fn waitpid(pid: libc::pid_t, flags: i32) -> Result<Option<(libc::pid_t, i32)>, String> {
    loop {
        if thread::poll_interrupts()? {
            return Ok(None);
        }
        let (got, status, code) = thread::interruptible(|| {
            let mut status = 0;
            // SAFETY: `status` is written by the call.
            let got = unsafe { libc::waitpid(pid, &mut status, flags) };
            (got, status, last_errno())
        });
        match got {
            0 => return Ok(None),
            -1 if code == libc::EINTR => {}
            -1 => return Err(errno_error(code, "", None)),
            got => return Ok(Some((got, status))),
        }
    }
}

/// Wait for one child and record it as `$?`.
pub fn wait_child(pid: libc::pid_t) -> Result<Option<i32>, String> {
    let r = waitpid(pid, 0)?;
    if let Some((pid, status)) = r {
        set_last_status(pid as u32, status);
    }
    Ok(r.map(|(_, s)| s))
}

/// Record the outcome of a command that could not be executed at all: MRI's
/// forked child exits 127 when its `exec` fails.
fn set_exec_failed_status() {
    set_last_status(0, 127 << 8);
}

/// `` Kernel#` `` (also `%x(…)` and `` <<`CMD` ``): run the command with stdin
/// and stderr inherited, answer its standard output, and set `$?`.
pub fn backtick(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err(raise_exc(
            "ArgumentError",
            &format!(
                "wrong number of arguments (given {}, expected 1)",
                args.len()
            ),
        ));
    }
    let mut cmd = ProcessCommand::parse(args, false)?;
    let (r, w) = io::sys_pipe()?;
    cmd.redirects.push((1, Redirect::Fd(w)));
    let started = cmd.start();
    // SAFETY: the child has its own copy of the write end.
    unsafe { libc::close(w) };
    let out = io::alloc(Stream::new(r, &Mode::read_only(), None, "IO"));
    let pid = match started {
        Ok(pid) => pid,
        Err(e) => {
            io::close(&out)?;
            set_exec_failed_status();
            return Err(e);
        }
    };
    let bytes = io::read_all(&out);
    io::close(&out)?;
    let bytes = bytes?;
    wait_child(pid)?;
    Ok(with_host(|h| h.new_utf8_from_bytes(bytes)))
}

/// `Kernel#system`: true for exit 0, false for any other finish, nil when it
/// could not run; with `exception: true` the last two raise instead.
pub fn system(args: &[Value]) -> Result<Value, String> {
    let cmd = ProcessCommand::parse(args, false)?;
    let pid = match cmd.start() {
        Ok(pid) => pid,
        Err(e) => {
            set_exec_failed_status();
            if cmd.exception {
                return Err(e);
            }
            with_host(|h| h.take_pending_exc());
            return Ok(Value::Undef);
        }
    };
    let Some(status) = wait_child(pid)? else {
        return Ok(Value::Undef);
    };
    if status == 0 {
        return Ok(Value::Bool(true));
    }
    if cmd.exception {
        let line = args
            .iter()
            .filter_map(|a| with_host(|h| h.as_str(a)))
            .collect::<Vec<_>>()
            .join(" ");
        return Err(raise_exc(
            "RuntimeError",
            &format!(
                "Command failed with{}: {line}",
                crate::builtins::wait_status_message(status)
            ),
        ));
    }
    Ok(Value::Bool(false))
}

/// `Kernel#spawn` / `Process.spawn`: the child's pid.
pub fn spawn(args: &[Value]) -> Result<Value, String> {
    let pid = ProcessCommand::parse(args, false)?.start()?;
    Ok(Value::Int(i64::from(pid)))
}

/// `Kernel#exec`: only returns to report a failure.
pub fn exec(args: &[Value]) -> Result<Value, String> {
    let cmd = ProcessCommand::parse(args, false)?;
    let (mut c, _held) = cmd.build()?;
    io::flush_all();
    let e = c.exec();
    Err(exec_error(
        &cmd.prog(),
        e.raw_os_error().unwrap_or(libc::ENOENT),
    ))
}

/// `IO.popen([env,] cmd, mode = "r", **opts)`: a stream over the child's
/// standard input and output. `cmd` is a line, an Array of words, or `"-"` to
/// fork.
pub fn popen(args: &[Value], block: Option<&Value>) -> Result<Option<Value>, String> {
    let (positional, opts) = io::split_opts(args);
    let (env, positional) = match positional.split_first() {
        Some((e, rest)) if with_host(|h| h.as_hash(e)).is_some() => (Some(e.clone()), rest),
        _ => (None, positional),
    };
    let Some(command) = positional.first() else {
        return Err(raise_exc(
            "ArgumentError",
            "wrong number of arguments (given 0, expected 1+)",
        ));
    };
    // The stream's own options stay here; the rest are the child's.
    let mut mode_args = positional[1..].to_vec();
    let mut child_opts = indexmap::IndexMap::new();
    let mut io_opts = indexmap::IndexMap::new();
    for (k, v) in opts
        .and_then(|o| with_host(|h| h.as_hash(&o)))
        .into_iter()
        .flatten()
    {
        const STREAM_OPTIONS: &[&str] = &[
            "mode",
            "flags",
            "external_encoding",
            "internal_encoding",
            "encoding",
            "textmode",
            "binmode",
            "autoclose",
        ];
        match &k {
            RKey::Sym(s) if STREAM_OPTIONS.contains(&s.as_str()) => io_opts.insert(k, v),
            _ => child_opts.insert(k, v),
        };
    }
    if !io_opts.is_empty() {
        mode_args.push(with_host(|h| h.new_hash(io_opts)));
    }
    let mode = io::mode_from_args(&mode_args)?;
    let mut words: Vec<Value> = env.into_iter().collect();
    let array = with_host(|h| h.as_array(command));
    let from_array = array.is_some();
    match array {
        Some(items) => words.extend(items),
        None => words.push(command.clone()),
    }
    // Options may also end the command Array itself.
    if !child_opts.is_empty() {
        words.push(with_host(|h| h.new_hash(child_opts)));
    }
    let forks = with_host(|h| h.as_str(command)).as_deref() == Some("-");
    let access = mode.flags & libc::O_ACCMODE;
    let from_child = if access != libc::O_WRONLY {
        Some(io::sys_pipe()?)
    } else {
        None
    };
    let to_child = if access != libc::O_RDONLY {
        Some(io::sys_pipe()?)
    } else {
        None
    };
    let mut ends = Vec::new();
    if let Some((_, w)) = from_child {
        ends.push((1, w));
    }
    if let Some((r, _)) = to_child {
        ends.push((0, r));
    }
    let started = if forks {
        io::flush_all();
        match thread::fork_process() {
            0 => {
                crate::host::after_fork();
                for (to, from) in &ends {
                    // SAFETY: both descriptors are open.
                    unsafe { libc::dup2(*from, *to) };
                }
                let Some(b) = block else { return Ok(None) };
                let r = call_proc(b, &[Value::Undef]);
                crate::host::finish_child(r);
            }
            -1 => Err(errno_error(last_errno(), "", None)),
            pid => Ok(pid),
        }
    } else {
        let mut cmd = ProcessCommand::parse(&words, from_array)?;
        let mut plan: Vec<(RawFd, Redirect)> = ends
            .iter()
            .map(|(to, from)| (*to, Redirect::Fd(*from)))
            .collect();
        plan.append(&mut cmd.redirects);
        // `err: [:child, :out]` means the pipe.
        cmd.redirects = plan;
        cmd.start()
    };
    let close = |fd: RawFd| {
        // SAFETY: a pipe end created above and not handed on.
        unsafe { libc::close(fd) };
    };
    ends.iter().for_each(|(_, fd)| close(*fd));
    let pid = match started {
        Ok(pid) => pid,
        Err(e) => {
            from_child.iter().for_each(|(r, _)| close(*r));
            to_child.iter().for_each(|(_, w)| close(*w));
            return Err(e);
        }
    };
    let (fd, write_fd) = match (from_child, to_child) {
        (Some((r, _)), Some((_, w))) => (r, Some(w)),
        (Some((r, _)), None) => (r, None),
        (None, Some((_, w))) => (w, None),
        (None, None) => unreachable!("a mode reads or writes"),
    };
    let mut stream = Stream::new(fd, &mode, None, "IO");
    stream.write_fd = write_fd;
    stream.pid = Some(pid);
    stream.set_sync(true);
    Ok(Some(io::alloc(stream)))
}

/// `Kernel#fork`: the child's pid here; nil, or the block and then the end of
/// the program, in the child.
pub fn fork(block: Option<Value>) -> Result<Value, String> {
    io::flush_all();
    match thread::fork_process() {
        -1 => Err(errno_error(last_errno(), "", None)),
        0 => {
            crate::host::after_fork();
            match block {
                None => Ok(Value::Undef),
                Some(b) => {
                    let r = call_proc(&b, &[]);
                    crate::host::finish_child(r)
                }
            }
        }
        pid => Ok(Value::Int(i64::from(pid))),
    }
}

/// The `Process` module functions this module owns.
pub fn process_method(
    name: &str,
    args: &[Value],
    block: Option<Value>,
) -> Option<Result<Value, String>> {
    let int = |i: usize, default: i64| match args.get(i) {
        None | Some(Value::Undef) => Ok(default),
        Some(v) => to_int(v),
    };
    let id = |n: i64| Ok(Value::Int(n));
    let checked = |r: i64| {
        if r == -1 {
            Err(errno_error(last_errno(), "", None))
        } else {
            Ok(Value::Int(r))
        }
    };
    // SAFETY (every `libc` call below): plain calls taking and returning
    // integers.
    Some(match name {
        "fork" => fork(block),
        "spawn" => spawn(args),
        "exec" => exec(args),
        "wait" | "waitpid" | "wait2" | "waitpid2" => (|| {
            let (pid, flags) = (int(0, -1)?, int(1, 0)?);
            let Some((pid, status)) = waitpid(pid as libc::pid_t, flags as i32)? else {
                return Ok(Value::Undef);
            };
            set_last_status(pid as u32, status);
            let pid = Value::Int(i64::from(pid));
            Ok(if name.ends_with('2') {
                with_host(|h| {
                    let st = h.get_global("?");
                    h.new_array(vec![pid, st])
                })
            } else {
                pid
            })
        })(),
        "waitall" => (|| {
            let mut all = Vec::new();
            loop {
                match waitpid(-1, 0) {
                    Ok(Some((pid, status))) => {
                        set_last_status(pid as u32, status);
                        all.push(with_host(|h| {
                            let st = h.get_global("?");
                            h.new_array(vec![Value::Int(i64::from(pid)), st])
                        }));
                    }
                    Ok(None) => break,
                    Err(e) => {
                        let none_left = last_errno_of_pending() == Some(libc::ECHILD);
                        if none_left {
                            break;
                        }
                        return Err(e);
                    }
                }
            }
            Ok(with_host(|h| h.new_array(all)))
        })(),
        "kill" => kill(args),
        "uid" => id(i64::from(unsafe { libc::getuid() })),
        "euid" => id(i64::from(unsafe { libc::geteuid() })),
        "gid" => id(i64::from(unsafe { libc::getgid() })),
        "egid" => id(i64::from(unsafe { libc::getegid() })),
        "getpgrp" => id(i64::from(unsafe { libc::getpgrp() })),
        "getpgid" => int(0, 0).and_then(|p| checked(i64::from(unsafe { libc::getpgid(p as i32) }))),
        "getsid" => int(0, 0).and_then(|p| checked(i64::from(unsafe { libc::getsid(p as i32) }))),
        "setsid" => checked(i64::from(unsafe { libc::setsid() })),
        "setpgrp" => checked(i64::from(unsafe { libc::setpgid(0, 0) })),
        "setpgid" => (|| {
            let (p, g) = (int(0, 0)?, int(1, 0)?);
            checked(i64::from(unsafe { libc::setpgid(p as i32, g as i32) }))
        })(),
        "getpriority" => (|| {
            let (which, who) = (int(0, 0)?, int(1, 0)?);
            #[allow(clippy::unnecessary_cast)] // the first type differs by platform
            let p = unsafe { libc::getpriority(which as _, who as libc::id_t) };
            Ok(Value::Int(i64::from(p)))
        })(),
        "daemon" => (|| {
            io::flush_all();
            let truthy = |i: usize| args.get(i).is_some_and(|v| with_host(|h| h.truthy(v)));
            match thread::fork_process() {
                -1 => return Err(errno_error(last_errno(), "", None)),
                0 => crate::host::after_fork(),
                _ => unsafe { libc::_exit(0) },
            }
            unsafe { libc::setsid() };
            if !truthy(0) {
                let _ = std::env::set_current_dir("/");
            }
            if !truthy(1) {
                let mode = Mode {
                    flags: libc::O_RDWR,
                    ..Mode::read_only()
                };
                let null = io::sys_open("/dev/null", &mode)?;
                for fd in 0..3 {
                    unsafe { libc::dup2(null, fd) };
                }
            }
            Ok(Value::Int(0))
        })(),
        // `[user, system, children's user, children's system]`, for the prelude
        // to make a `Process::Tms` of.
        "__times" => {
            // SAFETY: `getrusage` fills the zeroed struct.
            let usage = |who: libc::c_int| unsafe {
                let mut u: libc::rusage = std::mem::zeroed();
                libc::getrusage(who, &mut u);
                #[allow(clippy::unnecessary_cast)] // `suseconds_t` differs by platform
                let secs = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 / 1e6;
                [
                    Value::Float(secs(u.ru_utime)),
                    Value::Float(secs(u.ru_stime)),
                ]
            };
            let all = [usage(libc::RUSAGE_SELF), usage(libc::RUSAGE_CHILDREN)].concat();
            Ok(with_host(|h| h.new_array(all)))
        }
        "getrlimit" => (|| {
            let which = match args.first() {
                Some(Value::Int(n)) => *n,
                Some(v) => match with_host(|h| h.to_s(v)).as_str() {
                    "NOFILE" => libc::RLIMIT_NOFILE as i64,
                    "CORE" => libc::RLIMIT_CORE as i64,
                    "CPU" => libc::RLIMIT_CPU as i64,
                    "DATA" => libc::RLIMIT_DATA as i64,
                    "FSIZE" => libc::RLIMIT_FSIZE as i64,
                    "NPROC" => libc::RLIMIT_NPROC as i64,
                    "STACK" => libc::RLIMIT_STACK as i64,
                    "AS" => libc::RLIMIT_AS as i64,
                    other => {
                        return Err(raise_exc(
                            "ArgumentError",
                            &format!("invalid resource name: {other}"),
                        ))
                    }
                },
                None => 0,
            };
            // SAFETY: `getrlimit` fills the zeroed struct.
            let (r, lim) = unsafe {
                let mut lim: libc::rlimit = std::mem::zeroed();
                (libc::getrlimit(which as _, &mut lim), lim)
            };
            if r != 0 {
                return Err(errno_error(last_errno(), "", Some("getrlimit")));
            }
            Ok(with_host(|h| {
                let [soft, hard] =
                    [lim.rlim_cur, lim.rlim_max].map(|n| h.new_bigint(num_bigint::BigInt::from(n)));
                h.new_array(vec![soft, hard])
            }))
        })(),
        "argv0" => Ok(with_host(|h| h.get_global("0"))),
        "setproctitle" => Ok(args.first().cloned().unwrap_or(Value::Undef)),
        "warmup" => Ok(Value::Bool(true)),
        _ => return None,
    })
}

// ---- Signals ------------------------------------------------------------------

/// The signals of this platform by number, in `Signal.list` order.
const SIGNALS: &[(i32, &str)] = &[
    (libc::SIGHUP, "HUP"),
    (libc::SIGINT, "INT"),
    (libc::SIGQUIT, "QUIT"),
    (libc::SIGILL, "ILL"),
    (libc::SIGTRAP, "TRAP"),
    (libc::SIGABRT, "ABRT"),
    #[cfg(target_os = "macos")]
    (7, "EMT"),
    (libc::SIGFPE, "FPE"),
    (libc::SIGKILL, "KILL"),
    (libc::SIGBUS, "BUS"),
    (libc::SIGSEGV, "SEGV"),
    (libc::SIGSYS, "SYS"),
    (libc::SIGPIPE, "PIPE"),
    (libc::SIGALRM, "ALRM"),
    (libc::SIGTERM, "TERM"),
    (libc::SIGURG, "URG"),
    (libc::SIGSTOP, "STOP"),
    (libc::SIGTSTP, "TSTP"),
    (libc::SIGCONT, "CONT"),
    (libc::SIGCHLD, "CHLD"),
    (libc::SIGTTIN, "TTIN"),
    (libc::SIGTTOU, "TTOU"),
    (libc::SIGIO, "IO"),
    (libc::SIGXCPU, "XCPU"),
    (libc::SIGXFSZ, "XFSZ"),
    (libc::SIGVTALRM, "VTALRM"),
    (libc::SIGPROF, "PROF"),
    (libc::SIGWINCH, "WINCH"),
    (libc::SIGUSR1, "USR1"),
    (libc::SIGUSR2, "USR2"),
    #[cfg(target_os = "macos")]
    (29, "INFO"),
];

/// The name of signal `sig`, without its `SIG`.
pub fn signal_name(sig: i32) -> Option<&'static str> {
    SIGNALS.iter().find(|(n, _)| *n == sig).map(|(_, s)| *s)
}

/// The number a signal's name (`"INT"`, `"SIGINT"`, `:INT`) or number names;
/// `EXIT` is 0.
pub fn signal_number(v: &Value) -> Result<i32, String> {
    if let Value::Int(n) = v {
        if !(0..64).contains(n) {
            return Err(raise_exc(
                "ArgumentError",
                &format!("invalid signal number ({n})"),
            ));
        }
        return Ok(*n as i32);
    }
    let name = match with_host(|h| h.as_symbol(v).or_else(|| h.as_str(v))) {
        Some(n) => n,
        None => {
            return Err(raise_exc(
                "ArgumentError",
                &format!("bad signal type {}", with_host(|h| h.class_of(v))),
            ))
        }
    };
    let bare = name.strip_prefix("SIG").unwrap_or(&name);
    match bare {
        "EXIT" => return Ok(0),
        "CLD" => return Ok(libc::SIGCHLD),
        "IOT" => return Ok(libc::SIGABRT),
        _ => {}
    }
    SIGNALS
        .iter()
        .find(|(_, s)| *s == bare)
        .map(|(n, _)| *n)
        .ok_or_else(|| raise_exc("ArgumentError", &format!("unsupported signal 'SIG{bare}'")))
}

/// `Signal.list`: names to numbers, `EXIT` first.
pub fn signal_list() -> Value {
    let map = std::iter::once(("EXIT", 0))
        .chain(SIGNALS.iter().map(|(n, s)| (*s, *n)))
        .chain([("CLD", libc::SIGCHLD), ("IOT", libc::SIGABRT)])
        .map(|(s, n)| (RKey::Str(s.to_string()), Value::Int(i64::from(n))))
        .collect();
    with_host(|h| h.new_hash(map))
}

/// The signals the interpreter turns into a `SignalException` on its own.
const RAISING: &[i32] = &[
    libc::SIGHUP,
    libc::SIGINT,
    libc::SIGTERM,
    libc::SIGQUIT,
    libc::SIGALRM,
    libc::SIGUSR1,
    libc::SIGUSR2,
];

/// Catch the raising signals for a program run as a script. An ignored signal
/// stays ignored (`nohup`).
pub fn install_default_handlers() {
    for sig in RAISING {
        // SAFETY: reads the current disposition into the zeroed struct.
        let ignored = unsafe {
            let mut old: libc::sigaction = std::mem::zeroed();
            libc::sigaction(*sig, std::ptr::null(), &mut old);
            old.sa_sigaction == libc::SIG_IGN
        };
        if !ignored {
            thread::catch_signal(*sig);
        }
    }
}

/// How many traps run Ruby code: a program waiting for one is not deadlocked.
static TRAPS: AtomicUsize = AtomicUsize::new(0);

pub fn any_traps() -> bool {
    TRAPS.load(SeqCst) > 0
}

/// `trap(signal, command)` / `trap(signal) { |signo| … }`: the previous
/// handler.
pub fn trap(args: &[Value], block: Option<Value>) -> Result<Value, String> {
    let given = args.len();
    if given == 0 || given > 2 {
        return Err(raise_exc(
            "ArgumentError",
            &format!("wrong number of arguments (given {given}, expected 1..2)"),
        ));
    }
    let sig = signal_number(&args[0])?;
    let name = signal_name(sig).unwrap_or("EXIT");
    const RESERVED: &[i32] = &[
        libc::SIGSEGV,
        libc::SIGBUS,
        libc::SIGILL,
        libc::SIGFPE,
        libc::SIGVTALRM,
    ];
    if RESERVED.contains(&sig) {
        return Err(raise_exc(
            "ArgumentError",
            &format!("can't trap reserved signal: SIG{name}"),
        ));
    }
    let handler = match (args.get(1), block) {
        (Some(h), _) => h.clone(),
        (None, Some(b)) => b,
        (None, None) => {
            return Err(raise_exc(
                "ArgumentError",
                "tried to create Proc object without a block",
            ))
        }
    };
    if matches!(sig, libc::SIGKILL | libc::SIGSTOP) {
        return Err(errno_error(libc::EINVAL, "", Some(&format!("SIG{name}"))));
    }
    let word = match &handler {
        Value::Undef => Some(String::new()),
        v => with_host(|h| h.as_str(v).or_else(|| h.as_symbol(v))),
    };
    enum Disposition {
        Default,
        Ignore,
        Run,
    }
    let what = match word.as_deref() {
        None => Disposition::Run,
        Some("" | "SIG_IGN" | "IGNORE") => Disposition::Ignore,
        Some("SIG_DFL" | "DEFAULT" | "SYSTEM_DEFAULT") => Disposition::Default,
        Some("EXIT") => Disposition::Run,
        Some(other) => return Err(raise_exc("ArgumentError", &format!("wrong trap - {other}"))),
    };
    let before = with_host(|h| h.traps.get(&sig).cloned());
    let old = before.unwrap_or_else(|| match sig {
        0 => Value::Undef,
        libc::SIGPIPE => with_host(|h| h.new_string("SYSTEM_DEFAULT".to_string())),
        _ => with_host(|h| h.new_string("DEFAULT".to_string())),
    });
    let runs = matches!(what, Disposition::Run);
    with_host(|h| match what {
        Disposition::Default => {
            h.traps.shift_remove(&sig);
        }
        _ => {
            h.traps.insert(sig, handler);
        }
    });
    TRAPS.store(
        with_host(|h| h.traps.keys().filter(|s| **s != 0).count()),
        SeqCst,
    );
    if sig != 0 {
        match what {
            _ if runs => thread::catch_signal(sig),
            Disposition::Ignore => thread::install_handler(sig, libc::SIG_IGN),
            _ if RAISING.contains(&sig) => thread::catch_signal(sig),
            _ if sig == libc::SIGPIPE => thread::install_handler(sig, libc::SIG_IGN),
            _ => thread::install_handler(sig, libc::SIG_DFL),
        }
    }
    Ok(old)
}

/// Act on a caught signal, on the main thread: the program's trap, or the
/// exception it raises by default.
pub fn deliver_signal(sig: i32) -> Result<(), String> {
    match with_host(|h| h.traps.get(&sig).cloned()) {
        Some(Value::Undef) => Ok(()),
        Some(v) if with_host(|h| h.as_str(&v)).is_some() => {
            match with_host(|h| h.to_s(&v)).as_str() {
                "EXIT" => Err(raise_exc_with(
                    "SystemExit",
                    "exit",
                    &[("status", Value::Int(0))],
                )),
                _ => Ok(()),
            }
        }
        Some(handler) => {
            crate::builtins::dispatch(&handler, "call", &[Value::Int(i64::from(sig))], None)
                .map(|_| ())
        }
        None => Err(signal_exception(sig)),
    }
}

/// Raise the `SignalException` (or `Interrupt`) for `sig`.
fn signal_exception(sig: i32) -> String {
    let (class, message) = match sig {
        libc::SIGINT => ("Interrupt", String::new()),
        _ => (
            "SignalException",
            format!("SIG{}", signal_name(sig).unwrap_or("EXIT")),
        ),
    };
    raise_exc_with(class, &message, &[("signo", Value::Int(i64::from(sig)))])
}

/// End the process as an uncaught `SignalException` does: by that signal.
pub fn die_by_signal(sig: i32) -> ! {
    thread::install_handler(sig, libc::SIG_DFL);
    // SAFETY: signals this process; `_exit` covers a signal that does not end
    // it.
    unsafe {
        libc::kill(libc::getpid(), sig);
        libc::usleep(100_000);
        libc::_exit(128 + sig)
    }
}

/// `Process.kill(signal, *pids)`: how many were signalled. A negative signal
/// goes to process groups. One this program catches is delivered before the
/// call returns.
pub fn kill(args: &[Value]) -> Result<Value, String> {
    if args.len() < 2 {
        return Err(raise_exc(
            "ArgumentError",
            &format!(
                "wrong number of arguments (given {}, expected 2+)",
                args.len()
            ),
        ));
    }
    let (sig, group) = match &args[0] {
        Value::Int(n) if *n < 0 => (signal_number(&Value::Int(-n))?, true),
        v => {
            let text = with_host(|h| h.as_symbol(v).or_else(|| h.as_str(v)));
            match text.as_deref().and_then(|s| s.strip_prefix('-')) {
                Some(s) => {
                    let s = with_host(|h| h.new_string(s.to_string()));
                    (signal_number(&s)?, true)
                }
                None => (signal_number(v)?, false),
            }
        }
    };
    for v in &args[1..] {
        let pid = to_int(v)? as libc::pid_t;
        let caught = with_host(|h| h.traps.contains_key(&sig)) || RAISING.contains(&sig);
        // SAFETY (here and below): `getpid` and `kill` take no pointers.
        if !group && sig != 0 && pid == unsafe { libc::getpid() } && caught {
            thread::post_signal(sig);
            thread::poll_interrupts()?;
            continue;
        }
        let target = if group { -pid } else { pid };
        if unsafe { libc::kill(target, sig) } != 0 {
            return Err(errno_error(last_errno(), "", None));
        }
    }
    Ok(Value::Int(args.len() as i64 - 1))
}
