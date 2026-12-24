//! `Thread`, `Mutex`, `Monitor`, `Queue`, `ConditionVariable` and `Timeout`,
//! and the asynchronous interrupts they and signals deliver.
//!
//! One Ruby thread runs at a time, under the GVL. Anything that waits does so
//! through [`park_until`] (another Ruby thread will make it ready) or
//! [`wait_fd`] / [`interruptible`] (the kernel will), which release the GVL and
//! notice interrupts. A pending interrupt is taken at the next method or block
//! call, by [`poll_interrupts`].
//!
//! A native service thread, started on first need, turns deadlines and caught
//! signals into interrupts, kicks a target out of a blocking system call, and
//! asks the running thread to let others run.

use crate::builtins::{dispatch, raise_exc, raise_exc_with};
use crate::host::{call_proc, gvl_blocking, has_pending_signal, with_host, RubyHost};
use fusevm::Value;
use std::collections::VecDeque;
use std::os::unix::io::RawFd;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Something another thread, a deadline or a signal wants a thread to do.
enum Event {
    /// `Thread#raise`.
    Raise(Value),
    /// `Thread#kill`.
    Kill,
    /// The deadline of the `Timeout.timeout` with this token has passed.
    Expired(u64),
    /// A caught signal, for the main thread.
    Signal(i32),
}

/// The part of a Ruby thread other threads reach without the GVL.
pub struct Control {
    pub id: u64,
    pthread: libc::pthread_t,
    events: Mutex<VecDeque<Event>>,
    /// In a system call a kick has to interrupt.
    in_syscall: AtomicBool,
    /// Waiting for something: `Thread#status` is `"sleep"`.
    sleeping: AtomicBool,
    /// `Thread#wakeup`/`#run` was called.
    woken: AtomicBool,
    /// `Thread#kill` was taken; the thread is unwinding.
    pub killed: AtomicBool,
}

impl Control {
    fn for_this_thread() -> Arc<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Arc::new(Control {
            id: NEXT.fetch_add(1, SeqCst),
            // SAFETY: always succeeds for the calling thread.
            pthread: unsafe { libc::pthread_self() },
            events: Mutex::new(VecDeque::new()),
            in_syscall: AtomicBool::new(false),
            sleeping: AtomicBool::new(false),
            woken: AtomicBool::new(false),
            killed: AtomicBool::new(false),
        })
    }
    pub fn is_sleeping(&self) -> bool {
        self.sleeping.load(SeqCst)
    }
    fn post(self: &Arc<Self>, e: Event) {
        self.events.lock().unwrap().push_back(e);
        PENDING.fetch_add(1, SeqCst);
        INTERRUPT.store(true, SeqCst);
        kick(self.clone());
        wake_parked();
    }
}

thread_local! {
    static CONTROL: Arc<Control> = Control::for_this_thread();
    /// Tokens of the `Timeout.timeout` blocks open on this thread.
    static TIMEOUTS: std::cell::RefCell<Vec<(u64, Value)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The calling thread's control block.
pub fn control() -> Arc<Control> {
    CONTROL.with(Arc::clone)
}

/// Something may be waiting for the running thread: the one word every call
/// checks.
static INTERRUPT: AtomicBool = AtomicBool::new(false);
/// Events posted and not yet taken.
static PENDING: AtomicUsize = AtomicUsize::new(0);
/// The running thread's time slice is over.
static SLICE_OVER: AtomicBool = AtomicBool::new(false);
/// Threads waiting for the GVL.
pub static GVL_WAITERS: AtomicUsize = AtomicUsize::new(0);
/// Times the GVL has been taken: a yielding thread watches it to hand over.
pub static GVL_TAKEN: AtomicU64 = AtomicU64::new(0);

/// How long a thread runs before others get a turn (`TIME_QUANTUM_MSEC`).
const TIME_SLICE: Duration = Duration::from_millis(100);

/// Take a pending interrupt, if any. `Ok(true)` means the thread is unwinding
/// (a kill, or an expired timeout) and the caller must return at once.
#[inline]
pub fn poll_interrupts() -> Result<bool, String> {
    if !INTERRUPT.load(std::sync::atomic::Ordering::Relaxed) {
        return Ok(false);
    }
    take_interrupts()
}

#[cold]
fn take_interrupts() -> Result<bool, String> {
    if has_pending_signal() {
        return Ok(false);
    }
    INTERRUPT.store(false, SeqCst);
    if SLICE_OVER.swap(false, SeqCst) && GVL_WAITERS.load(SeqCst) > 0 {
        yield_gvl();
    }
    let me = control();
    loop {
        let next = me.events.lock().unwrap().pop_front();
        let Some(event) = next else { break };
        if PENDING.fetch_sub(1, SeqCst) > 1 {
            INTERRUPT.store(true, SeqCst);
        }
        match event {
            Event::Raise(exc) => {
                return Err(crate::builtins::raise_object(&exc));
            }
            Event::Kill => {
                me.killed.store(true, SeqCst);
                crate::host::raise_kill_signal();
                return Ok(true);
            }
            Event::Expired(token) => {
                let open = TIMEOUTS.with(|t| {
                    t.borrow()
                        .iter()
                        .find(|(k, _)| *k == token)
                        .map(|(_, v)| v.clone())
                });
                match open {
                    // The block already finished.
                    None => {}
                    // With a class given, that is raised inside the block.
                    Some(exc) if !matches!(exc, Value::Undef) => {
                        return Err(crate::builtins::raise_object(&exc));
                    }
                    // Otherwise the block is unwound past its own rescues.
                    Some(_) => {
                        crate::host::raise_timeout_signal(token);
                        return Ok(true);
                    }
                }
            }
            Event::Signal(sig) => {
                crate::process::deliver_signal(sig)?;
                if has_pending_signal() {
                    return Ok(true);
                }
            }
        }
    }
    if PENDING.load(SeqCst) > 0 {
        // For another thread: let it run and take it.
        INTERRUPT.store(true, SeqCst);
        if GVL_WAITERS.load(SeqCst) > 0 {
            yield_gvl();
        }
    }
    Ok(false)
}

/// `Thread.pass`, and the end of a time slice: give the GVL to a waiter.
pub fn yield_gvl() {
    let taken = GVL_TAKEN.load(SeqCst);
    gvl_blocking(|| {
        // The mutex under the GVL is not fair, so wait for the hand-over.
        for _ in 0..200 {
            if GVL_TAKEN.load(SeqCst) != taken || GVL_WAITERS.load(SeqCst) == 0 {
                break;
            }
            std::thread::sleep(Duration::from_micros(50));
        }
    });
}

// ---- Parking ----------------------------------------------------------------

/// Bumped whenever something a parked thread may be waiting for changes.
static CHANGES: Mutex<u64> = Mutex::new(0);
static CHANGED: Condvar = Condvar::new();

/// Tell parked threads to look again.
pub fn wake_parked() {
    *CHANGES.lock().unwrap() += 1;
    CHANGED.notify_all();
}

/// Wait until `ready` answers a value, the deadline passes (`Ok(None)`), or an
/// interrupt unwinds the thread (`Ok(None)` with a signal pending). `ready`
/// runs under the GVL, so what it sees and does is atomic to other threads.
/// With no deadline and nobody left to make it ready, that is a deadlock.
fn park_until<T>(
    deadline: Option<Instant>,
    detect_deadlock: bool,
    mut ready: impl FnMut() -> Option<T>,
) -> Result<Option<T>, String> {
    let me = control();
    loop {
        let seen = *CHANGES.lock().unwrap();
        if let Some(v) = ready() {
            return Ok(Some(v));
        }
        if deadline.is_some_and(|d| Instant::now() >= d) {
            return Ok(None);
        }
        let forever = detect_deadlock && deadline.is_none();
        if forever {
            with_host(|h| h.parked_forever += 1);
        }
        me.sleeping.store(true, SeqCst);
        gvl_blocking(|| {
            let mut now = CHANGES.lock().unwrap();
            // The bounded wait is a backstop; every change notifies.
            let limit = Duration::from_millis(100);
            let wait = deadline.map_or(limit, |d| {
                d.saturating_duration_since(Instant::now()).min(limit)
            });
            if *now == seen {
                now = CHANGED.wait_timeout(now, wait).unwrap().0;
            }
            drop(now);
        });
        me.sleeping.store(false, SeqCst);
        if forever {
            let stuck = with_host(|h| {
                let stuck = h.parked_forever > h.live_threads;
                h.parked_forever -= 1;
                stuck
            });
            if stuck && is_main() && nothing_pending() && ready_never(seen) {
                return Err(raise_exc("fatal", "No live threads left. Deadlock?"));
            }
        }
        if poll_interrupts()? {
            return Ok(None);
        }
    }
}

/// Nothing changed since `seen`: the threads counted as stuck still are.
fn ready_never(seen: u64) -> bool {
    *CHANGES.lock().unwrap() == seen
}

fn nothing_pending() -> bool {
    PENDING.load(SeqCst) == 0
        && service().state.lock().unwrap().timers.is_empty()
        && !crate::process::any_traps()
}

fn is_main() -> bool {
    crate::host::on_main_thread()
}

// ---- System calls -----------------------------------------------------------

/// Run a system call that may block: the GVL is released, and a kick makes the
/// call return `EINTR`.
pub fn interruptible<R>(call: impl FnOnce() -> R) -> R {
    let me = control();
    me.in_syscall.store(true, SeqCst);
    me.sleeping.store(true, SeqCst);
    let r = gvl_blocking(call);
    me.in_syscall.store(false, SeqCst);
    me.sleeping.store(false, SeqCst);
    r
}

/// Whether `fd` is ready for `events` now.
pub fn fd_ready(fd: RawFd, events: i16) -> bool {
    let mut p = libc::pollfd {
        fd,
        events,
        revents: 0,
    };
    // SAFETY: one initialized pollfd. Any answer, errors included, means the
    // operation itself will not wait.
    unsafe { libc::poll(&mut p, 1, 0) > 0 }
}

/// Wait for `fd`. False when the limit passed, or an interrupt is unwinding the
/// thread.
pub fn wait_fd(fd: RawFd, events: i16, limit: Option<Duration>) -> Result<bool, String> {
    if fd_ready(fd, events) {
        return Ok(true);
    }
    let deadline = limit.map(|l| Instant::now() + l);
    loop {
        if poll_interrupts()? {
            return Ok(false);
        }
        let ms = match deadline {
            None => -1,
            Some(d) => {
                let left = d.saturating_duration_since(Instant::now());
                left.as_micros().div_ceil(1000).min(i32::MAX as u128) as i32
            }
        };
        let mut p = libc::pollfd {
            fd,
            events,
            revents: 0,
        };
        // SAFETY: one initialized pollfd that outlives the call.
        let n = interruptible(|| unsafe { libc::poll(&mut p, 1, ms) });
        if n > 0 {
            return Ok(true);
        }
        if n == 0 && deadline.is_some() {
            return Ok(false);
        }
    }
}

/// A time interval argument.
pub fn duration_arg(v: &Value) -> Result<Duration, String> {
    let secs = match v {
        Value::Int(n) => *n as f64,
        Value::Float(f) => *f,
        v => match with_host(|h| h.as_rational(v)) {
            Some(r) => crate::builtins::rational_to_f64(&r),
            None => {
                return Err(raise_exc(
                    "TypeError",
                    &format!(
                        "can't convert {} into time interval",
                        with_host(|h| h.class_of(v))
                    ),
                ))
            }
        },
    };
    if secs.is_nan() {
        return Err(raise_exc("RangeError", "NaN out of Time range"));
    }
    if secs < 0.0 {
        return Err(raise_exc(
            "ArgumentError",
            "time interval must not be negative",
        ));
    }
    Ok(Duration::from_secs_f64(secs.min(f64::from(u32::MAX))))
}

/// `Kernel#sleep`: the whole wall-clock seconds that ticked over meanwhile.
pub fn sleep(limit: Option<Duration>) -> Result<Value, String> {
    let wall = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64)
    };
    let began = wall();
    let me = control();
    me.woken.store(false, SeqCst);
    park_until(limit.map(|l| Instant::now() + l), false, || {
        me.woken.swap(false, SeqCst).then_some(())
    })?;
    Ok(Value::Int(wall() - began))
}

/// `Thread.stop`.
fn stop() -> Result<Value, String> {
    let me = control();
    me.woken.store(false, SeqCst);
    park_until(None, true, || me.woken.swap(false, SeqCst).then_some(()))?;
    Ok(Value::Undef)
}

/// `IO.select(read, write = nil, error = nil, timeout = nil)`.
pub fn select(args: &[Value]) -> Result<Value, String> {
    let limit = match args.get(3) {
        None | Some(Value::Undef) => None,
        Some(t) => Some(duration_arg(t)?),
    };
    let mut fds: Vec<libc::pollfd> = Vec::new();
    let mut owners: Vec<(usize, Value)> = Vec::new();
    let mut ready: [Vec<Value>; 3] = Default::default();
    for (set, events) in [libc::POLLIN, libc::POLLOUT, libc::POLLPRI]
        .into_iter()
        .enumerate()
    {
        let Some(list) = args.get(set).filter(|v| !matches!(v, Value::Undef)) else {
            continue;
        };
        for v in with_host(|h| h.as_array(list)).unwrap_or_default() {
            let io = crate::io::to_io(&v)?;
            if set == 0 && crate::io::has_buffered(&io) {
                ready[0].push(v);
                continue;
            }
            fds.push(libc::pollfd {
                fd: crate::io::fileno(&io)?,
                events,
                revents: 0,
            });
            owners.push((set, v));
        }
    }
    let deadline = if ready[0].is_empty() {
        limit.map(|l| Instant::now() + l)
    } else {
        Some(Instant::now())
    };
    loop {
        if poll_interrupts()? {
            return Ok(Value::Undef);
        }
        let ms = deadline.map_or(-1, |d| {
            let left = d.saturating_duration_since(Instant::now());
            left.as_micros().div_ceil(1000).min(i32::MAX as u128) as i32
        });
        let (ptr, n) = (fds.as_mut_ptr() as usize, fds.len() as libc::nfds_t);
        // SAFETY: `fds` holds `n` initialized entries and outlives the call.
        let got = interruptible(|| unsafe { libc::poll(ptr as *mut libc::pollfd, n, ms) });
        if got > 0 || !ready[0].is_empty() {
            break;
        }
        if got == 0 && deadline.is_some() {
            return Ok(Value::Undef);
        }
    }
    for (p, (set, v)) in fds.iter().zip(owners) {
        if p.revents != 0 {
            ready[set].push(v);
        }
    }
    Ok(with_host(|h| {
        let sets = ready.into_iter().map(|r| h.new_array(r)).collect();
        h.new_array(sets)
    }))
}

// ---- The service thread -------------------------------------------------------

struct Timer {
    at: Instant,
    token: u64,
    target: Arc<Control>,
}

#[derive(Default)]
struct ServiceState {
    timers: Vec<Timer>,
    /// Threads with events to be interrupted out of a system call.
    kicks: Vec<Arc<Control>>,
    /// More than one Ruby thread exists, so slices are timed.
    slicing: bool,
    running: bool,
}

struct Service {
    state: Mutex<ServiceState>,
}

/// The write end of the pipe that wakes the service thread: the only thing a
/// signal handler touches besides the caught-signal bits.
static WAKE_FD: AtomicI32 = AtomicI32::new(-1);
/// Caught and not yet delivered, one bit per signal.
static CAUGHT: AtomicU64 = AtomicU64::new(0);
/// The thread signals are delivered to.
static MAIN: Mutex<Option<Arc<Control>>> = Mutex::new(None);

/// The signal that interrupts a system call; its handler does nothing.
const KICK: i32 = libc::SIGVTALRM;

fn service() -> &'static Service {
    static SERVICE: OnceLock<Service> = OnceLock::new();
    SERVICE.get_or_init(|| Service {
        state: Mutex::new(ServiceState::default()),
    })
}

fn wake_service() {
    let fd = WAKE_FD.load(SeqCst);
    if fd >= 0 {
        // SAFETY: a one-byte write to our own non-blocking pipe.
        unsafe { libc::write(fd, [0u8].as_ptr().cast(), 1) };
    }
}

extern "C" fn on_kick(_: libc::c_int) {}

/// The handler of every caught signal: note it and wake the service thread.
/// Only async-signal-safe calls.
extern "C" fn on_signal(sig: libc::c_int) {
    CAUGHT.fetch_or(1 << sig, SeqCst);
    wake_service();
}

/// Install `on_signal` for `sig`; the calling program's main thread takes it.
pub fn catch_signal(sig: i32) {
    MAIN.lock().unwrap().get_or_insert_with(control);
    ensure_service(&mut service().state.lock().unwrap());
    install_handler(sig, on_signal as *const () as usize);
}

/// Set a signal's disposition: a handler address, `SIG_DFL` or `SIG_IGN`.
pub fn install_handler(sig: i32, handler: usize) {
    // SAFETY: a zeroed sigaction with a valid handler; no `SA_RESTART`, so a
    // blocked call returns and the interrupt is noticed.
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = handler;
        libc::sigemptyset(&mut sa.sa_mask);
        libc::sigaction(sig, &sa, std::ptr::null_mut());
    }
}

/// Record the calling thread as the one signals are delivered to.
pub fn set_main() {
    *MAIN.lock().unwrap() = Some(control());
}

/// Raise `exc` in the main thread.
pub fn raise_in_main(exc: &Value) {
    if let Some(main) = control_of(&crate::host::main_thread()) {
        main.post(Event::Raise(exc.clone()));
    }
}

/// A thread ended with an uncaught exception: report it, and end the program
/// when it is to abort.
pub fn report_failure(thread: &Value, exc: Option<&Value>, message: &str) {
    let flag = |name: &str| {
        thread_method(thread, name, &[])
            .and_then(Result::ok)
            .is_some_and(|v| with_host(|h| h.truthy(&v)))
    };
    if flag("report_on_exception") {
        let label = with_host(|h| h.inspect(thread));
        let text = match exc {
            Some(e) => {
                with_host(|h| h.set_pending_exc(e.clone()));
                crate::host::uncaught_report()
            }
            None => None,
        };
        crate::host::write_stderr(&format!(
            "{label} terminated with exception (report_on_exception is true):\n{}\n",
            text.as_deref().unwrap_or(message)
        ));
    }
    let global = thread_class_method("abort_on_exception", &[])
        .and_then(Result::ok)
        .is_some_and(|v| with_host(|h| h.truthy(&v)));
    if let (true, Some(e)) = (global || flag("abort_on_exception"), exc) {
        raise_in_main(e);
    }
}

/// Deliver a signal to the main thread as if the kernel had.
pub fn post_signal(sig: i32) {
    let main = MAIN.lock().unwrap().get_or_insert_with(control).clone();
    main.post(Event::Signal(sig));
}

fn ensure_service(state: &mut ServiceState) {
    if state.running {
        return;
    }
    let Ok((r, w)) = crate::io::sys_pipe() else {
        return;
    };
    // SAFETY: flag changes on descriptors just created.
    unsafe {
        libc::fcntl(r, libc::F_SETFL, libc::O_NONBLOCK);
        libc::fcntl(w, libc::F_SETFL, libc::O_NONBLOCK);
    }
    WAKE_FD.store(w, SeqCst);
    install_handler(KICK, on_kick as *const () as usize);
    state.running = std::thread::Builder::new()
        .name("ruby-service".into())
        .spawn(move || serve(r))
        .is_ok();
}

fn serve(wake: RawFd) {
    // SAFETY: this thread takes no signals, so they interrupt Ruby threads.
    unsafe {
        let mut all: libc::sigset_t = std::mem::zeroed();
        libc::sigfillset(&mut all);
        libc::pthread_sigmask(libc::SIG_BLOCK, &all, std::ptr::null_mut());
    }
    // A caught signal the main thread has not taken after this long is one a
    // loop without calls will never notice: it gets its default action.
    const GRACE: Duration = Duration::from_secs(2);
    let mut undelivered: Option<(Instant, i32)> = None;
    let mut slice_began = Instant::now();
    loop {
        let wait = {
            let st = service().state.lock().unwrap();
            let now = Instant::now();
            let mut wait = st
                .timers
                .iter()
                .map(|t| t.at.saturating_duration_since(now))
                .min()
                .unwrap_or(Duration::from_secs(3600));
            if !st.kicks.is_empty() || undelivered.is_some() {
                wait = wait.min(Duration::from_millis(5));
            }
            if st.slicing {
                wait = wait.min(Duration::from_millis(20));
            }
            wait
        };
        let mut p = libc::pollfd {
            fd: wake,
            events: libc::POLLIN,
            revents: 0,
        };
        let ms = wait.as_micros().div_ceil(1000).min(i32::MAX as u128) as i32;
        // SAFETY: one initialized pollfd; the read drains our own pipe.
        unsafe {
            if libc::poll(&mut p, 1, ms) > 0 {
                let mut sink = [0u8; 64];
                while libc::read(wake, sink.as_mut_ptr().cast(), 64) == 64 {}
            }
        }
        let caught = CAUGHT.swap(0, SeqCst);
        for sig in (1..64).filter(|s| caught & (1 << s) != 0) {
            let main = MAIN.lock().unwrap().clone();
            if let Some(main) = main {
                main.post_from_service(Event::Signal(sig));
                undelivered.get_or_insert((Instant::now(), sig));
            }
        }
        if let Some((since, sig)) = undelivered {
            if PENDING.load(SeqCst) == 0 {
                undelivered = None;
            } else if since.elapsed() > GRACE {
                install_handler(sig, libc::SIG_DFL);
                // SAFETY: signals this process.
                unsafe { libc::kill(libc::getpid(), sig) };
            }
        }
        let mut st = service().state.lock().unwrap();
        let now = Instant::now();
        let (due, later): (Vec<Timer>, Vec<Timer>) = std::mem::take(&mut st.timers)
            .into_iter()
            .partition(|t| t.at <= now);
        st.timers = later;
        for t in due {
            t.target.post_from_service(Event::Expired(t.token));
            st.kicks.push(t.target);
        }
        if let Some(main) = MAIN.lock().unwrap().clone() {
            st.kicks.push(main);
        }
        st.kicks.retain(|c| !c.events.lock().unwrap().is_empty());
        for c in &st.kicks {
            if c.in_syscall.load(SeqCst) {
                // SAFETY: a target with events pending has not exited; its
                // handler for KICK is installed.
                unsafe { libc::pthread_kill(c.pthread, KICK) };
            }
        }
        if st.slicing && GVL_WAITERS.load(SeqCst) > 0 {
            if slice_began.elapsed() >= TIME_SLICE {
                slice_began = Instant::now();
                SLICE_OVER.store(true, SeqCst);
                INTERRUPT.store(true, SeqCst);
            }
        } else {
            slice_began = Instant::now();
        }
    }
}

impl Control {
    fn post_from_service(self: &Arc<Self>, e: Event) {
        self.events.lock().unwrap().push_back(e);
        PENDING.fetch_add(1, SeqCst);
        INTERRUPT.store(true, SeqCst);
        wake_parked();
    }
}

fn kick(target: Arc<Control>) {
    let mut st = service().state.lock().unwrap();
    ensure_service(&mut st);
    st.kicks.push(target);
    drop(st);
    wake_service();
}

/// Run `fork(2)` with the service thread's state unlocked and consistent in
/// both processes. The child has no service thread; it starts its own.
pub fn fork_process() -> libc::pid_t {
    let mut st = service().state.lock().unwrap();
    let changes = CHANGES.lock().unwrap();
    let main = MAIN.lock().unwrap();
    // SAFETY: the child continues on this thread alone; the locks other
    // threads could hold and it needs are held here.
    let pid = unsafe { libc::fork() };
    drop(main);
    drop(changes);
    if pid == 0 {
        let had_service = st.running;
        *st = ServiceState::default();
        WAKE_FD.store(-1, SeqCst);
        CAUGHT.store(0, SeqCst);
        GVL_WAITERS.store(0, SeqCst);
        if had_service {
            ensure_service(&mut st);
        }
        drop(st);
        *MAIN.lock().unwrap() = Some(control());
    }
    pid
}

// ---- Timeout ------------------------------------------------------------------

/// `Timeout.timeout(sec, klass = nil, message = nil) { |sec| … }`.
pub fn timeout(args: &[Value], block: Option<Value>) -> Result<Value, String> {
    let limit = args.first().cloned().unwrap_or(Value::Undef);
    let Some(block) = block else {
        return Ok(Value::Undef);
    };
    let off = matches!(limit, Value::Undef) || with_host(|h| h.eq_values(&limit, &Value::Int(0)));
    if off {
        return call_proc(&block, &[limit]);
    }
    let negative = match &limit {
        Value::Int(n) => *n < 0,
        Value::Float(f) => *f < 0.0,
        _ => false,
    };
    if negative {
        return Err(raise_exc(
            "ArgumentError",
            "Timeout sec must be a non-negative number",
        ));
    }
    let at = Instant::now() + duration_arg(&limit)?;
    let message = args.get(2).filter(|v| !matches!(v, Value::Undef)).cloned();
    let message =
        message.unwrap_or_else(|| with_host(|h| h.new_string("execution expired".to_string())));
    let exc = match args.get(1) {
        Some(cls) if !matches!(cls, Value::Undef) => {
            dispatch(cls, "exception", std::slice::from_ref(&message), None)?
        }
        _ => Value::Undef,
    };
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let token = NEXT.fetch_add(1, SeqCst);
    TIMEOUTS.with(|t| t.borrow_mut().push((token, exc)));
    {
        let mut st = service().state.lock().unwrap();
        ensure_service(&mut st);
        st.timers.push(Timer {
            at,
            token,
            target: control(),
        });
    }
    wake_service();
    let r = call_proc(&block, &[limit]);
    TIMEOUTS.with(|t| t.borrow_mut().retain(|(k, _)| *k != token));
    service()
        .state
        .lock()
        .unwrap()
        .timers
        .retain(|t| t.token != token);
    if crate::host::take_timeout_signal(token) {
        let message = with_host(|h| h.to_s(&message));
        return Err(raise_exc("Timeout::Error", &message));
    }
    r
}

// ---- Thread -------------------------------------------------------------------

/// A Ruby thread was started: time slices begin.
pub fn thread_started() {
    let mut st = service().state.lock().unwrap();
    ensure_service(&mut st);
    st.slicing = true;
    drop(st);
    wake_service();
}

fn control_of(thread: &Value) -> Option<Arc<Control>> {
    crate::host::thread_control(thread)
}

/// `Thread#join(limit = nil)`: false when the limit passed first.
pub fn join(thread: &Value, limit: Option<Duration>) -> Result<bool, String> {
    if crate::host::is_current_thread(thread) {
        return Err(raise_exc(
            "ThreadError",
            "Target thread must not be current thread",
        ));
    }
    let deadline = limit.map(|l| Instant::now() + l);
    let done = park_until(deadline, true, || {
        (!crate::host::thread_alive(thread)).then_some(())
    })?;
    Ok(done.is_some())
}

/// The `Thread` class methods this module owns.
pub fn thread_class_method(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    Some(match name {
        "pass" => {
            yield_gvl();
            Ok(Value::Undef)
        }
        "stop" => stop(),
        "exit" | "kill" => {
            let target = args.first().cloned();
            kill(&target.unwrap_or_else(crate::host::current_thread))
        }
        "list" => Ok(crate::host::live_thread_list()),
        "report_on_exception" | "abort_on_exception" => Ok(with_host(|h| {
            match h.get_global(&format!("__thread_{name}")) {
                Value::Undef => Value::Bool(name.starts_with("report")),
                v => v,
            }
        })),
        "report_on_exception=" | "abort_on_exception=" => {
            let v = args.first().cloned().unwrap_or(Value::Undef);
            let on = Value::Bool(with_host(|h| h.truthy(&v)));
            let key = format!("__thread_{}", name.trim_end_matches('='));
            with_host(|h| h.set_global(&key, on));
            Ok(v)
        }
        _ => return None,
    })
}

fn kill(thread: &Value) -> Result<Value, String> {
    if crate::host::is_current_thread(thread) {
        let me = control();
        me.killed.store(true, SeqCst);
        if is_main() {
            // Killing the main thread ends the program.
            return Err(raise_exc_with(
                "SystemExit",
                "exit",
                &[("status", Value::Int(0))],
            ));
        }
        crate::host::raise_kill_signal();
        return Ok(Value::Undef);
    }
    if crate::host::thread_alive(thread) {
        if let Some(c) = control_of(thread) {
            c.post(Event::Kill);
        }
    }
    Ok(thread.clone())
}

/// The `Thread` instance methods this module owns.
pub fn thread_method(recv: &Value, name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let alive = || crate::host::thread_alive(recv);
    let dead = || raise_exc("ThreadError", "killed thread");
    let ivar = |n: &str| with_host(|h| h.ivar_of(recv, n));
    let set = |n: &str, v: &Value| with_host(|h| h.set_ivar_of(recv, n, v.clone()));
    let truthy = |v: &Value| with_host(|h| h.truthy(v));
    Some(match name {
        "join" | "value" => (|| {
            let limit = match args.first() {
                None | Some(Value::Undef) => None,
                Some(t) => Some(duration_arg(t)?),
            };
            if !join(recv, limit)? {
                return Ok(Value::Undef);
            }
            let v = crate::host::thread_outcome(recv)?;
            Ok(if name == "join" { recv.clone() } else { v })
        })(),
        "kill" | "terminate" | "exit" => kill(recv),
        "raise" => (|| {
            let exc = crate::builtins::make_exception(args)?;
            if crate::host::is_current_thread(recv) {
                return Err(crate::builtins::raise_object(&exc));
            }
            if alive() {
                if let Some(c) = control_of(recv) {
                    c.post(Event::Raise(exc));
                }
            }
            Ok(Value::Undef)
        })(),
        "wakeup" | "run" => {
            if !alive() {
                return Some(Err(dead()));
            }
            if let Some(c) = control_of(recv) {
                c.woken.store(true, SeqCst);
            }
            wake_parked();
            if name == "run" {
                yield_gvl();
            }
            Ok(recv.clone())
        }
        "alive?" => Ok(Value::Bool(alive())),
        "stop?" => Ok(Value::Bool(
            !alive() || control_of(recv).is_some_and(|c| c.is_sleeping()),
        )),
        "status" => {
            if !alive() {
                return Some(Ok(if crate::host::thread_failed(recv) {
                    Value::Undef
                } else {
                    Value::Bool(false)
                }));
            }
            let s = match control_of(recv) {
                Some(c) if c.killed.load(SeqCst) => "aborting",
                Some(c) if c.is_sleeping() => "sleep",
                _ => "run",
            };
            Ok(with_host(|h| h.new_string(s.to_string())))
        }
        "name" => Ok(ivar("__name")),
        "name=" => {
            set("__name", &args[0]);
            Ok(args[0].clone())
        }
        "priority" => Ok(match ivar("__priority") {
            Value::Undef => Value::Int(0),
            v => v,
        }),
        "priority=" => {
            set("__priority", &args[0]);
            Ok(args[0].clone())
        }
        "report_on_exception" | "abort_on_exception" => Ok(match ivar(&format!("__{name}")) {
            Value::Undef if name.starts_with("abort") => Value::Bool(false),
            Value::Undef => {
                let cls = with_host(|h| h.get_global("__thread_report_on_exception"));
                Value::Bool(!matches!(cls, Value::Bool(false)))
            }
            v => v,
        }),
        "report_on_exception=" | "abort_on_exception=" => {
            let on = Value::Bool(truthy(&args[0]));
            set(&format!("__{}", name.trim_end_matches('=')), &on);
            Ok(args[0].clone())
        }
        "thread_variable_get" | "thread_variable_set" | "thread_variable?" | "thread_variables" => {
            let store = match ivar("__variables") {
                Value::Undef => {
                    let v = with_host(|h| h.new_hash(indexmap::IndexMap::new()));
                    set("__variables", &v);
                    v
                }
                v => v,
            };
            let key = args
                .first()
                .map(|a| with_host(|h| h.to_s(a)))
                .map(|s| with_host(|h| h.new_symbol(&s)));
            match (name, key) {
                ("thread_variables", _) => dispatch(&store, "keys", &[], None),
                ("thread_variable_set", Some(k)) => {
                    dispatch(&store, "[]=", &[k, args[1].clone()], None)
                }
                ("thread_variable?", Some(k)) => dispatch(&store, "key?", &[k], None),
                (_, Some(k)) => dispatch(&store, "[]", &[k], None),
                _ => return None,
            }
        }
        "pending_interrupt?" => Ok(Value::Bool(
            control_of(recv).is_some_and(|c| !c.events.lock().unwrap().is_empty()),
        )),
        "native_thread_id" => {
            Ok(control_of(recv).map_or(Value::Undef, |c| Value::Int(c.id as i64)))
        }
        "backtrace" => Ok(if alive() {
            with_host(|h| h.new_array(Vec::new()))
        } else {
            Value::Undef
        }),
        "group" => Ok(Value::Undef),
        _ => return None,
    })
}

// ---- Mutex and Monitor ----------------------------------------------------------

fn owner(h: &RubyHost, m: &Value) -> u64 {
    match h.ivar_of(m, "__owner") {
        Value::Int(n) => n as u64,
        _ => 0,
    }
}

fn depth(h: &RubyHost, m: &Value) -> i64 {
    match h.ivar_of(m, "__count") {
        Value::Int(n) => n,
        _ => 0,
    }
}

/// Take the lock if it is free (or, for a Monitor, already this thread's).
fn try_lock(m: &Value, reentrant: bool) -> bool {
    let me = control().id;
    with_host(|h| {
        let o = owner(h, m);
        if o != 0 && !(reentrant && o == me) {
            return false;
        }
        let n = depth(h, m);
        h.set_ivar_of(m, "__owner", Value::Int(me as i64));
        h.set_ivar_of(m, "__count", Value::Int(n + 1));
        true
    })
}

fn lock(m: &Value, reentrant: bool) -> Result<bool, String> {
    if try_lock(m, reentrant) {
        return Ok(true);
    }
    if with_host(|h| owner(h, m)) == control().id {
        return Err(raise_exc("ThreadError", "deadlock; recursive locking"));
    }
    Ok(park_until(None, true, || try_lock(m, reentrant).then_some(()))?.is_some())
}

fn unlock(m: &Value, monitor: bool) -> Result<(), String> {
    let me = control().id;
    let o = with_host(|h| owner(h, m));
    if o != me {
        return Err(raise_exc(
            "ThreadError",
            match (monitor, o) {
                (true, _) => "current thread not owner",
                (_, 0) => "Attempt to unlock a mutex which is not locked",
                _ => "Attempt to unlock a mutex which is locked by another thread/fiber",
            },
        ));
    }
    with_host(|h| {
        let n = depth(h, m) - 1;
        h.set_ivar_of(m, "__count", Value::Int(n));
        if n == 0 {
            h.set_ivar_of(m, "__owner", Value::Int(0));
        }
    });
    wake_parked();
    Ok(())
}

/// Release a lock completely and answer how deep it was held.
fn release(m: &Value) -> i64 {
    let n = with_host(|h| {
        let n = depth(h, m);
        h.set_ivar_of(m, "__count", Value::Int(0));
        h.set_ivar_of(m, "__owner", Value::Int(0));
        n
    });
    wake_parked();
    n
}

/// Take back a lock given up by [`release`]. Interrupts wait until it is held:
/// the code unwinding past it expects to own it.
fn reacquire(m: &Value, count: i64) {
    let me = control().id;
    while with_host(|h| owner(h, m)) != 0 {
        yield_or_nap();
    }
    with_host(|h| {
        h.set_ivar_of(m, "__owner", Value::Int(me as i64));
        h.set_ivar_of(m, "__count", Value::Int(count.max(1)));
    });
}

fn yield_or_nap() {
    let seen = *CHANGES.lock().unwrap();
    gvl_blocking(|| {
        let now = CHANGES.lock().unwrap();
        if *now == seen {
            drop(CHANGED.wait_timeout(now, Duration::from_millis(10)));
        }
    });
}

/// Hold the lock for `body`.
fn synchronize(m: &Value, monitor: bool, block: &Value) -> Result<Value, String> {
    if !lock(m, monitor)? {
        return Ok(Value::Undef);
    }
    let r = call_proc(block, &[]);
    if with_host(|h| owner(h, m)) == control().id {
        unlock(m, monitor)?;
    }
    r
}

/// `Mutex` and `Monitor` instance methods.
pub fn mutex_method(
    recv: &Value,
    cls: &str,
    name: &str,
    args: &[Value],
    block: Option<Value>,
) -> Result<Option<Value>, String> {
    let monitor = cls == "Monitor";
    let locked = || with_host(|h| owner(h, recv)) != 0;
    let owned = || with_host(|h| owner(h, recv)) == control().id;
    let name = if monitor {
        match name.strip_prefix("mon_").unwrap_or(name) {
            "enter" => "lock",
            "exit" => "unlock",
            "try_enter" | "try_mon_enter" => "try_lock",
            n => n,
        }
    } else {
        name
    };
    Ok(Some(match name {
        "lock" => {
            lock(recv, monitor)?;
            if monitor {
                Value::Undef
            } else {
                recv.clone()
            }
        }
        "unlock" => {
            unlock(recv, monitor)?;
            if monitor {
                Value::Undef
            } else {
                recv.clone()
            }
        }
        "try_lock" => Value::Bool(try_lock(recv, monitor)),
        "locked?" => Value::Bool(locked()),
        "owned?" => Value::Bool(owned()),
        "synchronize" => match block {
            Some(b) => synchronize(recv, monitor, &b)?,
            None => {
                return Err(raise_exc("ThreadError", "must be called with a block"));
            }
        },
        // `Mutex#sleep(limit)`: unlocked while asleep.
        "sleep" => {
            if !owned() {
                unlock(recv, monitor)?;
            }
            let limit = match args.first() {
                None | Some(Value::Undef) => None,
                Some(t) => Some(duration_arg(t)?),
            };
            let n = release(recv);
            let r = sleep(limit);
            reacquire(recv, n);
            r?
        }
        "new_cond" => with_host(|h| {
            let c = h.new_object("MonitorMixin::ConditionVariable");
            h.set_ivar_of(&c, "__mutex", recv.clone());
            c
        }),
        _ => return Ok(None),
    }))
}

// ---- ConditionVariable -------------------------------------------------------------

/// `ConditionVariable` instance methods, and those of the condition a Monitor
/// makes (which knows its lock). `__waiting` is the queue of tickets not yet
/// signalled.
pub fn condvar_method(
    recv: &Value,
    name: &str,
    args: &[Value],
    block: Option<Value>,
) -> Result<Option<Value>, String> {
    let bound = with_host(|h| h.ivar_of(recv, "__mutex"));
    let of_monitor = !matches!(bound, Value::Undef);
    let waiting = |h: &RubyHost| {
        h.as_array(&h.ivar_of(recv, "__waiting"))
            .unwrap_or_default()
    };
    Ok(Some(match name {
        "wait" => {
            let (mutex, limit) = if of_monitor {
                (bound, args.first())
            } else {
                (args.first().cloned().unwrap_or(Value::Undef), args.get(1))
            };
            let limit = match limit {
                None | Some(Value::Undef) => None,
                Some(t) => Some(duration_arg(t)?),
            };
            static NEXT: AtomicU64 = AtomicU64::new(1);
            let ticket = Value::Int(NEXT.fetch_add(1, SeqCst) as i64);
            with_host(|h| {
                let mut w = waiting(h);
                w.push(ticket.clone());
                let w = h.new_array(w);
                h.set_ivar_of(recv, "__waiting", w);
            });
            let n = release(&mutex);
            let still = |h: &RubyHost| {
                waiting(h)
                    .iter()
                    .any(|t| matches!((t, &ticket), (Value::Int(a), Value::Int(b)) if a == b))
            };
            let r = park_until(limit.map(|l| Instant::now() + l), true, || {
                (!with_host(|h| still(h))).then_some(())
            });
            reacquire(&mutex, n);
            // Given up on: a later signal belongs to someone else.
            with_host(|h| {
                let w: Vec<Value> = waiting(h)
                    .into_iter()
                    .filter(|t| !matches!((t, &ticket), (Value::Int(a), Value::Int(b)) if a == b))
                    .collect();
                let w = h.new_array(w);
                h.set_ivar_of(recv, "__waiting", w);
            });
            let signalled = r?.is_some();
            if of_monitor || !signalled {
                Value::Bool(signalled)
            } else {
                recv.clone()
            }
        }
        "wait_while" | "wait_until" => {
            let Some(b) = block else { return Ok(None) };
            loop {
                let v = call_proc(&b, &[])?;
                if has_pending_signal() || with_host(|h| h.truthy(&v)) != (name == "wait_while") {
                    break Value::Undef;
                }
                condvar_method(recv, "wait", &[], None)?;
                if has_pending_signal() {
                    break Value::Undef;
                }
            }
        }
        "signal" | "broadcast" => {
            with_host(|h| {
                let mut w = waiting(h);
                if name == "signal" {
                    if !w.is_empty() {
                        w.remove(0);
                    }
                } else {
                    w.clear();
                }
                let w = h.new_array(w);
                h.set_ivar_of(recv, "__waiting", w);
            });
            wake_parked();
            recv.clone()
        }
        _ => return Ok(None),
    }))
}

// ---- Queue --------------------------------------------------------------------------

/// The items and state of a `Queue` or `SizedQueue`, in the host's `queues`.
#[derive(Default)]
pub struct QueueData {
    items: VecDeque<Value>,
    closed: bool,
    /// The capacity of a `SizedQueue`.
    cap: Option<usize>,
    waiting: usize,
}

/// `Queue.new(items = [])` / `SizedQueue.new(max)`.
pub fn new_queue(sized: bool, args: &[Value]) -> Result<QueueData, String> {
    let mut q = QueueData::default();
    if sized {
        let max = crate::builtins::to_int(args.first().unwrap_or(&Value::Undef))?;
        if max <= 0 {
            return Err(raise_exc("ArgumentError", "queue size must be positive"));
        }
        q.cap = Some(max as usize);
    } else if let Some(items) = args.first() {
        let list = dispatch(items, "to_a", &[], None)?;
        q.items = with_host(|h| h.as_array(&list)).unwrap_or_default().into();
    }
    Ok(q)
}

/// `Queue` and `SizedQueue` instance methods.
pub fn queue_method(recv: &Value, name: &str, args: &[Value]) -> Result<Option<Value>, String> {
    let id = match with_host(|h| h.ivar_of(recv, "__qid")) {
        Value::Int(n) => n as usize,
        _ => return Ok(None),
    };
    let queue = |f: &mut dyn FnMut(&mut QueueData)| with_host(|h| f(&mut h.queues[id]));
    let (positional, opts) = crate::io::split_opts(args);
    let limit = match opts.and_then(|o| crate::builtins::sym_opt(&o, "timeout")) {
        None | Some(Value::Undef) => None,
        Some(t) => Some(duration_arg(&t)?),
    };
    let nonblock = |i: usize| {
        positional
            .get(i)
            .is_some_and(|v| with_host(|h| h.truthy(v)))
    };
    // Wait for `ready`, counted in `num_waiting`.
    let wait = |ready: &mut dyn FnMut(&mut QueueData) -> Option<Option<Value>>| {
        let mut first = None;
        queue(&mut |q| first = ready(q));
        if first.is_some() {
            return Ok(first);
        }
        queue(&mut |q| q.waiting += 1);
        let r = park_until(limit.map(|l| Instant::now() + l), true, || {
            let mut got = None;
            queue(&mut |q| got = ready(q));
            got
        });
        queue(&mut |q| q.waiting -= 1);
        r
    };
    Ok(Some(match name {
        "push" | "<<" | "enq" => {
            let v = positional.first().cloned().unwrap_or(Value::Undef);
            let closed = || raise_exc("ClosedQueueError", "queue closed");
            let mut state = (false, false);
            queue(&mut |q| state = (q.closed, q.cap.is_some_and(|c| q.items.len() >= c)));
            if state.0 {
                return Err(closed());
            }
            if state.1 && nonblock(1) {
                return Err(raise_exc("ThreadError", "queue full"));
            }
            let pushed = wait(&mut |q| {
                if q.closed {
                    return Some(None);
                }
                if q.cap.is_some_and(|c| q.items.len() >= c) {
                    return None;
                }
                q.items.push_back(v.clone());
                Some(Some(Value::Undef))
            })?;
            match pushed {
                Some(Some(_)) => {
                    wake_parked();
                    recv.clone()
                }
                Some(None) => return Err(closed()),
                None => Value::Undef,
            }
        }
        "pop" | "shift" | "deq" => {
            let mut empty = false;
            queue(&mut |q| empty = q.items.is_empty());
            if empty && nonblock(0) {
                return Err(raise_exc("ThreadError", "queue empty"));
            }
            let got = wait(&mut |q| match q.items.pop_front() {
                Some(v) => Some(Some(v)),
                None if q.closed => Some(None),
                None => None,
            })?;
            wake_parked();
            got.flatten().unwrap_or(Value::Undef)
        }
        "size" | "length" => {
            let mut n = 0;
            queue(&mut |q| n = q.items.len());
            Value::Int(n as i64)
        }
        "empty?" => {
            let mut e = false;
            queue(&mut |q| e = q.items.is_empty());
            Value::Bool(e)
        }
        "num_waiting" => {
            let mut n = 0;
            queue(&mut |q| n = q.waiting);
            Value::Int(n as i64)
        }
        "max" => {
            let mut c = None;
            queue(&mut |q| c = q.cap);
            c.map_or(Value::Undef, |c| Value::Int(c as i64))
        }
        "clear" | "close" => {
            queue(&mut |q| {
                if name == "close" {
                    q.closed = true;
                } else {
                    q.items.clear();
                }
            });
            wake_parked();
            recv.clone()
        }
        "closed?" => {
            let mut c = false;
            queue(&mut |q| c = q.closed);
            Value::Bool(c)
        }
        _ => return Ok(None),
    }))
}
