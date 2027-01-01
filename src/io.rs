//! `IO` and `File` objects: descriptor-backed streams with their own read and
//! write buffers, and the class-level operations built on them.
//!
//! A stream lives in the host's `io_handles` table; the Ruby value holds only
//! its index. Reads that would block wait in [`crate::thread::wait_fd`], which
//! lets other Ruby threads run and stays interruptible (signals,
//! `Timeout.timeout`, `Thread#raise`).

use crate::builtins::{
    dispatch, io_printf_text, no_method_error, out_bytes, putc_text, puts_bytes, raise_exc,
    raise_exc_with, strerror_text, sym_opt, to_int, type_name_for,
};
use crate::host::{call_proc, has_pending_signal, io_id, with_host, IoCell, RubyHost};
use crate::transcode::{Codec, Unit};
use fusevm::Value;
use std::os::unix::io::RawFd;

/// Bytes read ahead of the program, consumed from the front.
#[derive(Default)]
pub struct ReadBuf {
    data: Vec<u8>,
    pos: usize,
}

impl ReadBuf {
    fn avail(&self) -> &[u8] {
        &self.data[self.pos..]
    }
    fn take(&mut self, n: usize) -> Vec<u8> {
        let n = n.min(self.avail().len());
        let out = self.data[self.pos..self.pos + n].to_vec();
        self.pos += n;
        if self.pos == self.data.len() {
            self.data.clear();
            self.pos = 0;
        }
        out
    }
    fn push(&mut self, bytes: &[u8]) {
        self.data.extend_from_slice(bytes);
    }
    /// `ungetc`/`ungetbyte`: put bytes back in front of the unread ones.
    fn unread(&mut self, bytes: &[u8]) {
        let rest = self.data.split_off(self.pos);
        self.data = bytes.to_vec();
        self.data.extend(rest);
        self.pos = 0;
    }
    fn clear(&mut self) {
        self.data.clear();
        self.pos = 0;
    }
}

/// One descriptor-backed `IO`/`File`.
pub struct Stream {
    /// The descriptor read from (and written to); -1 once closed.
    pub fd: RawFd,
    /// A separate descriptor written to (`IO.popen(cmd, "r+")`).
    pub write_fd: Option<RawFd>,
    pub readable: bool,
    pub writable: bool,
    pub path: Option<String>,
    /// A socket's address, as `inspect` shows it.
    pub address: Option<String>,
    pub class: &'static str,
    rbuf: ReadBuf,
    wbuf: Vec<u8>,
    sync: bool,
    /// External encoding (`None` is the default, UTF-8) and the one to
    /// transcode to on reading.
    external: Option<String>,
    internal: Option<String>,
    binmode: bool,
    /// The child process of `IO.popen`.
    pub pid: Option<i32>,
}

impl Stream {
    pub fn new(fd: RawFd, mode: &Mode, path: Option<String>, class: &'static str) -> Self {
        Stream {
            fd,
            write_fd: None,
            readable: mode.readable(),
            writable: mode.writable(),
            path,
            address: None,
            class,
            rbuf: ReadBuf::default(),
            wbuf: Vec::new(),
            sync: false,
            external: mode.external.clone(),
            internal: mode.internal.clone(),
            binmode: mode.binary,
            pid: None,
        }
    }
    pub fn closed(&self) -> bool {
        self.fd < 0
    }
    pub fn set_sync(&mut self, on: bool) {
        self.sync = on;
    }
    fn out_fd(&self) -> RawFd {
        self.write_fd.unwrap_or(self.fd)
    }
}

impl Drop for Stream {
    /// A stream its program never closed: what it wrote still reaches the file.
    fn drop(&mut self) {
        if !self.closed() && !self.wbuf.is_empty() {
            // SAFETY: a write from an initialized buffer.
            unsafe { libc::write(self.out_fd(), self.wbuf.as_ptr().cast(), self.wbuf.len()) };
        }
        if self.fd > 2 {
            // SAFETY: the stream owns its descriptors.
            unsafe { libc::close(self.fd) };
        }
        if let Some(w) = self.write_fd {
            // SAFETY: as above.
            unsafe { libc::close(w) };
        }
    }
}

/// Buffered output past this size goes to the descriptor at once.
const WRITE_BUFFER: usize = 64 * 1024;

/// A parsed open mode: the `open(2)` flags and the stream's encodings.
#[derive(Clone, Default)]
pub struct Mode {
    pub flags: libc::c_int,
    pub perm: u32,
    pub binary: bool,
    pub external: Option<String>,
    pub internal: Option<String>,
}

impl Mode {
    pub fn read_only() -> Self {
        Mode {
            flags: libc::O_RDONLY,
            perm: 0o666,
            ..Mode::default()
        }
    }
    pub fn write_only() -> Self {
        Mode {
            flags: libc::O_WRONLY,
            ..Mode::read_only()
        }
    }
    fn readable(&self) -> bool {
        self.flags & libc::O_ACCMODE != libc::O_WRONLY
    }
    fn writable(&self) -> bool {
        self.flags & libc::O_ACCMODE != libc::O_RDONLY
    }

    /// `rb_io_modestr_fmode`: `r`/`w`/`a`, then `b`, `t`, `+`, `x`, then
    /// `:ext[:int]`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let bad = || raise_exc("ArgumentError", &format!("invalid access mode {text}"));
        let (letters, encs) = match text.split_once(':') {
            Some((l, e)) => (l, Some(e)),
            None => (text, None),
        };
        let mut chars = letters.chars();
        let mut mode = Mode::read_only();
        let base = match chars.next() {
            Some('r') => 0,
            Some('w') => libc::O_CREAT | libc::O_TRUNC,
            Some('a') => libc::O_CREAT | libc::O_APPEND,
            _ => return Err(bad()),
        };
        let mut access = if base == 0 {
            libc::O_RDONLY
        } else {
            libc::O_WRONLY
        };
        let mut extra = 0;
        for c in chars {
            match c {
                'b' => mode.binary = true,
                't' if !mode.binary => {}
                '+' => access = libc::O_RDWR,
                'x' if letters.starts_with('w') => extra |= libc::O_EXCL,
                _ => return Err(bad()),
            }
        }
        mode.flags = base | access | extra;
        if let Some(e) = encs {
            mode.set_encodings(e)?;
        } else if mode.binary {
            mode.external = Some("ASCII-8BIT".to_string());
        }
        Ok(mode)
    }

    /// `ext[:int]`, with an optional `BOM|` in front of a UTF name.
    fn set_encodings(&mut self, text: &str) -> Result<(), String> {
        let (ext, int) = match text.split_once(':') {
            Some((e, i)) => (e, Some(i)),
            None => (text, None),
        };
        let ext = ext
            .strip_prefix("BOM|")
            .or_else(|| ext.strip_prefix("bom|"))
            .unwrap_or(ext);
        self.external = Some(encoding_name(ext)?);
        self.internal = match int {
            Some("-") | None => None,
            Some(i) => Some(encoding_name(i)?).filter(|i| Some(i) != self.external.as_ref()),
        };
        Ok(())
    }
}

/// The canonical name of the encoding `name` spells.
fn encoding_name(name: &str) -> Result<String, String> {
    match crate::host::encoding_info(name) {
        Some(info) => Ok(info.name.to_string()),
        None => Err(raise_exc(
            "ArgumentError",
            &format!("unknown encoding name - {name}"),
        )),
    }
}

/// An `Encoding` object's or a String's encoding name.
fn encoding_arg(v: &Value) -> Result<String, String> {
    let name = with_host(|h| h.to_s(v));
    encoding_name(&name)
}

/// The mode of an `open`-style call: `(mode = "r", perm = 0666, **opts)`, with
/// `args` starting at the mode.
pub fn mode_from_args(args: &[Value]) -> Result<Mode, String> {
    let (positional, opts) = split_opts(args);
    let opt = |name: &str| opts.as_ref().and_then(|o| sym_opt(o, name));
    let given = positional
        .first()
        .cloned()
        .filter(|v| !matches!(v, Value::Undef))
        .or_else(|| opt("mode"));
    let mut mode = match &given {
        None => Mode::read_only(),
        Some(Value::Int(flags)) => Mode {
            flags: *flags as libc::c_int,
            ..Mode::read_only()
        },
        Some(v) => Mode::parse(&string_arg(v)?)?,
    };
    if let Some(Value::Int(perm)) = positional.get(1).cloned().or_else(|| opt("perm")) {
        mode.perm = perm as u32;
    }
    if let Some(Value::Int(flags)) = opt("flags") {
        mode.flags |= flags as libc::c_int;
    }
    if opt("binmode").is_some_and(|v| with_host(|h| h.truthy(&v))) {
        mode.binary = true;
        mode.external
            .get_or_insert_with(|| "ASCII-8BIT".to_string());
    }
    if let Some(e) = opt("encoding").filter(|v| !matches!(v, Value::Undef)) {
        let text = with_host(|h| h.to_s(&e));
        mode.set_encodings(&text)?;
    }
    if let Some(e) = opt("external_encoding").filter(|v| !matches!(v, Value::Undef)) {
        mode.external = Some(encoding_arg(&e)?);
    }
    if let Some(e) = opt("internal_encoding").filter(|v| !matches!(v, Value::Undef)) {
        mode.internal = Some(encoding_arg(&e)?);
    }
    // `validate_enc_binmode`: text mode has to find line ends in the bytes.
    if mode.flags & libc::O_ACCMODE != libc::O_WRONLY
        && !mode.binary
        && mode.internal.is_none()
        && mode
            .external
            .as_deref()
            .is_some_and(|e| !crate::host::ascii_superset(e))
    {
        return Err(raise_exc(
            "ArgumentError",
            "ASCII incompatible encoding needs binmode",
        ));
    }
    Ok(mode)
}

/// Split a trailing options Hash off an argument list.
pub fn split_opts(args: &[Value]) -> (&[Value], Option<Value>) {
    match args.split_last() {
        Some((last, rest)) if with_host(|h| h.as_hash(last).is_some()) => {
            (rest, Some(last.clone()))
        }
        _ => (args, None),
    }
}

/// A String argument, or MRI's implicit-conversion TypeError.
fn string_arg(v: &Value) -> Result<String, String> {
    if let Some(s) = with_host(|h| h.as_str(v)) {
        return Ok(s);
    }
    if crate::builtins::defines_own(v, "to_str") {
        let s = dispatch(v, "to_str", &[], None)?;
        return Ok(with_host(|h| h.as_str(&s)).unwrap_or_default());
    }
    Err(raise_exc(
        "TypeError",
        &format!("no implicit conversion of {} into String", type_name_for(v)),
    ))
}

/// A path argument (`rb_get_path`): a String, or anything with `to_path`.
pub fn path_arg(v: &Value) -> Result<String, String> {
    let path = if with_host(|h| h.as_str(v)).is_none()
        && (io_id(v).is_some() || crate::builtins::defines_own(v, "to_path"))
    {
        let p = dispatch(v, "to_path", &[], None)?;
        string_arg(&p)?
    } else {
        string_arg(v)?
    };
    if path.contains('\0') {
        return Err(raise_exc("ArgumentError", "string contains null byte"));
    }
    Ok(path)
}

/// The path at argument `i`, or the TypeError for a missing one.
pub fn path_at(args: &[Value], i: usize) -> Result<String, String> {
    path_arg(args.get(i).unwrap_or(&Value::Undef))
}

/// Raise the `Errno::X` for `code`: `strerror[ @ function][ - detail]`.
pub fn errno_error(code: i32, function: &str, detail: Option<&str>) -> String {
    let mut message = strerror_text(code);
    if !function.is_empty() {
        message.push_str(&format!(" @ {function}"));
    }
    if let Some(d) = detail {
        message.push_str(&format!(" - {d}"));
    }
    raise_exc_with(
        crate::builtins::errno_class(code).unwrap_or("SystemCallError"),
        &message,
        &[("errno", Value::Int(i64::from(code)))],
    )
}

pub fn last_errno() -> i32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
}

/// `open(2)` with close-on-exec, retried over signals.
pub fn sys_open(path: &str, mode: &Mode) -> Result<RawFd, String> {
    let c = std::ffi::CString::new(path).unwrap_or_default();
    loop {
        // SAFETY: `c` is a NUL-terminated path that outlives the call.
        let fd = unsafe {
            libc::open(
                c.as_ptr(),
                mode.flags | libc::O_CLOEXEC,
                libc::c_uint::from(mode.perm as u16),
            )
        };
        if fd >= 0 {
            return Ok(fd);
        }
        match last_errno() {
            libc::EINTR => crate::thread::poll_interrupts().map(|_| ())?,
            e => return Err(errno_error(e, "rb_sysopen", Some(path))),
        }
    }
}

/// Register `stream` with the host and answer its IO object.
pub fn alloc(stream: Stream) -> Value {
    crate::host::io_alloc_cell(IoCell::Stream(stream))
}

/// Open `path` as a File object.
pub fn open_file(path: &str, mode: &Mode) -> Result<Value, String> {
    let fd = sys_open(path, mode)?;
    Ok(alloc(Stream::new(fd, mode, Some(path.to_string()), "File")))
}

/// Run `f` on the stream behind `v`. A standard stream or socket has none.
fn with_stream<R>(v: &Value, f: impl FnOnce(&mut Stream) -> R) -> Option<R> {
    let id = io_id(v)?;
    with_host(|h| match h.io_handles.get_mut(id as usize) {
        Some(IoCell::Stream(s)) => Some(f(s)),
        _ => None,
    })
}

fn closed_error() -> String {
    raise_exc("IOError", "closed stream")
}

/// Where a readable object's bytes come from.
enum Source {
    Fd(RawFd),
    /// Standard input fed by an embedder.
    Fed,
}

/// Check `v` for reading (`rb_io_check_readable`): its pending output is
/// written first, so a read after a write sees the bytes.
fn source(v: &Value) -> Result<Source, String> {
    let id = io_id(v).ok_or_else(|| raise_exc("IOError", "uninitialized stream"))?;
    let not_open = || raise_exc("IOError", "not opened for reading");
    enum Found {
        Src(Source),
        Closed,
        No,
    }
    let found = with_host(|h| match h.io_handles.get(id as usize) {
        Some(IoCell::Stream(s)) if s.closed() => Found::Closed,
        Some(IoCell::Stream(s)) if s.readable => Found::Src(Source::Fd(s.fd)),
        Some(IoCell::Stdin) if h.stdin.is_fed() => Found::Src(Source::Fed),
        Some(IoCell::Stdin) => Found::Src(Source::Fd(0)),
        _ => Found::No,
    });
    match found {
        Found::Src(s) => {
            flush(v)?;
            Ok(s)
        }
        Found::Closed => Err(closed_error()),
        Found::No => Err(not_open()),
    }
}

/// Run `f` on the read buffer of `v`.
fn with_rbuf<R>(v: &Value, f: impl FnOnce(&mut ReadBuf) -> R) -> R {
    let id = io_id(v).unwrap_or(2);
    with_host(|h: &mut RubyHost| match h.io_handles.get_mut(id as usize) {
        Some(IoCell::Stream(s)) => f(&mut s.rbuf),
        _ => f(&mut h.stdin_buf),
    })
}

/// What an error of `v` names: its path, `<STDIN>`, or nothing for a pipe.
fn label(v: &Value) -> Option<String> {
    let id = io_id(v)?;
    with_host(|h| match h.io_handles.get(id as usize) {
        Some(IoCell::Stream(s)) => s.path.clone(),
        Some(IoCell::Stdin) => Some("<STDIN>".to_string()),
        Some(IoCell::Stdout) => Some("<STDOUT>".to_string()),
        Some(IoCell::Stderr) => Some("<STDERR>".to_string()),
        _ => None,
    })
}

/// Whether a read would not wait: bytes are already buffered.
pub fn has_buffered(v: &Value) -> bool {
    with_rbuf(v, |b| !b.avail().is_empty())
}

fn sys_error_on(v: &Value, code: i32, function: &str) -> String {
    match label(v) {
        Some(l) => errno_error(code, function, Some(&l)),
        None => errno_error(code, "", None),
    }
}

/// `read(2)` once the descriptor is ready. An empty answer is end of file.
fn read_fd(v: &Value, fd: RawFd, max: usize) -> Result<Vec<u8>, String> {
    let mut buf = vec![0u8; max];
    loop {
        if !crate::thread::wait_fd(fd, libc::POLLIN, None)? {
            return Ok(Vec::new());
        }
        // SAFETY: `buf` is writable for `max` bytes.
        let n = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), max) };
        if n >= 0 {
            buf.truncate(n as usize);
            return Ok(buf);
        }
        match last_errno() {
            libc::EINTR | libc::EAGAIN => {}
            e => return Err(sys_error_on(v, e, "io_fread")),
        }
    }
}

/// Read more into the buffer; false at end of file.
fn fill(v: &Value) -> Result<bool, String> {
    let bytes = match source(v)? {
        Source::Fd(fd) => read_fd(v, fd, 16 * 1024)?,
        Source::Fed => with_host(|h| h.stdin.take_fed()),
    };
    with_rbuf(v, |b| b.push(&bytes));
    Ok(!bytes.is_empty())
}

/// Everything left (`IO#read` with no length).
pub fn read_all(v: &Value) -> Result<Vec<u8>, String> {
    source(v)?;
    while fill(v)? {}
    Ok(with_rbuf(v, |b| b.take(usize::MAX)))
}

/// `n` bytes, or fewer at end of file.
pub fn read_exact(v: &Value, n: usize) -> Result<Vec<u8>, String> {
    source(v)?;
    while with_rbuf(v, |b| b.avail().len()) < n && fill(v)? {}
    Ok(with_rbuf(v, |b| b.take(n)))
}

/// How `gets` and the other line readers divide their input.
#[derive(Clone)]
pub struct LineOpts {
    /// `None` reads to the end; an empty separator is paragraph mode.
    pub sep: Option<Vec<u8>>,
    pub limit: Option<usize>,
    pub chomp: bool,
}

impl LineOpts {
    /// `(sep = $/, limit = nil, chomp: false)` in any of the shapes
    /// `rb_io_getline` takes.
    pub fn parse(args: &[Value]) -> Result<Self, String> {
        let (positional, opts) = split_opts(args);
        let chomp = opts
            .and_then(|o| sym_opt(&o, "chomp"))
            .is_some_and(|v| with_host(|h| h.truthy(&v)));
        let mut sep = match with_host(|h| h.get_global("/")) {
            Value::Undef => Some(b"\n".to_vec()),
            s => Some(with_host(|h| h.string_bytes(&s))),
        };
        let mut limit = None;
        let set_sep = |v: &Value| -> Result<Option<Vec<u8>>, String> {
            match v {
                Value::Undef => Ok(None),
                _ => string_arg(v).map(|_| Some(with_host(|h| h.string_bytes(v)))),
            }
        };
        match positional {
            [] => {}
            [one] if matches!(one, Value::Undef) || with_host(|h| h.as_str(one)).is_some() => {
                sep = set_sep(one)?;
            }
            [one] => limit = Some(to_int(one)?),
            [s, l, ..] => {
                sep = set_sep(s)?;
                if !matches!(l, Value::Undef) {
                    limit = Some(to_int(l)?);
                }
            }
        }
        Ok(LineOpts {
            sep,
            limit: limit.and_then(|l| usize::try_from(l).ok()),
            chomp,
        })
    }
}

/// The next line as `rb_io_getline` divides them, `None` at end of file.
fn take_line(v: &Value, opts: &LineOpts) -> Result<Option<Vec<u8>>, String> {
    source(v)?;
    if opts.limit == Some(0) {
        return Ok(Some(Vec::new()));
    }
    let paragraph = opts.sep.as_ref().is_some_and(Vec::is_empty);
    if paragraph {
        // Blank lines before a paragraph belong to nothing.
        loop {
            let blank = with_rbuf(v, |b| {
                let n = b.avail().iter().take_while(|c| **c == b'\n').count();
                b.take(n);
                b.avail().is_empty()
            });
            if !blank || !fill(v)? {
                break;
            }
        }
    }
    let sep: &[u8] = match &opts.sep {
        Some(s) if s.is_empty() => b"\n\n",
        Some(s) => s,
        None => b"",
    };
    // In UTF-16 and UTF-32 a terminator is spelled in code units, and only
    // counts where one starts.
    let (codec, unit) = match multibyte_codec(v) {
        Some(codec @ Codec::Wide { unit, .. }) => (codec, unit),
        _ => (Codec::Utf8, 1),
    };
    let spelled = |b: &[u8]| -> Vec<u8> {
        let text = std::str::from_utf8(b).ok().filter(|_| unit > 1);
        text.and_then(|t| codec.encode(t).ok())
            .unwrap_or_else(|| b.to_vec())
    };
    let sep = &spelled(sep)[..];
    let mut searched = 0;
    let end = loop {
        let (found, len) = with_rbuf(v, |b| {
            let a = b.avail();
            let from = searched.min(a.len());
            let at = match sep {
                [] => None,
                [c] => a[from..].iter().position(|x| x == c).map(|i| from + i + 1),
                _ => (from..a.len())
                    .find(|i| i % unit == 0 && a[*i..].starts_with(sep))
                    .map(|i| i + sep.len()),
            };
            (at, a.len())
        });
        let capped = opts.limit.filter(|l| *l <= found.unwrap_or(len));
        if let Some(l) = capped {
            break whole_char_end(v, l)?;
        }
        if let Some(at) = found {
            break at;
        }
        searched = len.saturating_sub(sep.len().saturating_sub(1));
        if !fill(v)? {
            break len;
        }
    };
    if end == 0 {
        return Ok(None);
    }
    let mut line = with_rbuf(v, |b| b.take(end));
    if paragraph {
        loop {
            let more = with_rbuf(v, |b| {
                let n = b.avail().iter().take_while(|c| **c == b'\n').count();
                b.take(n);
                b.avail().is_empty()
            });
            if !more || !fill(v)? {
                break;
            }
        }
    }
    if opts.chomp {
        chomp(&mut line, sep, &spelled(b"\n"), &spelled(b"\r"));
    }
    Ok(Some(line))
}

/// Strip a line's own terminator, `\r\n` counting as one for the default.
fn chomp(line: &mut Vec<u8>, sep: &[u8], lf: &[u8], cr: &[u8]) {
    if sep.is_empty() || !line.ends_with(sep) {
        return;
    }
    line.truncate(line.len() - sep.len());
    if sep == lf && line.ends_with(cr) {
        line.truncate(line.len() - cr.len());
    }
}

/// A byte limit never splits a character: the end of the one `limit` falls in.
fn whole_char_end(v: &Value, limit: usize) -> Result<usize, String> {
    if is_binary(v) {
        return Ok(limit);
    }
    loop {
        let (end, short) = with_rbuf(v, |b| {
            let a = b.avail();
            let mut end = limit.min(a.len());
            while end < a.len() && end < limit + 3 && a[end] & 0xC0 == 0x80 {
                end += 1;
            }
            let last = a[..end].iter().rposition(|c| c & 0xC0 != 0x80).unwrap_or(0);
            let short = a.get(last).is_some_and(|c| last + utf8_len(*c) > a.len());
            (end, short)
        });
        if !short || !fill(v)? {
            return Ok(end);
        }
    }
}

fn utf8_len(first: u8) -> usize {
    match first {
        0xC2..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF4 => 4,
        _ => 1,
    }
}

fn is_binary(v: &Value) -> bool {
    with_stream(v, |s| {
        s.external
            .as_deref()
            .is_some_and(|e| e != "UTF-8" && e != "UTF8-MAC")
    })
    .unwrap_or(false)
}

/// Bytes read as text: a String in the stream's external encoding, transcoded
/// to its internal one.
fn text(v: &Value, bytes: Vec<u8>) -> Result<Value, String> {
    let (ext, int) =
        with_stream(v, |s| (s.external.clone(), s.internal.clone())).unwrap_or((None, None));
    let s = encoded(bytes, ext.as_deref());
    match int {
        Some(to) => {
            let to = with_host(|h| h.new_string(to));
            dispatch(&s, "encode", &[to], None)
        }
        None => Ok(s),
    }
}

/// `do_writeconv`: the bytes writing `v` puts into the stream, in its external
/// encoding when it was given one. `bytes` is `v` as it would be written.
fn to_external(io: &Value, v: &Value, bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    let external = with_stream(io, |s| s.external.clone()).flatten();
    let label = with_host(|h| h.string_encoding(v)).unwrap_or("UTF-8");
    match external {
        Some(to) if to != "ASCII-8BIT" && to != label => {
            let to = with_host(|h| h.new_string(to));
            let s = dispatch(&encoded(bytes, Some(label)), "encode", &[to], None)?;
            Ok(with_host(|h| h.string_bytes(&s)))
        }
        _ => Ok(bytes),
    }
}

/// The bytes of `args` as `write` puts them into the stream.
fn external_bytes(io: &Value, args: &[Value]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    for a in args {
        out.extend(to_external(io, a, out_bytes(a))?);
    }
    Ok(out)
}

/// The codec of a stream whose external encoding spells characters in more than
/// one byte, other than UTF-8.
fn multibyte_codec(v: &Value) -> Option<Codec> {
    with_stream(v, |s| s.external.as_deref().and_then(Codec::of))
        .flatten()
        .filter(|c| !c.single_byte() && !matches!(c, Codec::Utf8))
}

/// A String holding `bytes` in the encoding named `name` (UTF-8 for `None`).
pub fn encoded(bytes: Vec<u8>, name: Option<&str>) -> Value {
    let info = name
        .filter(|n| *n != "UTF-8")
        .and_then(crate::host::encoding_info);
    with_host(|h| match info {
        Some(info) => {
            let s = h.new_string(crate::builtins::bytes_to_binstr(&bytes));
            h.set_string_encoding(&s, info.name);
            s
        }
        None => h.new_utf8_from_bytes(bytes),
    })
}

/// `n` bytes answered as ASCII-8BIT.
fn binary(bytes: Vec<u8>) -> Value {
    encoded(bytes, Some("ASCII-8BIT"))
}

/// Read one line for the program: counted in `lineno` and `$.`.
pub fn gets(v: &Value, opts: &LineOpts) -> Result<Value, String> {
    match take_line(v, opts)? {
        None => Ok(Value::Undef),
        Some(line) => {
            let n = crate::host::io_lineno(v) + 1;
            crate::host::io_set_lineno(v, n);
            with_host(|h| h.set_global(".", Value::Int(n)));
            text(v, line)
        }
    }
}

/// One character, `None` at end of file.
fn read_char(v: &Value) -> Result<Option<Value>, String> {
    let first = read_exact(v, 1)?;
    let Some(b0) = first.first().copied() else {
        return Ok(None);
    };
    let mut bytes = first;
    if let Some(codec) = multibyte_codec(v) {
        while matches!(
            codec.read(&bytes),
            Unit::Invalid {
                incomplete: true,
                ..
            }
        ) {
            let more = read_exact(v, 1)?;
            if more.is_empty() {
                break;
            }
            bytes.extend(more);
        }
        return text(v, bytes).map(Some);
    }
    let len = if is_binary(v) { 1 } else { utf8_len(b0) };
    if len > 1 {
        while with_rbuf(v, |b| b.avail().len()) < len - 1 && fill(v)? {}
        let more = with_rbuf(v, |b| {
            let n = b
                .avail()
                .iter()
                .take(len - 1)
                .take_while(|c| **c & 0xC0 == 0x80)
                .count();
            b.take(n)
        });
        bytes.extend(more);
    }
    text(v, bytes).map(Some)
}

/// Write `bytes` through the buffer (`io_binwrite`).
pub fn write(v: &Value, bytes: &[u8]) -> Result<usize, String> {
    let state = with_stream(v, |s| {
        if s.closed() {
            return Err("closed");
        }
        if !s.writable {
            return Err("mode");
        }
        // A write after a read continues at the program's position, not at the
        // end of the bytes read ahead.
        let ahead = s.rbuf.avail().len();
        if ahead > 0 && s.write_fd.is_none() {
            // SAFETY: a seek on this stream's own descriptor. A socket has no
            // position, and keeps what it read.
            if unsafe { libc::lseek(s.fd, -(ahead as libc::off_t), libc::SEEK_CUR) } >= 0 {
                s.rbuf.clear();
            }
        }
        s.wbuf.extend_from_slice(bytes);
        Ok(s.sync || s.wbuf.len() >= WRITE_BUFFER)
    });
    match state {
        None => return crate::host::io_write_standard(v, bytes),
        Some(Err("closed")) => return Err(closed_error()),
        Some(Err(_)) => return Err(raise_exc("IOError", "not opened for writing")),
        Some(Ok(true)) => flush(v)?,
        Some(Ok(false)) => {}
    }
    Ok(bytes.len())
}

/// Write out what the stream has buffered.
pub fn flush(v: &Value) -> Result<(), String> {
    let Some((fd, pending)) = with_stream(v, |s| (s.out_fd(), std::mem::take(&mut s.wbuf))) else {
        return Ok(());
    };
    if pending.is_empty() {
        return Ok(());
    }
    write_fd(v, fd, &pending)
}

fn write_fd(v: &Value, fd: RawFd, mut bytes: &[u8]) -> Result<(), String> {
    while !bytes.is_empty() {
        // SAFETY: `bytes` is readable for its length.
        let n = unsafe { libc::write(fd, bytes.as_ptr().cast(), bytes.len()) };
        if n >= 0 {
            bytes = &bytes[n as usize..];
            continue;
        }
        match last_errno() {
            libc::EINTR => {
                crate::thread::poll_interrupts()?;
            }
            libc::EAGAIN => {
                crate::thread::wait_fd(fd, libc::POLLOUT, None)?;
            }
            e => return Err(sys_error_on(v, e, "io_write")),
        }
    }
    Ok(())
}

/// Write out every stream's buffer: before a fork, and as the program ends.
pub fn flush_all() {
    let pending: Vec<(RawFd, Vec<u8>)> = with_host(|h| {
        h.io_handles
            .iter_mut()
            .filter_map(|c| match c {
                IoCell::Stream(s) if !s.closed() && !s.wbuf.is_empty() => {
                    Some((s.out_fd(), std::mem::take(&mut s.wbuf)))
                }
                _ => None,
            })
            .collect()
    });
    for (fd, bytes) in pending {
        let mut rest = &bytes[..];
        while !rest.is_empty() {
            // SAFETY: `rest` is readable for its length.
            let n = unsafe { libc::write(fd, rest.as_ptr().cast(), rest.len()) };
            if n <= 0 {
                break;
            }
            rest = &rest[n as usize..];
        }
    }
}

/// `IO#close`. Closing twice is allowed; a `popen` stream waits for its child
/// and sets `$?`.
pub fn close(v: &Value) -> Result<(), String> {
    if with_stream(v, |s| s.closed()).unwrap_or(true) {
        return Ok(());
    }
    let flushed = flush(v);
    let pid = with_stream(v, |s| {
        // SAFETY: the stream owns these descriptors and forgets them here.
        unsafe {
            if let Some(w) = s.write_fd.take() {
                libc::close(w);
            }
            if s.fd > 2 {
                libc::close(s.fd);
            }
        }
        s.fd = -1;
        s.rbuf.clear();
        s.pid.take()
    })
    .flatten();
    if let Some(pid) = pid {
        crate::process::wait_child(pid)?;
    }
    flushed
}

/// The descriptor of an open IO.
pub fn fileno(v: &Value) -> Result<RawFd, String> {
    let id = io_id(v).ok_or_else(|| raise_exc("IOError", "uninitialized stream"))?;
    let fd = with_host(|h| h.io_handles.get(id as usize).map(IoCell::raw_fd));
    match fd {
        Some(fd) if fd >= 0 => Ok(fd),
        _ => Err(closed_error()),
    }
}

/// The IO object an argument is or converts to (`rb_io_get_io`).
pub fn to_io(v: &Value) -> Result<Value, String> {
    if io_id(v).is_some() {
        return Ok(v.clone());
    }
    if crate::builtins::defines_own(v, "to_io") {
        return dispatch(v, "to_io", &[], None);
    }
    Err(raise_exc(
        "TypeError",
        &format!("no implicit conversion of {} into IO", type_name_for(v)),
    ))
}

/// The file position the program sees: the descriptor's, less what is read
/// ahead.
fn tell(v: &Value) -> Result<i64, String> {
    flush(v)?;
    let fd = fileno(v)?;
    // SAFETY: a position query on an open descriptor.
    let at = unsafe { libc::lseek(fd, 0, libc::SEEK_CUR) };
    if at < 0 {
        return Err(sys_error_on(v, last_errno(), "rb_io_tell"));
    }
    Ok(at - with_rbuf(v, |b| b.avail().len()) as i64)
}

fn seek(v: &Value, offset: i64, whence: libc::c_int) -> Result<(), String> {
    flush(v)?;
    let fd = fileno(v)?;
    let (offset, whence) = match whence {
        libc::SEEK_CUR => (tell(v)? + offset, libc::SEEK_SET),
        w => (offset, w),
    };
    with_rbuf(v, ReadBuf::clear);
    // SAFETY: a seek on an open descriptor.
    if unsafe { libc::lseek(fd, offset, whence) } < 0 {
        return Err(sys_error_on(v, last_errno(), "rb_io_seek"));
    }
    Ok(())
}

/// `whence` as an Integer or `:SET`/`:CUR`/`:END`.
fn whence_arg(v: Option<&Value>) -> Result<libc::c_int, String> {
    match v {
        None => Ok(libc::SEEK_SET),
        Some(Value::Int(w)) => Ok(*w as libc::c_int),
        Some(w) => match with_host(|h| h.to_s(w)).as_str() {
            "SET" => Ok(libc::SEEK_SET),
            "CUR" => Ok(libc::SEEK_CUR),
            "END" => Ok(libc::SEEK_END),
            other => Err(raise_exc(
                "ArgumentError",
                &format!("unknown whence: {other}"),
            )),
        },
    }
}

fn eof_error() -> String {
    raise_exc("EOFError", "end of file reached")
}

/// The buffer String some reads fill (`read(n, buf)`), or `None`.
fn outbuf(args: &[Value], i: usize) -> Option<Value> {
    args.get(i)
        .filter(|v| with_host(|h| h.as_str(v)).is_some())
        .cloned()
}

fn deliver(result: Value, buf: Option<Value>) -> Result<Value, String> {
    match buf {
        Some(b) => {
            let content = match &result {
                Value::Undef => with_host(|h| h.new_string(String::new())),
                r => r.clone(),
            };
            dispatch(&b, "replace", &[content], None)?;
            Ok(if matches!(result, Value::Undef) {
                result
            } else {
                b
            })
        }
        None => Ok(result),
    }
}

/// `exception: false` in a nonblocking call.
pub fn no_exception(args: &[Value]) -> bool {
    split_opts(args)
        .1
        .and_then(|o| sym_opt(&o, "exception"))
        .is_some_and(|v| !with_host(|h| h.truthy(&v)))
}

fn length_arg(v: &Value) -> Result<usize, String> {
    let n = to_int(v)?;
    usize::try_from(n)
        .map_err(|_| raise_exc("ArgumentError", &format!("negative length {n} given")))
}

/// Call `f` for each value `next` answers until it answers `None` or the block
/// breaks out.
fn drive(
    recv: &Value,
    block: &Value,
    mut next: impl FnMut() -> Result<Option<Value>, String>,
) -> Result<Value, String> {
    while let Some(v) = next()? {
        call_proc(block, &[v])?;
        if has_pending_signal() {
            break;
        }
    }
    Ok(recv.clone())
}

/// Instance methods of `IO` and `File`.
pub fn dispatch_io(
    recv: &Value,
    name: &str,
    args: &[Value],
    block: Option<Value>,
) -> Result<Value, String> {
    if block.is_none()
        && matches!(
            name,
            "each_line" | "each" | "each_byte" | "each_char" | "each_codepoint"
        )
    {
        return crate::builtins::reader_enumerator(recv, name, args);
    }
    match name {
        "printf" if args.is_empty() => Ok(Value::Undef),
        "printf" => {
            let out = io_printf_text(args)?;
            write(recv, &to_external(recv, &Value::Undef, out.into_bytes())?)?;
            Ok(Value::Undef)
        }
        "putc" if args.len() == 1 => {
            write(recv, putc_text(&args[0])?.as_bytes())?;
            Ok(args[0].clone())
        }
        "write" => write(recv, &external_bytes(recv, args)?).map(|n| Value::Int(n as i64)),
        "<<" => {
            write(recv, &external_bytes(recv, &args[..1])?)?;
            Ok(recv.clone())
        }
        "print" => {
            write(recv, &external_bytes(recv, args)?)?;
            Ok(Value::Undef)
        }
        "puts" => {
            let mut out = Vec::new();
            for a in args {
                let mut line = Vec::new();
                puts_bytes(a, &mut line, &mut Vec::new());
                out.extend(to_external(recv, a, line)?);
            }
            if args.is_empty() {
                out.extend(to_external(recv, &Value::Undef, b"\n".to_vec())?);
            }
            write(recv, &out)?;
            Ok(Value::Undef)
        }
        "syswrite" | "write_nonblock" => {
            let bytes = out_bytes(&args[0]);
            write(recv, &bytes)?;
            flush(recv)?;
            Ok(Value::Int(bytes.len() as i64))
        }
        "pwrite" if args.len() == 2 => {
            flush(recv)?;
            let (bytes, at) = (out_bytes(&args[0]), to_int(&args[1])?);
            let fd = fileno(recv)?;
            // SAFETY: `bytes` is readable for its length.
            let n = unsafe { libc::pwrite(fd, bytes.as_ptr().cast(), bytes.len(), at) };
            if n < 0 {
                return Err(sys_error_on(recv, last_errno(), "rb_io_pwrite"));
            }
            Ok(Value::Int(n as i64))
        }
        // `read(length)` answers bytes, nil at end of file; `read` the rest as
        // text.
        "read" => match args.first() {
            Some(n) if !matches!(n, Value::Undef) => {
                let n = length_arg(n)?;
                let bytes = read_exact(recv, n)?;
                let r = if bytes.is_empty() && n > 0 {
                    Value::Undef
                } else {
                    binary(bytes)
                };
                deliver(r, outbuf(args, 1))
            }
            _ => {
                let all = read_all(recv)?;
                deliver(text(recv, all)?, outbuf(args, 1))
            }
        },
        "readpartial" | "sysread" => {
            let n = length_arg(args.first().unwrap_or(&Value::Undef))?;
            source(recv)?;
            if n > 0 && with_rbuf(recv, |b| b.avail().is_empty()) && !fill(recv)? {
                if has_pending_signal() {
                    return Ok(Value::Undef);
                }
                deliver(Value::Undef, outbuf(args, 1))?;
                return Err(eof_error());
            }
            deliver(binary(with_rbuf(recv, |b| b.take(n))), outbuf(args, 1))
        }
        "read_nonblock" => {
            let n = length_arg(args.first().unwrap_or(&Value::Undef))?;
            let src = source(recv)?;
            if with_rbuf(recv, |b| b.avail().is_empty()) {
                if let Source::Fd(fd) = src {
                    if !crate::thread::fd_ready(fd, libc::POLLIN) {
                        return if no_exception(args) {
                            Ok(with_host(|h| h.new_symbol("wait_readable")))
                        } else {
                            Err(raise_exc_with(
                                "IO::EAGAINWaitReadable",
                                "Resource temporarily unavailable - read would block",
                                &[("errno", Value::Int(i64::from(libc::EAGAIN)))],
                            ))
                        };
                    }
                }
                if !fill(recv)? {
                    return if no_exception(args) {
                        Ok(Value::Undef)
                    } else {
                        Err(eof_error())
                    };
                }
            }
            deliver(binary(with_rbuf(recv, |b| b.take(n))), outbuf(args, 1))
        }
        "pread" if args.len() >= 2 => {
            flush(recv)?;
            let (n, at) = (length_arg(&args[0])?, to_int(&args[1])?);
            let mut buf = vec![0u8; n];
            let fd = fileno(recv)?;
            // SAFETY: `buf` is writable for `n` bytes.
            let got = unsafe { libc::pread(fd, buf.as_mut_ptr().cast(), n, at) };
            if got < 0 {
                return Err(sys_error_on(recv, last_errno(), "rb_io_pread"));
            }
            if got == 0 && n > 0 {
                return Err(eof_error());
            }
            buf.truncate(got as usize);
            deliver(binary(buf), outbuf(args, 2))
        }
        "gets" | "readline" => {
            let line = gets(recv, &LineOpts::parse(args)?)?;
            if name == "readline" && matches!(line, Value::Undef) && !has_pending_signal() {
                return Err(eof_error());
            }
            with_host(|h| h.set_global("_", line.clone()));
            Ok(line)
        }
        "readlines" | "to_a" => {
            let opts = LineOpts::parse(args)?;
            check_limit(&opts, "readlines")?;
            let mut lines = Vec::new();
            loop {
                match gets(recv, &opts)? {
                    Value::Undef => break,
                    l => lines.push(l),
                }
            }
            Ok(with_host(|h| h.new_array(lines)))
        }
        "each_line" | "each" => {
            let opts = LineOpts::parse(args)?;
            check_limit(&opts, "each_line")?;
            drive(recv, &block.unwrap_or(Value::Undef), || {
                Ok(match gets(recv, &opts)? {
                    Value::Undef => None,
                    l => Some(l),
                })
            })
        }
        "each_char" => drive(recv, &block.unwrap_or(Value::Undef), || read_char(recv)),
        "each_codepoint" => drive(recv, &block.unwrap_or(Value::Undef), || {
            match read_char(recv)? {
                Some(c) => dispatch(&c, "ord", &[], None).map(Some),
                None => Ok(None),
            }
        }),
        "each_byte" => drive(recv, &block.unwrap_or(Value::Undef), || {
            Ok(read_exact(recv, 1)?
                .first()
                .map(|b| Value::Int(i64::from(*b))))
        }),
        "getc" | "readchar" => match read_char(recv)? {
            Some(c) => Ok(c),
            None if name == "readchar" => Err(eof_error()),
            None => Ok(Value::Undef),
        },
        "getbyte" | "readbyte" => match read_exact(recv, 1)?.first() {
            Some(b) => Ok(Value::Int(i64::from(*b))),
            None if name == "readbyte" => Err(eof_error()),
            None => Ok(Value::Undef),
        },
        "ungetc" | "ungetbyte" if args.len() == 1 => {
            source(recv)?;
            let bytes = match &args[0] {
                Value::Undef => Vec::new(),
                Value::Int(n) if name == "ungetbyte" => vec![*n as u8],
                Value::Int(n) => {
                    let c = u32::try_from(*n).ok().and_then(char::from_u32);
                    c.map(|c| c.to_string().into_bytes()).unwrap_or_default()
                }
                s => {
                    string_arg(s)?;
                    with_host(|h| h.string_bytes(s))
                }
            };
            with_rbuf(recv, |b| b.unread(&bytes));
            Ok(Value::Undef)
        }
        "pos" | "tell" => tell(recv).map(Value::Int),
        "pos=" if args.len() == 1 => {
            seek(recv, to_int(&args[0])?, libc::SEEK_SET)?;
            Ok(args[0].clone())
        }
        "seek" if !args.is_empty() => {
            seek(recv, to_int(&args[0])?, whence_arg(args.get(1))?)?;
            Ok(Value::Int(0))
        }
        "sysseek" if !args.is_empty() => {
            seek(recv, to_int(&args[0])?, whence_arg(args.get(1))?)?;
            tell(recv).map(Value::Int)
        }
        "rewind" => {
            seek(recv, 0, libc::SEEK_SET)?;
            crate::host::io_set_lineno(recv, 0);
            Ok(Value::Int(0))
        }
        "eof?" | "eof" => {
            source(recv)?;
            Ok(Value::Bool(
                with_rbuf(recv, |b| b.avail().is_empty()) && !fill(recv)?,
            ))
        }
        "close" => close(recv).map(|()| Value::Undef),
        "close_write" => {
            flush(recv)?;
            let both = with_stream(recv, |s| match s.write_fd.take() {
                Some(w) => {
                    // SAFETY: the write side of a popen stream, closed once.
                    unsafe { libc::close(w) };
                    s.writable = false;
                    None
                }
                None => Some((s.readable, s.writable, s.closed())),
            })
            .flatten();
            match both {
                None | Some((_, _, true)) | Some((true, false, _)) => Ok(Value::Undef),
                Some((false, _, _)) => close(recv).map(|()| Value::Undef),
                _ => Err(raise_exc("IOError", "closing non-duplex IO for writing")),
            }
        }
        "close_read" => {
            let state = with_stream(recv, |s| match s.write_fd {
                Some(w) => {
                    // SAFETY: the read side of a popen stream, closed once.
                    unsafe { libc::close(s.fd) };
                    s.fd = w;
                    s.write_fd = None;
                    s.readable = false;
                    None
                }
                None => Some((s.writable, s.closed())),
            })
            .flatten();
            match state {
                None | Some((_, true)) => Ok(Value::Undef),
                Some((false, _)) => close(recv).map(|()| Value::Undef),
                _ => Err(raise_exc("IOError", "closing non-duplex IO for reading")),
            }
        }
        "closed?" => Ok(Value::Bool(
            with_stream(recv, |s| s.closed()).unwrap_or(false),
        )),
        "flush" => {
            if with_stream(recv, |s| s.closed()).unwrap_or(false) {
                return Err(closed_error());
            }
            flush(recv)?;
            Ok(recv.clone())
        }
        "fsync" | "fdatasync" => {
            flush(recv)?;
            fileno(recv)?;
            Ok(Value::Int(0))
        }
        "sync" => match with_stream(recv, |s| s.sync) {
            Some(on) => Ok(Value::Bool(on)),
            None => Ok(Value::Bool(crate::host::io_sync(recv))),
        },
        "sync=" => {
            let v = args.first().cloned().unwrap_or(Value::Undef);
            let on = with_host(|h| h.truthy(&v));
            flush(recv)?;
            if with_stream(recv, |s| s.sync = on).is_none() {
                crate::host::io_set_sync(recv, on);
            }
            Ok(v)
        }
        "fileno" | "to_i" => Ok(Value::Int(i64::from(fileno(recv)?))),
        // SAFETY: `isatty` takes any descriptor.
        "tty?" | "isatty" => Ok(Value::Bool(unsafe { libc::isatty(fileno(recv)?) } == 1)),
        "pid" => Ok(with_stream(recv, |s| s.pid)
            .flatten()
            .map_or(Value::Undef, |p| Value::Int(i64::from(p)))),
        "lineno" => Ok(Value::Int(crate::host::io_lineno(recv))),
        "lineno=" if args.len() == 1 => {
            crate::host::io_set_lineno(recv, to_int(&args[0])?);
            Ok(args[0].clone())
        }
        "binmode" => {
            with_stream(recv, |s| {
                s.binmode = true;
                s.external = Some("ASCII-8BIT".to_string());
                s.internal = None;
            });
            Ok(recv.clone())
        }
        "binmode?" => Ok(Value::Bool(
            with_stream(recv, |s| s.binmode).unwrap_or(false),
        )),
        "external_encoding" => {
            let (enc, reads) = with_stream(recv, |s| (s.external.clone(), s.readable))
                .unwrap_or((None, matches!(io_id(recv), Some(2))));
            match enc {
                Some(e) => encoding_object(&e),
                None if reads => encoding_object("UTF-8"),
                None => Ok(Value::Undef),
            }
        }
        "internal_encoding" => match with_stream(recv, |s| s.internal.clone()).flatten() {
            Some(e) => encoding_object(&e),
            None => Ok(Value::Undef),
        },
        "set_encoding" => {
            let mut mode = Mode::default();
            let (positional, _) = split_opts(args);
            match positional {
                [Value::Undef] | [Value::Undef, Value::Undef] | [] => {}
                [one] => mode.set_encodings(&with_host(|h| h.to_s(one)))?,
                [ext, int, ..] => {
                    mode.external = Some(encoding_arg(ext)?);
                    if !matches!(int, Value::Undef) {
                        mode.internal = Some(encoding_arg(int)?);
                    }
                }
            }
            with_stream(recv, |s| {
                s.external = mode.external;
                s.internal = mode.internal;
            });
            Ok(recv.clone())
        }
        "path" | "to_path" => match with_stream(recv, |s| s.path.clone()) {
            Some(Some(p)) => Ok(with_host(|h| h.new_string(p))),
            Some(None) if with_stream(recv, |s| s.class) == Some("File") => {
                Err(raise_exc("IOError", "File is unnamed (TMPFILE?)"))
            }
            Some(None) => Ok(Value::Undef),
            None => Ok(with_host(|h| {
                h.new_string(label_of_standard(recv).to_string())
            })),
        },
        "size" if is_file(recv) => {
            flush(recv)?;
            crate::file::fstat(recv).map(|st| Value::Int(st.st_size))
        }
        "stat" => {
            flush(recv)?;
            crate::file::fstat(recv).map(|st| crate::file::stat_object(&st))
        }
        "lstat" if is_file(recv) => {
            let path = path_arg(recv)?;
            crate::file::class_method("lstat", &[with_host(|h| h.new_string(path))])
                .unwrap_or_else(|| Err(no_method_error(recv, name)))
        }
        "mtime" | "atime" | "ctime" | "birthtime" if is_file(recv) => {
            crate::file::fstat(recv).and_then(|st| crate::file::stat_time(&st, name))
        }
        "chmod" if is_file(recv) => {
            let mode = to_int(&args[0])? as libc::mode_t;
            // SAFETY: a mode change on an open descriptor.
            match unsafe { libc::fchmod(fileno(recv)?, mode) } {
                0 => Ok(Value::Int(0)),
                _ => Err(sys_error_on(recv, last_errno(), "rb_file_chmod")),
            }
        }
        "chown" if is_file(recv) => {
            let id = |v: &Value| match v {
                Value::Undef => Ok(u32::MAX),
                v => to_int(v).map(|n| n as u32),
            };
            let (uid, gid) = (id(&args[0])?, id(&args[1])?);
            // SAFETY: an ownership change on an open descriptor.
            match unsafe { libc::fchown(fileno(recv)?, uid, gid) } {
                0 => Ok(Value::Int(0)),
                _ => Err(sys_error_on(recv, last_errno(), "rb_file_chown")),
            }
        }
        "truncate" if is_file(recv) => {
            flush(recv)?;
            if !with_stream(recv, |s| s.writable).unwrap_or(false) {
                return Err(raise_exc("IOError", "not opened for writing"));
            }
            // SAFETY: a length change on an open descriptor.
            match unsafe { libc::ftruncate(fileno(recv)?, to_int(&args[0])?) } {
                0 => Ok(Value::Int(0)),
                _ => Err(sys_error_on(recv, last_errno(), "rb_file_truncate")),
            }
        }
        // `flock(op)`: 0, or false when a non-blocking lock is held elsewhere.
        "flock" if is_file(recv) && args.len() == 1 => {
            flush(recv)?;
            let fd = fileno(recv)?;
            let op = to_int(&args[0])? as libc::c_int;
            loop {
                // SAFETY: flock takes no pointers.
                let r = crate::host::gvl_blocking(|| match unsafe { libc::flock(fd, op) } {
                    0 => 0,
                    _ => last_errno(),
                });
                match r {
                    0 => return Ok(Value::Int(0)),
                    libc::EWOULDBLOCK if op & libc::LOCK_NB != 0 => return Ok(Value::Bool(false)),
                    libc::EINTR => {
                        if crate::thread::poll_interrupts()? {
                            return Ok(Value::Undef);
                        }
                    }
                    e => return Err(sys_error_on(recv, e, "rb_file_flock")),
                }
            }
        }
        "reopen" if !args.is_empty() => reopen(recv, args),
        "dup" | "clone" => {
            flush(recv)?;
            let fd = fileno(recv)?;
            // SAFETY: duplicates an open descriptor.
            let new = unsafe { libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 3) };
            if new < 0 {
                return Err(sys_error_on(recv, last_errno(), "rb_io_init_copy"));
            }
            let copy = with_stream(recv, |s| {
                let mut mode = Mode::read_only();
                mode.external = s.external.clone();
                mode.internal = s.internal.clone();
                let mut c = Stream::new(new, &mode, s.path.clone(), s.class);
                c.readable = s.readable;
                c.writable = s.writable;
                c.sync = s.sync;
                c
            })
            .unwrap_or_else(|| {
                let mode = if fd == 0 {
                    Mode::read_only()
                } else {
                    Mode::write_only()
                };
                Stream::new(new, &mode, Some(label_of_standard(recv).to_string()), "IO")
            });
            Ok(alloc(copy))
        }
        "close_on_exec=" | "autoclose=" => {
            if name == "close_on_exec=" {
                let on = with_host(|h| h.truthy(&args[0]));
                let flags = if on { libc::FD_CLOEXEC } else { 0 };
                // SAFETY: sets descriptor flags only.
                unsafe { libc::fcntl(fileno(recv)?, libc::F_SETFD, flags) };
            }
            Ok(args[0].clone())
        }
        // SAFETY: reads descriptor flags only.
        "close_on_exec?" => Ok(Value::Bool(
            unsafe { libc::fcntl(fileno(recv)?, libc::F_GETFD) } & libc::FD_CLOEXEC != 0,
        )),
        "autoclose?" => Ok(Value::Bool(true)),
        // `wait(events, timeout)`: the ready events, as a mask.
        "wait" if matches!(args, [Value::Int(_), _]) => {
            let wanted = to_int(&args[0])?;
            let limit = match &args[1] {
                Value::Undef => None,
                t => Some(crate::thread::duration_arg(t)?),
            };
            let fd = fileno(recv)?;
            let buffered = wanted & 1 != 0 && with_rbuf(recv, |b| !b.avail().is_empty());
            let flags = [(1, libc::POLLIN), (2, libc::POLLPRI), (4, libc::POLLOUT)];
            let asked = flags.iter().filter(|(bit, _)| wanted & bit != 0);
            let events = asked.clone().fold(0, |all, (_, e)| all | e);
            if !buffered && !crate::thread::wait_fd(fd, events, limit)? {
                return Ok(Value::Undef);
            }
            Ok(Value::Int(
                asked
                    .filter(|(bit, e)| (*bit == 1 && buffered) || crate::thread::fd_ready(fd, *e))
                    .map(|(bit, _)| bit)
                    .sum(),
            ))
        }
        "wait_readable" | "wait_writable" | "wait" => {
            if name != "wait_writable" && with_rbuf(recv, |b| !b.avail().is_empty()) {
                return Ok(recv.clone());
            }
            let events = if name == "wait_writable" {
                libc::POLLOUT
            } else {
                libc::POLLIN
            };
            let limit = match args.first() {
                None | Some(Value::Undef) => None,
                Some(t) => Some(crate::thread::duration_arg(t)?),
            };
            Ok(if crate::thread::wait_fd(fileno(recv)?, events, limit)? {
                recv.clone()
            } else {
                Value::Undef
            })
        }
        "ready?" => Ok(Value::Bool(
            with_rbuf(recv, |b| !b.avail().is_empty())
                || crate::thread::fd_ready(fileno(recv)?, libc::POLLIN),
        )),
        // `io/console`: `[rows, columns]`.
        "winsize" => {
            // SAFETY: TIOCGWINSZ fills the zeroed struct it is given.
            let (r, ws) = unsafe {
                let mut ws: libc::winsize = std::mem::zeroed();
                (libc::ioctl(fileno(recv)?, libc::TIOCGWINSZ, &mut ws), ws)
            };
            if r != 0 {
                return Err(sys_error_on(recv, last_errno(), ""));
            }
            Ok(with_host(|h| {
                h.new_array(vec![
                    Value::Int(i64::from(ws.ws_row)),
                    Value::Int(i64::from(ws.ws_col)),
                ])
            }))
        }
        "raw" | "noecho" | "cooked" | "getch" => with_terminal_mode(recv, name, block),
        "to_io" => Ok(recv.clone()),
        "inspect" => Ok(with_host(|h| {
            let s = h.to_s(recv);
            h.new_string(s)
        })),
        "to_s" => Ok(with_host(|h| {
            let s = format!("#<{}:{}>", h.class_of(recv), h.object_address(recv));
            h.new_string(s)
        })),
        _ => Err(no_method_error(recv, name)),
    }
}

/// `io/console`: run the block (or read one character) with the terminal in
/// raw or no-echo mode, restoring it afterwards.
fn with_terminal_mode(recv: &Value, name: &str, block: Option<Value>) -> Result<Value, String> {
    let fd = fileno(recv)?;
    // SAFETY: `tcgetattr` fills the zeroed struct it is given.
    let (r, saved) = unsafe {
        let mut t: libc::termios = std::mem::zeroed();
        (libc::tcgetattr(fd, &mut t), t)
    };
    if r != 0 {
        // Not a terminal: `getch` reads as `getc` does; the others report it.
        return match (name, block) {
            ("getch", _) => Ok(read_char(recv)?.unwrap_or(Value::Undef)),
            _ => Err(sys_error_on(recv, last_errno(), "")),
        };
    }
    let mut t = saved;
    match name {
        "noecho" => t.c_lflag &= !(libc::ECHO | libc::ECHOE | libc::ECHOK | libc::ECHONL),
        // SAFETY: edits the struct in place.
        "raw" | "getch" => unsafe { libc::cfmakeraw(&mut t) },
        _ => {}
    }
    // SAFETY: applies a termios obtained from this descriptor.
    unsafe { libc::tcsetattr(fd, libc::TCSADRAIN, &t) };
    let out = match (name, block) {
        ("getch", _) => read_char(recv).map(|c| c.unwrap_or(Value::Undef)),
        (_, Some(b)) => call_proc(&b, std::slice::from_ref(recv)),
        _ => return Ok(recv.clone()),
    };
    // SAFETY: as above.
    unsafe { libc::tcsetattr(fd, libc::TCSADRAIN, &saved) };
    out
}

fn check_limit(opts: &LineOpts, name: &str) -> Result<(), String> {
    if opts.limit == Some(0) {
        return Err(raise_exc(
            "ArgumentError",
            &format!("invalid limit: 0 for {name}"),
        ));
    }
    Ok(())
}

fn encoding_object(name: &str) -> Result<Value, String> {
    let cls = with_host(|h| h.class_ref("Encoding"));
    let arg = with_host(|h| h.new_string(name.to_string()));
    dispatch(&cls, "find", &[arg], None)
}

fn is_file(v: &Value) -> bool {
    with_stream(v, |s| s.class) == Some("File")
}

fn label_of_standard(v: &Value) -> &'static str {
    match io_id(v) {
        Some(0) => "<STDOUT>",
        Some(1) => "<STDERR>",
        _ => "<STDIN>",
    }
}

/// `IO#reopen(other_io)` / `IO#reopen(path, mode)`: the descriptor now refers
/// to the other stream's file.
fn reopen(recv: &Value, args: &[Value]) -> Result<Value, String> {
    flush(recv)?;
    let fd = fileno(recv)?;
    let other_is_io = io_id(&args[0]).is_some() || crate::builtins::defines_own(&args[0], "to_io");
    let (from, opened, path) = if other_is_io {
        let io = to_io(&args[0])?;
        flush(&io)?;
        let path = with_stream(&io, |s| s.path.clone()).flatten();
        (fileno(&io)?, false, path)
    } else {
        let path = path_arg(&args[0])?;
        let mode = match args.get(1) {
            Some(_) => mode_from_args(&args[1..])?,
            None if fd == 0 || with_stream(recv, |s| !s.writable).unwrap_or(false) => {
                Mode::read_only()
            }
            None => Mode::parse("w")?,
        };
        (sys_open(&path, &mode)?, true, Some(path))
    };
    // SAFETY: both descriptors are open.
    let r = unsafe { libc::dup2(from, fd) };
    let code = last_errno();
    if fd > 2 {
        // SAFETY: sets descriptor flags only.
        unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
    }
    if opened {
        // SAFETY: opened above and owned here.
        unsafe { libc::close(from) };
    }
    if r < 0 {
        return Err(sys_error_on(recv, code, "rb_io_reopen"));
    }
    with_rbuf(recv, ReadBuf::clear);
    with_stream(recv, |s| s.path = path);
    Ok(recv.clone())
}

/// Run a block over a freshly opened stream and close it, or answer it.
fn open_with(io: Value, block: Option<Value>) -> Result<Value, String> {
    let Some(b) = block else { return Ok(io) };
    let r = call_proc(&b, std::slice::from_ref(&io));
    let closed = close(&io);
    let r = r?;
    closed?;
    Ok(r)
}

/// `IO.pipe`: the read and write ends.
pub fn sys_pipe() -> Result<(RawFd, RawFd), String> {
    let mut fds = [0; 2];
    // SAFETY: `pipe` fills the two-element array.
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        return Err(errno_error(last_errno(), "", None));
    }
    for fd in fds {
        // SAFETY: sets descriptor flags only.
        unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
    }
    Ok((fds[0], fds[1]))
}

/// Open `path` for one class-level operation and close it afterwards.
fn with_opened<R>(
    path: &Value,
    mode: &Mode,
    f: impl FnOnce(&Value) -> Result<R, String>,
) -> Result<R, String> {
    let io = open_file(&path_arg(path)?, mode)?;
    let r = f(&io);
    let closed = close(&io);
    let r = r?;
    closed?;
    Ok(r)
}

/// `File.read`-style options: everything but the line and length arguments.
fn read_mode(opts: &Option<Value>) -> Result<Mode, String> {
    match opts {
        Some(o) => mode_from_args(std::slice::from_ref(o)),
        None => Ok(Mode::read_only()),
    }
}

/// Class methods `IO` and `File` share.
pub fn class_method(
    cls: &str,
    name: &str,
    args: &[Value],
    block: Option<Value>,
) -> Option<Result<Value, String>> {
    Some(match name {
        "open" | "new" | "for_fd" => (|| {
            let Some(first) = args.first() else {
                return Err(raise_exc(
                    "ArgumentError",
                    "wrong number of arguments (given 0, expected 1..3)",
                ));
            };
            let mode = mode_from_args(&args[1..])?;
            let io = match first {
                Value::Int(fd) => {
                    // SAFETY: a validity check of the descriptor.
                    if unsafe { libc::fcntl(*fd as RawFd, libc::F_GETFD) } < 0 {
                        return Err(errno_error(libc::EBADF, "", None));
                    }
                    let class = if cls == "File" { "File" } else { "IO" };
                    let path = match args.last().and_then(|o| sym_opt(o, "path")) {
                        None | Some(Value::Undef) => None,
                        Some(p) => Some(path_arg(&p)?),
                    };
                    alloc(Stream::new(*fd as RawFd, &mode, path, class))
                }
                path if cls == "File" => open_file(&path_arg(path)?, &mode)?,
                v => {
                    return Err(raise_exc(
                        "TypeError",
                        &format!(
                            "no implicit conversion of {} into Integer",
                            type_name_for(v)
                        ),
                    ))
                }
            };
            open_with(io, block.filter(|_| name == "open"))
        })(),
        "sysopen" => (|| {
            let mode = mode_from_args(&args[1..])?;
            Ok(Value::Int(i64::from(sys_open(&path_at(args, 0)?, &mode)?)))
        })(),
        "pipe" => (|| {
            let (r, w) = sys_pipe()?;
            let mut read = Mode::read_only();
            if let (Some(e), _) = (split_opts(args).0.first(), ()) {
                read.set_encodings(&with_host(|h| h.to_s(e)))?;
            }
            let r = alloc(Stream::new(r, &read, None, "IO"));
            let mut out = Stream::new(w, &Mode::write_only(), None, "IO");
            out.sync = true;
            let w = alloc(out);
            let pair = with_host(|h| h.new_array(vec![r.clone(), w.clone()]));
            match block {
                Some(b) => {
                    let out = call_proc(&b, &[r.clone(), w.clone()]);
                    close(&w)?;
                    close(&r)?;
                    out
                }
                None => Ok(pair),
            }
        })(),
        "popen" => crate::process::popen(args, block.as_ref()).and_then(|io| match io {
            Some(io) => open_with(io, block),
            None => Ok(Value::Undef),
        }),
        "select" => crate::thread::select(args),
        "read" | "binread" => (|| {
            let (positional, opts) = split_opts(args);
            let mut mode = read_mode(&opts)?;
            if name == "binread" {
                mode.external = Some("ASCII-8BIT".to_string());
            }
            with_opened(args.first().unwrap_or(&Value::Undef), &mode, |io| {
                if let Some(at) = positional.get(2).filter(|v| !matches!(v, Value::Undef)) {
                    seek(io, to_int(at)?, libc::SEEK_SET)?;
                }
                match positional.get(1) {
                    None | Some(Value::Undef) => text(io, read_all(io)?),
                    Some(n) => {
                        let n = length_arg(n)?;
                        let bytes = read_exact(io, n)?;
                        if bytes.is_empty() && n > 0 {
                            Ok(Value::Undef)
                        } else {
                            text(io, bytes)
                        }
                    }
                }
            })
        })(),
        // `write(path, data, offset = nil, mode:, perm:)`: an offset keeps the
        // rest of the file.
        "write" | "binwrite" => (|| {
            let (positional, opts) = split_opts(args);
            let offset = positional.get(2).filter(|v| !matches!(v, Value::Undef));
            let mut mode = read_mode(&opts)?;
            if !mode.writable() {
                mode.flags = libc::O_WRONLY | libc::O_CREAT;
                if offset.is_none() {
                    mode.flags |= libc::O_TRUNC;
                }
            }
            with_opened(args.first().unwrap_or(&Value::Undef), &mode, |io| {
                if let Some(at) = offset {
                    seek(io, to_int(at)?, libc::SEEK_SET)?;
                }
                let data = external_bytes(io, positional.get(1).map_or(&[], std::slice::from_ref))?;
                write(io, &data).map(|n| Value::Int(n as i64))
            })
        })(),
        "readlines" => (|| {
            let (_, opts) = split_opts(args);
            with_opened(
                args.first().unwrap_or(&Value::Undef),
                &read_mode(&opts)?,
                |io| dispatch_io(io, "readlines", &args[1..], None),
            )
        })(),
        "foreach" => {
            if block.is_none() {
                let recv = with_host(|h| h.class_ref(cls));
                return Some(crate::builtins::reader_enumerator(&recv, name, args));
            }
            (|| {
                let (_, opts) = split_opts(args);
                with_opened(
                    args.first().unwrap_or(&Value::Undef),
                    &read_mode(&opts)?,
                    |io| dispatch_io(io, "each_line", &args[1..], block),
                )?;
                Ok(Value::Undef)
            })()
        }
        "copy_stream" => copy_stream(args),
        "console" if cls == "IO" => {
            let mode = Mode {
                flags: libc::O_RDWR,
                ..Mode::read_only()
            };
            // No controlling terminal: nil.
            let c = std::ffi::CString::new("/dev/tty").unwrap_or_default();
            // SAFETY: probes for a controlling terminal.
            let fd = unsafe { libc::open(c.as_ptr(), libc::O_RDWR | libc::O_CLOEXEC) };
            Ok(if fd < 0 {
                Value::Undef
            } else {
                alloc(Stream::new(fd, &mode, Some("/dev/tty".to_string()), "File"))
            })
        }
        "try_convert" => Ok(match io_id(args.first().unwrap_or(&Value::Undef)) {
            Some(_) => args[0].clone(),
            None => Value::Undef,
        }),
        _ => return None,
    })
}

/// `IO.copy_stream(src, dst, length = nil, src_offset = nil)`: the number of
/// bytes copied. Each side is an IO, a path, or an object that answers
/// `readpartial`/`read` or `write`.
fn copy_stream(args: &[Value]) -> Result<Value, String> {
    if args.len() < 2 {
        return Err(raise_exc(
            "ArgumentError",
            &format!(
                "wrong number of arguments (given {}, expected 2..4)",
                args.len()
            ),
        ));
    }
    let side = |v: &Value, mode: &Mode| -> Result<(Value, bool), String> {
        let is_path =
            with_host(|h| h.as_str(v)).is_some() || crate::builtins::defines_own(v, "to_path");
        if is_path {
            Ok((open_file(&path_arg(v)?, mode)?, true))
        } else {
            Ok((v.clone(), false))
        }
    };
    let (src, close_src) = side(&args[0], &Mode::read_only())?;
    let (dst, close_dst) = side(&args[1], &Mode::parse("w")?)?;
    if let Some(at) = args.get(3).filter(|v| !matches!(v, Value::Undef)) {
        dispatch(&src, "seek", std::slice::from_ref(at), None)?;
    }
    let mut left = match args.get(2) {
        None | Some(Value::Undef) => usize::MAX,
        Some(n) => length_arg(n)?,
    };
    let mut total = 0i64;
    while left > 0 {
        let want = left.min(16 * 1024);
        let chunk = if io_id(&src).is_some() {
            source(&src)?;
            if with_rbuf(&src, |b| b.avail().is_empty()) && !fill(&src)? {
                break;
            }
            with_rbuf(&src, |b| b.take(want))
        } else {
            let got = dispatch(&src, "read", &[Value::Int(want as i64)], None)?;
            if matches!(got, Value::Undef) {
                break;
            }
            with_host(|h| h.string_bytes(&got))
        };
        if chunk.is_empty() {
            break;
        }
        left -= chunk.len();
        total += chunk.len() as i64;
        if io_id(&dst).is_some() {
            write(&dst, &chunk)?;
        } else {
            dispatch(&dst, "write", &[binary(chunk)], None)?;
        }
    }
    if io_id(&dst).is_some() {
        flush(&dst)?;
    }
    if close_src {
        close(&src)?;
    }
    if close_dst {
        close(&dst)?;
    }
    Ok(Value::Int(total))
}
