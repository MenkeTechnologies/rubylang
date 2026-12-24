//! `File` class methods over `stat(2)` and the other calls that name a path,
//! and the values behind `File::Stat`.

use crate::builtins::{raise_exc, time_class_method, to_int};
use crate::host::{io_id, with_host};
use crate::io::{errno_error, fileno, last_errno, path_arg, path_at};
use fusevm::Value;
use std::ffi::CString;

fn cstr(path: &str) -> CString {
    // `path_arg` has rejected an embedded NUL.
    CString::new(path).unwrap_or_default()
}

fn stat_call(path: &str, follow: bool) -> Result<libc::stat, i32> {
    let c = cstr(path);
    // SAFETY: `c` is NUL-terminated; the call fills the zeroed struct.
    unsafe {
        let mut st: libc::stat = std::mem::zeroed();
        let r = if follow {
            libc::stat(c.as_ptr(), &mut st)
        } else {
            libc::lstat(c.as_ptr(), &mut st)
        };
        if r == 0 {
            Ok(st)
        } else {
            Err(last_errno())
        }
    }
}

/// `fstat(2)` of an open IO.
pub fn fstat(io: &Value) -> Result<libc::stat, String> {
    let fd = fileno(io)?;
    // SAFETY: the call fills the zeroed struct.
    unsafe {
        let mut st: libc::stat = std::mem::zeroed();
        if libc::fstat(fd, &mut st) == 0 {
            Ok(st)
        } else {
            Err(errno_error(last_errno(), "", None))
        }
    }
}

/// The `stat` of a path or an IO, `None` when there is no such file.
fn stat_of(v: &Value) -> Result<Option<libc::stat>, String> {
    if io_id(v).is_some() {
        return fstat(v).map(Some);
    }
    Ok(stat_call(&path_arg(v)?, true).ok())
}

/// `mtime`/`atime`/`ctime`/`birthtime` of a stat, as a Time.
pub fn stat_time(st: &libc::stat, which: &str) -> Result<Value, String> {
    let (secs, nanos) = match which {
        "mtime" => (st.st_mtime, st.st_mtime_nsec),
        "atime" => (st.st_atime, st.st_atime_nsec),
        "ctime" => (st.st_ctime, st.st_ctime_nsec),
        #[cfg(target_os = "macos")]
        "birthtime" => (st.st_birthtime, st.st_birthtime_nsec),
        _ => {
            return Err(raise_exc(
                "NotImplementedError",
                &format!("{which}() function is unimplemented on this machine"),
            ))
        }
    };
    let unit = with_host(|h| h.new_symbol("nanosecond"));
    time_class_method("at", &[Value::Int(secs), Value::Int(nanos), unit])
        .unwrap_or(Ok(Value::Undef))
}

/// A `File::Stat`: its methods are in the prelude, over these fields.
#[allow(clippy::unnecessary_cast)] // the field widths differ between platforms
pub fn stat_object(st: &libc::stat) -> Value {
    let fields = [
        ("__dev", st.st_dev as i64),
        ("__ino", st.st_ino as i64),
        ("__mode", st.st_mode as i64),
        ("__nlink", st.st_nlink as i64),
        ("__uid", st.st_uid as i64),
        ("__gid", st.st_gid as i64),
        ("__rdev", st.st_rdev as i64),
        ("__size", st.st_size as i64),
        ("__blksize", st.st_blksize as i64),
        ("__blocks", st.st_blocks as i64),
    ];
    let times: Vec<(String, Value)> = ["atime", "mtime", "ctime", "birthtime"]
        .iter()
        .filter(|w| **w != "birthtime" || cfg!(target_os = "macos"))
        .filter_map(|w| Some((format!("__{w}"), stat_time(st, w).ok()?)))
        .collect();
    with_host(|h| {
        let o = h.new_object("File::Stat");
        for (name, v) in fields {
            h.set_ivar_of(&o, name, Value::Int(v));
        }
        for (name, v) in times {
            h.set_ivar_of(&o, &name, v);
        }
        o
    })
}

#[allow(clippy::unnecessary_cast)] // `mode_t` differs between platforms
fn kind(st: &libc::stat) -> u32 {
    st.st_mode as u32 & libc::S_IFMT as u32
}

fn done(result: libc::c_int, function: &str, detail: &str) -> Result<Value, String> {
    if result == 0 {
        Ok(Value::Int(0))
    } else {
        Err(errno_error(last_errno(), function, Some(detail)))
    }
}

/// Apply `call` to every path (`apply2files`): how many there were.
fn each_path(paths: &[Value], call: impl Fn(&CString) -> libc::c_int) -> Result<Value, String> {
    for p in paths {
        let path = path_arg(p)?;
        if call(&cstr(&path)) != 0 {
            return Err(errno_error(last_errno(), "apply2files", Some(&path)));
        }
    }
    Ok(Value::Int(paths.len() as i64))
}

/// A uid or gid argument; nil and -1 leave it alone.
fn owner_id(v: Option<&Value>) -> Result<libc::uid_t, String> {
    match v {
        None | Some(Value::Undef) => Ok(libc::uid_t::MAX),
        Some(v) => to_int(v).map(|n| n as libc::uid_t),
    }
}

/// Seconds and nanoseconds of a `File.utime` argument: a Time or a number, nil
/// for now.
fn timespec_arg(v: &Value) -> Result<libc::timespec, String> {
    let (secs, nanos) = match v {
        Value::Undef => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default();
            (now.as_secs() as i64, i64::from(now.subsec_nanos()))
        }
        Value::Int(n) => (*n, 0),
        Value::Float(f) => (f.floor() as i64, ((f - f.floor()) * 1e9) as i64),
        t => {
            let field = |name: &str| -> Result<i64, String> {
                to_int(&crate::builtins::dispatch(t, name, &[], None)?)
            };
            (field("to_i")?, field("nsec")?)
        }
    };
    Ok(libc::timespec {
        tv_sec: secs,
        tv_nsec: nanos as libc::c_long,
    })
}

/// The `File` class methods this module owns; `None` for any other name.
pub fn class_method(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let first = || args.first().unwrap_or(&Value::Undef);
    let exists_and = |test: fn(&libc::stat) -> bool| {
        stat_of(first()).map(|st| Value::Bool(st.is_some_and(|st| test(&st))))
    };
    let access = |mode: libc::c_int| {
        path_at(args, 0).map(|p| {
            // SAFETY: a NUL-terminated path.
            Value::Bool(unsafe { libc::access(cstr(&p).as_ptr(), mode) } == 0)
        })
    };
    // The permission bits, when others may read (or write) the file.
    let world = |bit: libc::mode_t| {
        stat_of(first()).map(|st| match st {
            Some(st) if st.st_mode & bit != 0 => Value::Int(i64::from(st.st_mode & 0o777)),
            _ => Value::Undef,
        })
    };
    Some(match name {
        "stat" | "lstat" => path_at(args, 0).and_then(|p| match stat_call(&p, name == "stat") {
            Ok(st) => Ok(stat_object(&st)),
            Err(e) => Err(errno_error(e, &format!("rb_file_s_{name}"), Some(&p))),
        }),
        "exist?" => exists_and(|_| true),
        "file?" => exists_and(|st| kind(st) == u32::from(libc::S_IFREG)),
        "directory?" => exists_and(|st| kind(st) == u32::from(libc::S_IFDIR)),
        "pipe?" => exists_and(|st| kind(st) == u32::from(libc::S_IFIFO)),
        "socket?" => exists_and(|st| kind(st) == u32::from(libc::S_IFSOCK)),
        "blockdev?" => exists_and(|st| kind(st) == u32::from(libc::S_IFBLK)),
        "chardev?" => exists_and(|st| kind(st) == u32::from(libc::S_IFCHR)),
        "setuid?" => exists_and(|st| st.st_mode & libc::S_ISUID != 0),
        "setgid?" => exists_and(|st| st.st_mode & libc::S_ISGID != 0),
        "sticky?" => exists_and(|st| st.st_mode & libc::S_ISVTX != 0),
        // SAFETY: `geteuid` cannot fail.
        "owned?" => exists_and(|st| st.st_uid == unsafe { libc::geteuid() }),
        "zero?" | "empty?" => exists_and(|st| st.st_size == 0),
        "size?" => stat_of(first()).map(|st| match st {
            Some(st) if st.st_size > 0 => Value::Int(st.st_size),
            _ => Value::Undef,
        }),
        "size" => {
            if io_id(first()).is_some() {
                return Some(fstat(first()).map(|st| Value::Int(st.st_size)));
            }
            path_at(args, 0).and_then(|p| match stat_call(&p, true) {
                Ok(st) => Ok(Value::Int(st.st_size)),
                Err(e) => Err(errno_error(e, "rb_file_s_size", Some(&p))),
            })
        }
        "symlink?" => path_at(args, 0).map(|p| {
            Value::Bool(stat_call(&p, false).is_ok_and(|st| kind(&st) == u32::from(libc::S_IFLNK)))
        }),
        "readable_real?" | "readable?" => access(libc::R_OK),
        "writable_real?" | "writable?" => access(libc::W_OK),
        "executable_real?" | "executable?" => access(libc::X_OK),
        "world_readable?" => world(0o004),
        "world_writable?" => world(0o002),
        "mtime" | "atime" | "ctime" | "birthtime" => {
            if io_id(first()).is_some() {
                return Some(fstat(first()).and_then(|st| stat_time(&st, name)));
            }
            path_at(args, 0).and_then(|p| match stat_call(&p, true) {
                Ok(st) => stat_time(&st, name),
                Err(e) => Err(errno_error(e, &format!("rb_file_s_{name}"), Some(&p))),
            })
        }
        "identical?" if args.len() == 2 => (|| {
            Ok(Value::Bool(
                match (stat_of(&args[0])?, stat_of(&args[1])?) {
                    (Some(a), Some(b)) => a.st_dev == b.st_dev && a.st_ino == b.st_ino,
                    _ => false,
                },
            ))
        })(),
        "symlink" | "link" | "rename" if args.len() == 2 => (|| {
            let (from, to) = (path_at(args, 0)?, path_at(args, 1)?);
            let (cf, ct) = (cstr(&from), cstr(&to));
            // SAFETY: two NUL-terminated paths.
            let r = unsafe {
                match name {
                    "symlink" => libc::symlink(cf.as_ptr(), ct.as_ptr()),
                    "link" => libc::link(cf.as_ptr(), ct.as_ptr()),
                    _ => libc::rename(cf.as_ptr(), ct.as_ptr()),
                }
            };
            done(r, &format!("rb_file_s_{name}"), &format!("({from}, {to})"))
        })(),
        "readlink" => path_at(args, 0).and_then(|p| match std::fs::read_link(&p) {
            Ok(to) => Ok(with_host(|h| {
                h.new_string(to.to_string_lossy().into_owned())
            })),
            Err(e) => Err(errno_error(
                e.raw_os_error().unwrap_or(0),
                "rb_readlink",
                Some(&p),
            )),
        }),
        "truncate" if args.len() == 2 => (|| {
            let (p, len) = (path_at(args, 0)?, to_int(&args[1])?);
            // SAFETY: a NUL-terminated path.
            let r = unsafe { libc::truncate(cstr(&p).as_ptr(), len) };
            done(r, "rb_file_s_truncate", &p)
        })(),
        "mkfifo" => (|| {
            let p = path_at(args, 0)?;
            let mode = args.get(1).map_or(Ok(0o666), to_int)? as libc::mode_t;
            // SAFETY: a NUL-terminated path.
            let r = unsafe { libc::mkfifo(cstr(&p).as_ptr(), mode) };
            done(r, "rb_file_s_mkfifo", &p)
        })(),
        "delete" | "unlink" => each_path(args, |p| {
            // SAFETY: a NUL-terminated path.
            unsafe { libc::unlink(p.as_ptr()) }
        }),
        "chmod" | "lchmod" if !args.is_empty() => (|| {
            let mode = to_int(&args[0])? as libc::mode_t;
            each_path(&args[1..], |p| {
                // SAFETY: a NUL-terminated path.
                unsafe { libc::chmod(p.as_ptr(), mode) }
            })
        })(),
        "chown" | "lchown" if args.len() >= 2 => (|| {
            let (uid, gid) = (owner_id(args.first())?, owner_id(args.get(1))?);
            each_path(&args[2..], |p| {
                // SAFETY: a NUL-terminated path.
                unsafe {
                    if name == "chown" {
                        libc::chown(p.as_ptr(), uid, gid)
                    } else {
                        libc::lchown(p.as_ptr(), uid, gid)
                    }
                }
            })
        })(),
        "utime" if args.len() >= 2 => (|| {
            let times = [timespec_arg(&args[0])?, timespec_arg(&args[1])?];
            each_path(&args[2..], |p| {
                // SAFETY: a NUL-terminated path and two timespecs.
                unsafe { libc::utimensat(libc::AT_FDCWD, p.as_ptr(), times.as_ptr(), 0) }
            })
        })(),
        // `File.umask` / `File.umask(mask)`: the previous mask either way.
        "umask" => (|| {
            let new = args.first().map(to_int).transpose()?;
            // SAFETY: `umask` cannot fail; reading it means setting it twice.
            let old = unsafe {
                let old = libc::umask(new.unwrap_or(0) as libc::mode_t);
                if new.is_none() {
                    libc::umask(old);
                }
                old
            };
            Ok(Value::Int(i64::from(old)))
        })(),
        _ => return None,
    })
}

/// `Kernel#test(cmd, file1, file2 = nil)`.
pub fn test(args: &[Value]) -> Result<Value, String> {
    let cmd = match args.first() {
        Some(Value::Int(n)) => char::from_u32(*n as u32).unwrap_or('\0'),
        Some(v) => with_host(|h| h.to_s(v)).chars().next().unwrap_or('\0'),
        None => '\0',
    };
    let unary = match cmd {
        'e' => "exist?",
        'f' => "file?",
        'd' => "directory?",
        's' => "size?",
        'z' => "zero?",
        'r' => "readable?",
        'w' => "writable?",
        'x' => "executable?",
        'R' => "readable_real?",
        'W' => "writable_real?",
        'X' => "executable_real?",
        'l' => "symlink?",
        'p' => "pipe?",
        'S' => "socket?",
        'b' => "blockdev?",
        'c' => "chardev?",
        'u' => "setuid?",
        'g' => "setgid?",
        'k' => "sticky?",
        'o' | 'O' => "owned?",
        'M' => "mtime",
        'A' => "atime",
        'C' => "ctime",
        '-' => "identical?",
        '=' | '<' | '>' if args.len() == 3 => {
            let time = |v: &Value| class_method("mtime", std::slice::from_ref(v));
            let (Some(a), Some(b)) = (time(&args[1]), time(&args[2])) else {
                return Ok(Value::Undef);
            };
            let op = if cmd == '=' {
                "=="
            } else if cmd == '<' {
                "<"
            } else {
                ">"
            };
            return crate::builtins::dispatch(&a?, op, &[b?], None);
        }
        _ => {
            return Err(raise_exc(
                "ArgumentError",
                &format!("unknown command '{cmd}'"),
            ))
        }
    };
    class_method(unary, &args[1..]).unwrap_or(Ok(Value::Undef))
}
