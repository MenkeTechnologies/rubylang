//! `TCPServer` and `TCPSocket` over `std::net`. A socket is a descriptor-backed
//! [`crate::io::Stream`], so everything `IO` reads and writes with works
//! on it; this module adds what is specific to sockets.

use crate::builtins::{errno_class, raise_exc, raise_exc_with, strerror_text, to_int};
use crate::host::{call_proc, io_id, with_host, IoCell, RKey};
use crate::io::{self, dispatch_io, errno_error, fileno, last_errno, Mode, Stream};
use fusevm::Value;
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::os::unix::io::{FromRawFd, IntoRawFd, RawFd};
use std::time::Duration;

/// The `Socket` constants, with the platform's own values.
pub const CONSTANTS: &[(&str, libc::c_int)] = &[
    ("AF_INET", libc::AF_INET),
    ("AF_INET6", libc::AF_INET6),
    ("AF_UNIX", libc::AF_UNIX),
    ("AF_UNSPEC", libc::AF_UNSPEC),
    ("PF_INET", libc::PF_INET),
    ("PF_INET6", libc::PF_INET6),
    ("PF_UNIX", libc::PF_UNIX),
    ("SOCK_STREAM", libc::SOCK_STREAM),
    ("SOCK_DGRAM", libc::SOCK_DGRAM),
    ("SOMAXCONN", libc::SOMAXCONN),
    ("SHUT_RD", libc::SHUT_RD),
    ("SHUT_WR", libc::SHUT_WR),
    ("SHUT_RDWR", libc::SHUT_RDWR),
    ("IPPROTO_IP", libc::IPPROTO_IP),
    ("IPPROTO_IPV6", libc::IPPROTO_IPV6),
    ("IPPROTO_TCP", libc::IPPROTO_TCP),
    ("IPPROTO_UDP", libc::IPPROTO_UDP),
    ("SOL_SOCKET", libc::SOL_SOCKET),
    ("SO_BROADCAST", libc::SO_BROADCAST),
    ("SO_KEEPALIVE", libc::SO_KEEPALIVE),
    ("SO_RCVBUF", libc::SO_RCVBUF),
    ("SO_REUSEADDR", libc::SO_REUSEADDR),
    ("SO_REUSEPORT", libc::SO_REUSEPORT),
    ("SO_SNDBUF", libc::SO_SNDBUF),
    ("TCP_NODELAY", libc::TCP_NODELAY),
];

/// A `setsockopt` level or option: its number, or its name with or without one
/// of `prefixes`.
fn constant_arg(v: &Value, prefixes: &[&str], unknown: &str) -> Result<libc::c_int, String> {
    let Some(name) = with_host(|h| h.as_symbol(v).or_else(|| h.as_str(v))) else {
        return Ok(to_int(v)? as libc::c_int);
    };
    let names = |c: &str| {
        c == name
            || prefixes
                .iter()
                .any(|p| c.strip_prefix(p) == Some(name.as_str()))
    };
    CONSTANTS
        .iter()
        .find(|(c, _)| prefixes.iter().any(|p| c.starts_with(p)) && names(c))
        .map(|(_, n)| *n)
        .ok_or_else(|| raise_exc("SocketError", &format!("{unknown}: {name}")))
}

/// `setsockopt(level, name, value)`: the value an Integer, true/false, or the
/// bytes of a String.
fn setsockopt(recv: &Value, args: &[Value]) -> Result<Value, String> {
    let [level, name, value] = args else {
        return Err(raise_exc(
            "ArgumentError",
            &format!(
                "wrong number of arguments (given {}, expected 3)",
                args.len()
            ),
        ));
    };
    let level = constant_arg(level, &["SOL_", "IPPROTO_"], "unknown protocol level")?;
    let (prefix, unknown) = match level {
        libc::IPPROTO_TCP => ("TCP_", "unknown TCP level option name"),
        _ => ("SO_", "unknown socket level option name"),
    };
    let name = constant_arg(name, &[prefix], unknown)?;
    let bytes = match value {
        Value::Bool(b) => libc::c_int::from(*b).to_ne_bytes().to_vec(),
        v if with_host(|h| h.as_str(v)).is_some() => with_host(|h| h.string_bytes(v)),
        v => (to_int(v)? as libc::c_int).to_ne_bytes().to_vec(),
    };
    // SAFETY: the pointer and length are of the live `bytes`.
    let r = unsafe {
        libc::setsockopt(
            fileno(recv)?,
            level,
            name,
            bytes.as_ptr().cast(),
            bytes.len() as libc::socklen_t,
        )
    };
    match r {
        0 => Ok(Value::Int(0)),
        _ => Err(errno_error(last_errno(), "", Some("setsockopt(2)"))),
    }
}

/// Connect to `host`, each of its addresses in turn, for at most `limit`.
fn connect(host: &str, port: u16, limit: Option<Duration>) -> std::io::Result<TcpStream> {
    let Some(limit) = limit else {
        return TcpStream::connect((host, port));
    };
    let mut last = std::io::Error::from(std::io::ErrorKind::TimedOut);
    for addr in (host, port).to_socket_addrs()? {
        match TcpStream::connect_timeout(&addr, limit) {
            Ok(s) => return Ok(s),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Parse a TCP port from an Integer or a numeric String argument.
fn port_arg(v: &Value) -> Result<u16, String> {
    let port = match with_host(|h| h.as_str(v)) {
        Some(s) => s.trim().parse().map_err(|_| {
            raise_exc(
                "SocketError",
                &format!("getaddrinfo: Servname not supported for ai_socktype: {s}"),
            )
        })?,
        None => to_int(v)?,
    };
    u16::try_from(port).map_err(|_| raise_exc("SocketError", "invalid port number"))
}

/// The exception for a failed `connect(2)`/`bind(2)`, or a name that does not
/// resolve.
fn socket_error(call: &str, host: &str, port: u16, e: &std::io::Error) -> String {
    match e.raw_os_error() {
        Some(code) => raise_exc_with(
            errno_class(code).unwrap_or("SystemCallError"),
            &format!(
                "{} - {call} for \"{host}\" port {port}",
                strerror_text(code)
            ),
            &[("errno", Value::Int(i64::from(code)))],
        ),
        None => {
            let text = e.to_string();
            let reason = text.rsplit("information: ").next().unwrap_or(&text);
            raise_exc(
                "Socket::ResolutionError",
                &format!("getaddrinfo(3): {reason}"),
            )
        }
    }
}

fn family(a: &SocketAddr) -> &'static str {
    if a.is_ipv6() {
        "AF_INET6"
    } else {
        "AF_INET"
    }
}

/// A read-write unbuffered stream over a socket descriptor.
fn alloc(fd: RawFd, class: &'static str, local: Option<SocketAddr>) -> Value {
    let mode = Mode {
        flags: libc::O_RDWR,
        ..Mode::read_only()
    };
    let mut s = Stream::new(fd, &mode, None, class);
    s.set_sync(true);
    s.address = local.map(|a| format!("{}, {}, {}", family(&a), a.ip(), a.port()));
    io::alloc(s)
}

/// `TCPServer.new([host,] port)` and `TCPSocket.new(host, port)`; `open` with a
/// block closes the socket after it.
pub fn class_new(
    cls: &str,
    name: &str,
    args: &[Value],
    block: Option<Value>,
) -> Result<Value, String> {
    let host_arg = |v: &Value, default: &str| {
        with_host(|h| h.as_str(v))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| default.to_string())
    };
    let sock = if cls == "TCPServer" {
        let (host, port) = match args {
            [p] => ("0.0.0.0".to_string(), port_arg(p)?),
            [h, p] => (host_arg(h, "0.0.0.0"), port_arg(p)?),
            _ => return Err(raise_exc("ArgumentError", "wrong number of arguments")),
        };
        let l = TcpListener::bind((host.as_str(), port))
            .map_err(|e| socket_error("bind(2)", &host, port, &e))?;
        let local = l.local_addr().ok();
        alloc(l.into_raw_fd(), "TCPServer", local)
    } else {
        let limit = match args.last() {
            Some(kw) if with_host(|h| h.is_kwargs(kw)) => {
                let given = with_host(|h| h.as_hash(kw)).unwrap_or_default();
                ["open_timeout", "connect_timeout"]
                    .iter()
                    .filter_map(|k| given.get(&RKey::Sym(k.to_string())))
                    .find(|v| !matches!(v, Value::Undef))
                    .map(crate::thread::duration_arg)
                    .transpose()?
            }
            _ => None,
        };
        let [h, p, ..] = args else {
            return Err(raise_exc("ArgumentError", "wrong number of arguments"));
        };
        let (host, port) = (host_arg(h, "127.0.0.1"), port_arg(p)?);
        let s = crate::host::gvl_blocking(|| connect(&host, port, limit)).map_err(|e| {
            if limit.is_some() && e.kind() == std::io::ErrorKind::TimedOut {
                let text = format!("user specified timeout for {host}:{port}");
                return raise_exc("IO::TimeoutError", &text);
            }
            socket_error("connect(2)", &host, port, &e)
        })?;
        let local = s.local_addr().ok();
        alloc(s.into_raw_fd(), "TCPSocket", local)
    };
    match block.filter(|_| name == "open") {
        Some(b) => {
            let r = call_proc(&b, std::slice::from_ref(&sock));
            io::close(&sock)?;
            r
        }
        None => Ok(sock),
    }
}

/// The address of this end (or the other one) of a socket.
fn address(v: &Value, peer: bool) -> Result<SocketAddr, String> {
    // SAFETY: the descriptor stays owned by the Stream: the wrapper is never
    // dropped.
    let s = std::mem::ManuallyDrop::new(unsafe { TcpStream::from_raw_fd(fileno(v)?) });
    let a = if peer { s.peer_addr() } else { s.local_addr() };
    a.map_err(|e| errno_error(e.raw_os_error().unwrap_or(0), "", None))
}

fn accept(v: &Value) -> Result<Value, String> {
    let fd = fileno(v)?;
    loop {
        if !crate::thread::wait_fd(fd, libc::POLLIN, None)? {
            return Ok(Value::Undef);
        }
        // SAFETY: the listener's descriptor; the peer address is read later.
        let conn = unsafe { libc::accept(fd, std::ptr::null_mut(), std::ptr::null_mut()) };
        if conn >= 0 {
            // SAFETY: sets descriptor flags only.
            unsafe { libc::fcntl(conn, libc::F_SETFD, libc::FD_CLOEXEC) };
            let sock = alloc(conn, "TCPSocket", None);
            let text = address(&sock, false)
                .ok()
                .map(|a| format!("{}, {}, {}", family(&a), a.ip(), a.port()));
            with_socket(&sock, |s| s.address = text);
            return Ok(sock);
        }
        match last_errno() {
            libc::EINTR | libc::EAGAIN | libc::ECONNABORTED => {}
            e => return Err(errno_error(e, "", Some("accept(2)"))),
        }
    }
}

fn with_socket(v: &Value, f: impl FnOnce(&mut Stream)) {
    let id = io_id(v);
    with_host(|h| {
        if let Some(IoCell::Stream(s)) = id.and_then(|i| h.io_handles.get_mut(i as usize)) {
            f(s);
        }
    });
}

/// Instance methods of `TCPServer` and `TCPSocket`: their own, then `IO`'s.
pub fn dispatch(
    recv: &Value,
    cls: &str,
    name: &str,
    args: &[Value],
    block: Option<Value>,
) -> Result<Value, String> {
    match name {
        "accept" if cls == "TCPServer" => accept(recv),
        "accept_nonblock" if cls == "TCPServer" => {
            if crate::thread::fd_ready(fileno(recv)?, libc::POLLIN) {
                return accept(recv);
            }
            if io::no_exception(args) {
                return Ok(with_host(|h| h.new_symbol("wait_readable")));
            }
            Err(raise_exc(
                "IO::EAGAINWaitReadable",
                "Resource temporarily unavailable - accept(2) would block",
            ))
        }
        "setsockopt" => setsockopt(recv, args),
        "listen" if cls == "TCPServer" => {
            // SAFETY: takes no pointers.
            unsafe { libc::listen(fileno(recv)?, to_int(&args[0])? as libc::c_int) };
            Ok(Value::Int(0))
        }
        // `[family, port, host, ip]`, with no reverse lookup.
        "addr" | "peeraddr" | "local_address" | "remote_address" => {
            let a = address(recv, matches!(name, "peeraddr" | "remote_address"))?;
            let ip = a.ip().to_string();
            Ok(with_host(|h| {
                let items = vec![
                    h.new_string(family(&a).to_string()),
                    Value::Int(i64::from(a.port())),
                    h.new_string(ip.clone()),
                    h.new_string(ip),
                ];
                h.new_array(items)
            }))
        }
        "shutdown" | "close_write" | "close_read" => {
            let how = match (name, args.first()) {
                ("close_write", _) => libc::SHUT_WR,
                ("close_read", _) => libc::SHUT_RD,
                (_, Some(Value::Int(n))) => *n as libc::c_int,
                (_, Some(v)) => match with_host(|h| h.to_s(v)).as_str() {
                    "RD" | "SHUT_RD" => libc::SHUT_RD,
                    "WR" | "SHUT_WR" => libc::SHUT_WR,
                    _ => libc::SHUT_RDWR,
                },
                (_, None) => libc::SHUT_RDWR,
            };
            // SAFETY: takes no pointers.
            unsafe { libc::shutdown(fileno(recv)?, how) };
            Ok(if name == "shutdown" {
                Value::Int(0)
            } else {
                Value::Undef
            })
        }
        "recv" => {
            let n = args.first().map_or(Ok(0), to_int)?;
            match dispatch_io(recv, "readpartial", &[Value::Int(n)], None) {
                Err(e) if e == "end of file reached" => {
                    with_host(|h| h.take_pending_exc());
                    Ok(Value::Undef)
                }
                r => r,
            }
        }
        "send" if args.len() > 1 => dispatch_io(recv, "write", &args[..1], None),
        _ => dispatch_io(recv, name, args, block),
    }
}
