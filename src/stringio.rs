//! `StringIO`: the reading and writing surface of `IO` over a String, which it
//! shares with its caller and edits in place (MRI's `stringio.c`). The state
//! sits in the object's ivars: `buf` (the String), `pos` and `lineno`, and the
//! `readable`/`writable`/`append` flags its mode and `close*` set.

use crate::builtins::{
    dispatch, io_printf_text, out_bytes, putc_text, puts_bytes, raise_exc, reader_enumerator,
    to_int,
};
use crate::host::{call_proc, has_pending_signal, with_host};
use crate::io::LineOpts;
use crate::rstr::RStr;
use fusevm::Value;

fn field(io: &Value, name: &str) -> Value {
    with_host(|h| h.ivar_of(io, name))
}

fn set_field(io: &Value, name: &str, v: Value) {
    with_host(|h| h.set_ivar_of(io, name, v));
}

fn number(io: &Value, name: &str) -> usize {
    match field(io, name) {
        Value::Int(n) => n.max(0) as usize,
        _ => 0,
    }
}

fn flag(io: &Value, name: &str) -> bool {
    with_host(|h| h.truthy(&h.ivar_of(io, name)))
}

fn set_pos(io: &Value, pos: usize) {
    set_field(io, "pos", Value::Int(pos as i64));
}

/// Read the unread bytes through `f`.
fn with_rest<R>(io: &Value, f: impl FnOnce(&[u8]) -> R) -> R {
    let (buf, pos) = (field(io, "buf"), number(io, "pos"));
    with_host(|h| {
        let bytes = h.str_bytes(&buf).unwrap_or_default();
        f(&bytes[pos.min(bytes.len())..])
    })
}

fn size(io: &Value) -> usize {
    let buf = field(io, "buf");
    with_host(|h| h.str_bytes(&buf).map_or(0, |b| b.len()))
}

/// Take the next `n` unread bytes.
fn take(io: &Value, n: usize) -> Vec<u8> {
    let out = with_rest(io, |r| r[..n.min(r.len())].to_vec());
    set_pos(io, number(io, "pos") + out.len());
    out
}

/// Replace the buffer's bytes, keeping its encoding.
fn set_bytes(buf: &Value, bytes: Vec<u8>) {
    with_host(|h| {
        let content = match h.string_encoding(buf) {
            Some(enc) if enc != crate::host::BROKEN_UTF8 => RStr::Bytes(bytes, enc),
            _ => RStr::from_utf8(bytes),
        };
        h.set_rstr(buf, content);
    });
}

/// A String of bytes read, in the buffer's encoding.
fn text(io: &Value, bytes: Vec<u8>) -> Value {
    let s = with_host(|h| h.new_string(String::new()));
    let buf = field(io, "buf");
    with_host(|h| {
        let content = match h.string_encoding(&buf) {
            Some(enc) if enc != crate::host::BROKEN_UTF8 => RStr::Bytes(bytes, enc),
            _ => RStr::from_utf8(bytes),
        };
        h.set_rstr(&s, content);
    });
    s
}

fn need(io: &Value, what: &str) -> Result<(), String> {
    if flag(io, what) {
        return Ok(());
    }
    let verb = if what == "readable" {
        "reading"
    } else {
        "writing"
    };
    Err(raise_exc("IOError", &format!("not opened for {verb}")))
}

/// Write at the cursor over what is there (at the end in append mode), leaving
/// the cursor after it.
fn write(io: &Value, v: &Value) -> Result<usize, String> {
    let new = out_bytes(v);
    if new.is_empty() {
        return Ok(0);
    }
    let buf = field(io, "buf");
    let len = size(io);
    let at = if flag(io, "append") {
        len
    } else {
        number(io, "pos")
    };
    let plain = |v: &Value| with_host(|h| h.string_encoding(v).is_none());
    if at == len && plain(&buf) && plain(v) && with_host(|h| h.as_str(v)).is_some() {
        // The usual case, appending text: no copy of the buffer.
        dispatch(&buf, "<<", std::slice::from_ref(v), None)?;
    } else {
        let mut all = with_host(|h| h.string_bytes(&buf));
        if at > all.len() {
            all.resize(at, 0);
        }
        let end = (at + new.len()).min(all.len());
        all.splice(at..end, new.iter().copied());
        set_bytes(&buf, all);
    }
    set_pos(io, at + new.len());
    Ok(new.len())
}

fn write_bytes(io: &Value, bytes: Vec<u8>) -> Result<usize, String> {
    let s = with_host(|h| h.new_utf8_from_bytes(bytes));
    write(io, &s)
}

/// The next line under `opts`, or `None` at the end.
fn take_line(io: &Value, opts: &LineOpts) -> Option<Vec<u8>> {
    let (skip, line, used) = with_rest(io, |rest| {
        let paragraph = opts.sep.as_ref().is_some_and(Vec::is_empty);
        let newlines = |b: &[u8]| b.iter().take_while(|c| **c == b'\n').count();
        let skip = if paragraph { newlines(rest) } else { 0 };
        let rest = &rest[skip..];
        let sep: &[u8] = match &opts.sep {
            Some(s) if s.is_empty() => b"\n\n",
            Some(s) => s,
            None => b"",
        };
        let found = match sep {
            [] => None,
            _ => rest
                .windows(sep.len())
                .position(|w| w == sep)
                .map(|i| i + sep.len()),
        };
        let mut end = found.unwrap_or(rest.len());
        let mut ended = found.is_some();
        if let Some(l) = opts.limit.filter(|l| *l < end) {
            // A limit never splits a character.
            end = l;
            while end < rest.len() && rest[end] & 0xc0 == 0x80 {
                end += 1;
            }
            ended = false;
        }
        let mut line = rest[..end].to_vec();
        let used = end + if paragraph { newlines(&rest[end..]) } else { 0 };
        if opts.chomp && ended {
            line.truncate(end - sep.len());
            if sep == b"\n" && line.last() == Some(&b'\r') {
                line.pop();
            }
        }
        (skip, line, used)
    });
    if used == 0 && opts.limit != Some(0) {
        return None;
    }
    set_pos(io, number(io, "pos") + skip + used);
    set_field(io, "lineno", Value::Int(number(io, "lineno") as i64 + 1));
    Some(line)
}

/// The next character's bytes, `None` at the end.
fn take_char(io: &Value) -> Option<Vec<u8>> {
    let single = {
        let buf = field(io, "buf");
        with_host(|h| h.string_encoding(&buf)).is_some_and(|e| e != crate::host::BROKEN_UTF8)
    };
    let n = with_rest(io, |r| match r.first() {
        None => 0,
        Some(_) if single => 1,
        Some(b) => {
            let want = match b {
                0xc2..=0xdf => 2,
                0xe0..=0xef => 3,
                0xf0..=0xf4 => 4,
                _ => 1,
            };
            1 + r[1..]
                .iter()
                .take(want - 1)
                .take_while(|c| **c & 0xc0 == 0x80)
                .count()
        }
    });
    (n > 0).then(|| take(io, n))
}

/// `StringIO.new(string = +"", mode = "r+")`, or `StringIO.open` with its block.
pub fn new(args: &[Value], block: Option<Value>) -> Result<Value, String> {
    let io = with_host(|h| h.new_object("StringIO"));
    initialize(&io, args)?;
    match block {
        Some(b) => call_proc(&b, &[io]),
        None => Ok(io),
    }
}

pub fn initialize(io: &Value, args: &[Value]) -> Result<(), String> {
    let buf = match args.first() {
        None | Some(Value::Undef) => with_host(|h| h.new_string(String::new())),
        Some(s) if with_host(|h| h.as_str(s)).is_some() => s.clone(),
        Some(s) => {
            let s = crate::builtins::implicit_str(s)?;
            with_host(|h| h.new_string(s))
        }
    };
    let frozen = with_host(|h| h.is_frozen(&buf));
    let (read, writes, append) = match args.get(1) {
        None => (true, !frozen, false),
        Some(m) => {
            let mode = crate::io::mode_from_args(std::slice::from_ref(m))?;
            let access = mode.flags & libc::O_ACCMODE;
            let writes = access != libc::O_RDONLY;
            if writes && frozen {
                return Err(crate::io::errno_error(libc::EACCES, "", None));
            }
            if mode.flags & libc::O_TRUNC != 0 {
                set_bytes(&buf, Vec::new());
            }
            (
                access != libc::O_WRONLY,
                writes,
                mode.flags & libc::O_APPEND != 0,
            )
        }
    };
    with_host(|h| {
        h.set_ivar_of(io, "buf", buf);
        h.set_ivar_of(io, "pos", Value::Int(0));
        h.set_ivar_of(io, "lineno", Value::Int(0));
        h.set_ivar_of(io, "readable", Value::Bool(read));
        h.set_ivar_of(io, "writable", Value::Bool(writes));
        h.set_ivar_of(io, "append", Value::Bool(append));
    });
    Ok(())
}

/// The public methods, for `respond_to?`.
pub const METHODS: &[&str] = &[
    "string",
    "string=",
    "write",
    "syswrite",
    "write_nonblock",
    "<<",
    "print",
    "printf",
    "putc",
    "puts",
    "gets",
    "readline",
    "readlines",
    "each",
    "each_line",
    "each_char",
    "each_byte",
    "getc",
    "readchar",
    "getbyte",
    "readbyte",
    "ungetc",
    "ungetbyte",
    "read",
    "pread",
    "readpartial",
    "sysread",
    "read_nonblock",
    "rewind",
    "pos",
    "tell",
    "pos=",
    "seek",
    "eof",
    "eof?",
    "size",
    "length",
    "truncate",
    "lineno",
    "lineno=",
    "close",
    "close_read",
    "close_write",
    "closed?",
    "closed_read?",
    "closed_write?",
    "sync",
    "sync=",
    "flush",
    "fsync",
    "fileno",
    "pid",
    "tty?",
    "isatty",
    "binmode",
    "reopen",
    "external_encoding",
    "internal_encoding",
    "set_encoding",
];

/// Instance methods; `None` for a name that is not `StringIO`'s own.
pub fn method(
    io: &Value,
    name: &str,
    args: &[Value],
    block: Option<Value>,
) -> Option<Result<Value, String>> {
    if !METHODS.contains(&name) {
        return None;
    }
    Some(call(io, name, args, block))
}

fn call(io: &Value, name: &str, args: &[Value], block: Option<Value>) -> Result<Value, String> {
    let eof = || raise_exc("EOFError", "end of file reached");
    let int = |i: usize| args.get(i).map_or(Ok(0), to_int);
    let or_nil = |bytes: Option<Vec<u8>>| bytes.map_or(Value::Undef, |b| text(io, b));
    match name {
        "write" | "syswrite" | "write_nonblock" | "<<" | "print" | "printf" | "putc" | "puts" => {
            need(io, "writable")?
        }
        "gets" | "readline" | "readlines" | "each" | "each_line" | "each_char" | "each_byte"
        | "getc" | "readchar" | "getbyte" | "readbyte" | "ungetc" | "ungetbyte" | "read"
        | "pread" | "readpartial" | "sysread" | "read_nonblock" | "eof" | "eof?" => {
            need(io, "readable")?
        }
        _ => {}
    }
    match name {
        "string" => Ok(field(io, "buf")),
        "string=" => {
            set_field(io, "buf", args[0].clone());
            set_pos(io, 0);
            set_field(io, "lineno", Value::Int(0));
            Ok(args[0].clone())
        }
        "write" | "syswrite" | "write_nonblock" => {
            let mut total = 0;
            for a in args {
                total += write(io, a)?;
            }
            Ok(Value::Int(total as i64))
        }
        "<<" => write(io, &args[0]).map(|_| io.clone()),
        "print" => {
            if args.is_empty() {
                write(io, &with_host(|h| h.get_global("_")))?;
            }
            for a in args {
                write(io, a)?;
            }
            Ok(Value::Undef)
        }
        "printf" => {
            write_bytes(io, io_printf_text(args)?.into_bytes())?;
            Ok(Value::Undef)
        }
        "putc" => {
            write_bytes(io, putc_text(&args[0])?.into_bytes())?;
            Ok(args[0].clone())
        }
        "puts" => {
            let mut out = Vec::new();
            for a in args {
                puts_bytes(a, &mut out, &mut Vec::new());
            }
            if args.is_empty() {
                out.push(b'\n');
            }
            write_bytes(io, out)?;
            Ok(Value::Undef)
        }
        "gets" | "readline" => {
            let line = or_nil(take_line(io, &LineOpts::parse(args)?));
            with_host(|h| h.set_global("_", line.clone()));
            if name == "readline" && matches!(line, Value::Undef) {
                return Err(eof());
            }
            Ok(line)
        }
        "readlines" => {
            let opts = line_opts(name, args)?;
            let mut lines = Vec::new();
            while let Some(l) = take_line(io, &opts) {
                lines.push(text(io, l));
            }
            Ok(with_host(|h| h.new_array(lines)))
        }
        "each" | "each_line" | "each_char" | "each_byte" => {
            let Some(b) = block else {
                return reader_enumerator(io, name, args);
            };
            let opts = match name {
                "each" | "each_line" => line_opts("each_line", args)?,
                _ => LineOpts::parse(&[])?,
            };
            loop {
                let next = match name {
                    "each_char" => take_char(io).map(|c| text(io, c)),
                    "each_byte" => take(io, 1).first().map(|b| Value::Int(i64::from(*b))),
                    _ => take_line(io, &opts).map(|l| text(io, l)),
                };
                let Some(v) = next else { break };
                call_proc(&b, &[v])?;
                if has_pending_signal() {
                    break;
                }
            }
            Ok(io.clone())
        }
        "getc" => Ok(or_nil(take_char(io))),
        "readchar" => take_char(io).map(|c| text(io, c)).ok_or_else(eof),
        "getbyte" | "readbyte" => match take(io, 1).first() {
            Some(b) => Ok(Value::Int(i64::from(*b))),
            None if name == "getbyte" => Ok(Value::Undef),
            None => Err(eof()),
        },
        "ungetc" | "ungetbyte" => {
            let back = match &args[0] {
                Value::Undef => return Ok(Value::Undef),
                Value::Int(n) if name == "ungetc" => char::from_u32(*n as u32)
                    .map(|c| c.to_string().into_bytes())
                    .unwrap_or_default(),
                Value::Int(n) => vec![*n as u8],
                s => with_host(|h| h.string_bytes(s)),
            };
            let buf = field(io, "buf");
            let mut all = with_host(|h| h.string_bytes(&buf));
            let pos = number(io, "pos");
            if pos > all.len() {
                all.resize(pos, 0);
            }
            // It takes the place of what was just read, growing at the front
            // when there is not room.
            let from = pos.saturating_sub(back.len());
            all.splice(from..pos, back);
            set_bytes(&buf, all);
            set_pos(io, from);
            Ok(Value::Undef)
        }
        "read" | "readpartial" | "sysread" | "read_nonblock" => {
            let limit = match args.first() {
                None | Some(Value::Undef) => None,
                Some(v) => Some(to_int(v)?),
            };
            let out = match limit {
                Some(n) if n < 0 => {
                    return Err(raise_exc(
                        "ArgumentError",
                        &format!("negative length {n} given"),
                    ))
                }
                Some(n) => {
                    let bytes = take(io, n as usize);
                    if n > 0 && bytes.is_empty() {
                        return if name == "read" {
                            Ok(Value::Undef)
                        } else {
                            Err(eof())
                        };
                    }
                    with_host(|h| h.new_byte_string(bytes, "ASCII-8BIT"))
                }
                None => text(io, take(io, usize::MAX)),
            };
            match args.get(1).filter(|b| with_host(|h| h.as_str(b)).is_some()) {
                Some(b) => dispatch(b, "replace", &[out], None),
                None => Ok(out),
            }
        }
        "pread" => {
            let (n, at) = (int(0)?.max(0) as usize, int(1)?.max(0) as usize);
            let all = with_host(|h| h.string_bytes(&h.ivar_of(io, "buf")));
            if at >= all.len() && n > 0 {
                return Err(eof());
            }
            let part = all[at.min(all.len())..(at + n).min(all.len())].to_vec();
            Ok(with_host(|h| h.new_byte_string(part, "ASCII-8BIT")))
        }
        "rewind" => {
            set_pos(io, 0);
            set_field(io, "lineno", Value::Int(0));
            Ok(Value::Int(0))
        }
        "pos" | "tell" => Ok(field(io, "pos")),
        "pos=" | "seek" => {
            let whence = match args.get(1) {
                None => 0,
                Some(Value::Int(n)) => *n,
                Some(v) => match with_host(|h| h.to_s(v)).as_str() {
                    "CUR" => 1,
                    "END" => 2,
                    _ => 0,
                },
            };
            let base = match whence {
                1 => number(io, "pos") as i64,
                2 => size(io) as i64,
                _ => 0,
            };
            let at = usize::try_from(base + int(0)?)
                .map_err(|_| crate::io::errno_error(libc::EINVAL, "", None))?;
            set_pos(io, at);
            Ok(if name == "seek" {
                Value::Int(0)
            } else {
                args[0].clone()
            })
        }
        "eof" | "eof?" => Ok(Value::Bool(with_rest(io, <[u8]>::is_empty))),
        "size" | "length" => Ok(Value::Int(size(io) as i64)),
        "truncate" => {
            let n = int(0)?.max(0) as usize;
            let buf = field(io, "buf");
            let mut all = with_host(|h| h.string_bytes(&buf));
            all.resize(n, 0);
            set_bytes(&buf, all);
            Ok(Value::Int(0))
        }
        "lineno" => Ok(field(io, "lineno")),
        "lineno=" => {
            set_field(io, "lineno", Value::Int(int(0)?));
            Ok(args[0].clone())
        }
        "close" | "close_read" | "close_write" => {
            for (what, method) in [("readable", "close_read"), ("writable", "close_write")] {
                if name == method && !flag(io, what) {
                    let way = &method[6..];
                    let verb = if way == "read" { "reading" } else { "writing" };
                    return Err(raise_exc(
                        "IOError",
                        &format!("closing non-duplex IO for {verb}"),
                    ));
                }
                if name == "close" || name == method {
                    set_field(io, what, Value::Bool(false));
                }
            }
            Ok(Value::Undef)
        }
        "closed?" => Ok(Value::Bool(!flag(io, "readable") && !flag(io, "writable"))),
        "closed_read?" => Ok(Value::Bool(!flag(io, "readable"))),
        "closed_write?" => Ok(Value::Bool(!flag(io, "writable"))),
        "sync" => Ok(Value::Bool(true)),
        "sync=" => Ok(args[0].clone()),
        "fsync" => Ok(Value::Int(0)),
        "fileno" | "pid" | "internal_encoding" => Ok(Value::Undef),
        "tty?" | "isatty" => Ok(Value::Bool(false)),
        "external_encoding" => dispatch(&field(io, "buf"), "encoding", &[], None),
        "set_encoding" => {
            if let Some(enc) = args.first().filter(|e| !matches!(e, Value::Undef)) {
                dispatch(
                    &field(io, "buf"),
                    "force_encoding",
                    std::slice::from_ref(enc),
                    None,
                )?;
            }
            Ok(io.clone())
        }
        "reopen" => {
            initialize(io, args)?;
            Ok(io.clone())
        }
        // `flush` and `binmode` have nothing to do.
        _ => Ok(io.clone()),
    }
}

/// Line options for a method that reads many lines, where a zero limit would
/// never end.
fn line_opts(name: &str, args: &[Value]) -> Result<LineOpts, String> {
    let opts = LineOpts::parse(args)?;
    if opts.limit == Some(0) {
        return Err(raise_exc(
            "ArgumentError",
            &format!("invalid limit: 0 for {name}"),
        ));
    }
    Ok(opts)
}
