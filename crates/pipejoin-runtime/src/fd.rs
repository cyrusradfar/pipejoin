//! Process standard-descriptor detection and `O_CLOEXEC` `/dev/null` sentinels.

use std::fs::File;
use std::os::fd::{FromRawFd as _, RawFd};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

const CLOSED_STDIN: u8 = 1 << 0;
const CLOSED_STDOUT: u8 = 1 << 1;
const CLOSED_STDERR: u8 = 1 << 2;
const UNRECORDED: u8 = u8::MAX;

/// Which standard descriptors were closed when the process started.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StdioState {
    closed: u8,
}

impl StdioState {
    /// Whether fd 0 was originally closed.
    #[must_use]
    pub const fn stdin_closed(self) -> bool {
        self.closed & CLOSED_STDIN != 0
    }

    /// Whether fd 1 was originally closed.
    #[must_use]
    pub const fn stdout_closed(self) -> bool {
        self.closed & CLOSED_STDOUT != 0
    }

    /// Whether fd 2 was originally closed.
    #[must_use]
    pub const fn stderr_closed(self) -> bool {
        self.closed & CLOSED_STDERR != 0
    }
}

static STATE: OnceLock<StdioState> = OnceLock::new();
static SENTINELS: OnceLock<Vec<File>> = OnceLock::new();
static STARTUP_MASK: AtomicU8 = AtomicU8::new(UNRECORDED);

fn fd_is_closed(fd: RawFd) -> bool {
    // SAFETY: `fcntl(F_GETFD)` only queries descriptor flags and does not access memory.
    unsafe { libc::fcntl(fd, libc::F_GETFD) == -1 }
}

fn detect_closed_mask() -> u8 {
    let mut closed = 0_u8;
    if fd_is_closed(0) {
        closed |= CLOSED_STDIN;
    }
    if fd_is_closed(1) {
        closed |= CLOSED_STDOUT;
    }
    if fd_is_closed(2) {
        closed |= CLOSED_STDERR;
    }
    closed
}

// Rust std sanitizes closed stdio descriptors to `/dev/null` before `main`.
// The init-array hook runs before that startup code so the original closed-fd
// state is recorded, then `prepare_standard_fds` replaces the sanitized
// descriptors with our `O_CLOEXEC` sentinels.
extern "C" fn record_startup_fd_state() {
    STARTUP_MASK.store(detect_closed_mask(), Ordering::Relaxed);
}

#[cfg(target_os = "linux")]
#[used]
#[unsafe(link_section = ".init_array")]
static STDIO_INIT: extern "C" fn() = record_startup_fd_state;

#[cfg(target_os = "macos")]
#[used]
#[unsafe(link_section = "__DATA,__mod_init_func")]
static STDIO_INIT: extern "C" fn() = record_startup_fd_state;

fn open_sentinel(target: RawFd) -> Option<File> {
    const DEV_NULL: &[u8] = b"/dev/null\0";
    // SAFETY: `DEV_NULL` is a static NUL-terminated path; `open` reads only this string.
    let fd = unsafe { libc::open(DEV_NULL.as_ptr().cast(), libc::O_WRONLY | libc::O_CLOEXEC) };
    if fd < 0 {
        return None;
    }
    if fd == target {
        // SAFETY: `fd` is a freshly opened descriptor and ownership transfers to `File`.
        return Some(unsafe { File::from_raw_fd(fd) });
    }
    // SAFETY: `target` was detected closed; `dup2` places the `/dev/null` descriptor
    // onto the intended standard descriptor number.
    let placed = unsafe { libc::dup2(fd, target) };
    // SAFETY: `fd` is still owned by this function and is closed exactly once.
    unsafe {
        libc::close(fd);
    }
    if placed < 0 {
        return None;
    }
    // SAFETY: `target` is now a valid open descriptor; `F_SETFD` only sets its flags.
    let _ = unsafe { libc::fcntl(target, libc::F_SETFD, libc::FD_CLOEXEC) };
    // SAFETY: `target` now owns the duplicated `/dev/null` descriptor.
    Some(unsafe { File::from_raw_fd(target) })
}

fn closed_flag(state: StdioState, fd: RawFd) -> bool {
    match fd {
        0 => state.stdin_closed(),
        1 => state.stdout_closed(),
        2 => state.stderr_closed(),
        _ => false,
    }
}

fn reserve_sentinels(state: StdioState) -> Vec<File> {
    let mut held = Vec::new();
    for fd in 0..=2 {
        if closed_flag(state, fd)
            && let Some(file) = open_sentinel(fd)
        {
            held.push(file);
        }
    }
    held
}

/// Classify fds 0-2 once and reserve originally closed ones with `O_CLOEXEC` sentinels.
///
/// Sentinels stay open for the full process lifetime and close on `exec`, so
/// children see host-style closed descriptors while pj keeps descriptor numbers
/// stable for its own opens.
#[must_use]
pub fn prepare_standard_fds() -> StdioState {
    *STATE.get_or_init(|| {
        let recorded = STARTUP_MASK.load(Ordering::Relaxed);
        let closed = if recorded == UNRECORDED {
            detect_closed_mask()
        } else {
            recorded
        };
        let state = StdioState { closed };
        let _ = SENTINELS.set(reserve_sentinels(state));
        state
    })
}

/// Recorded start-of-process standard-descriptor state (all open if never prepared).
#[must_use]
pub fn standard_stdio_state() -> StdioState {
    STATE.get().copied().unwrap_or_default()
}
