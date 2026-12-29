#![allow(dead_code)]
//! Shared integration-test helpers: bounded process execution with process-group cleanup.

use std::io::{Read, Write as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Output from a bounded command run.
pub struct BoundedOutput {
    /// Exit status when the command completed before the deadline.
    pub status: Option<ExitStatus>,
    /// Captured stdout bytes.
    pub stdout: Vec<u8>,
    /// Captured stderr bytes.
    pub stderr: Vec<u8>,
    /// Whether the deadline expired and the process group was killed.
    pub timed_out: bool,
}

impl BoundedOutput {
    /// Exit code, or `-1` if the process was killed or signaled without a code.
    pub fn code(&self) -> i32 {
        self.status.and_then(|status| status.code()).unwrap_or(-1)
    }
}

fn kill_process_group(pid: u32) {
    if let Ok(pid) = i32::try_from(pid)
        && pid > 0
    {
        // SAFETY: Negative pid targets the child's own process group; the group id
        // comes from the child spawned with `process_group(0)`.
        unsafe {
            libc::kill(-pid, libc::SIGKILL);
        }
    }
}

fn spawn_reader(mut pipe: impl Read + Send + 'static) -> JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut data = Vec::new();
        let _ = pipe.read_to_end(&mut data);
        data
    })
}

/// Run a command with the listed fds closed in the child before exec.
pub fn run_bounded_closing_fds(
    command: &mut Command,
    timeout: Duration,
    close_fds: &[i32],
) -> BoundedOutput {
    let mut packed = [-1_i32; 3];
    for (slot, fd) in close_fds.iter().take(packed.len()).enumerate() {
        packed[slot] = *fd;
    }
    // SAFETY: `pre_exec` runs in the forked child before exec and only calls the
    // async-signal-safe `close(2)` on descriptor numbers copied into a stack array.
    unsafe {
        command.pre_exec(move || {
            for fd in packed {
                if fd >= 0 {
                    let _ = libc::close(fd);
                }
            }
            Ok(())
        });
    }
    run_bounded(command, timeout)
}

/// Run a command with piped stdout/stderr and kill its process group on timeout.
pub fn run_bounded(command: &mut Command, timeout: Duration) -> BoundedOutput {
    command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    let mut child = command.spawn().expect("spawn bounded command");
    let stdout_pipe = child.stdout.take().expect("stdout pipe");
    let stderr_pipe = child.stderr.take().expect("stderr pipe");
    let stdout_reader = spawn_reader(stdout_pipe);
    let stderr_reader = spawn_reader(stderr_pipe);
    let deadline = Instant::now() + timeout;
    let mut timed_out = false;
    let status = loop {
        if let Some(status) = child.try_wait().expect("try_wait") {
            break Some(status);
        }
        if Instant::now() >= deadline {
            timed_out = true;
            kill_process_group(child.id());
            break child.wait().ok();
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let stdout = stdout_reader.join().expect("stdout reader");
    let stderr = stderr_reader.join().expect("stderr reader");
    BoundedOutput {
        status,
        stdout,
        stderr,
        timed_out,
    }
}

/// Spawn a background one-shot FIFO writer that retries until a reader opens the FIFO.
pub fn spawn_fifo_writer(path: &Path, data: &'static [u8]) -> JoinHandle<()> {
    let path = path.to_path_buf();
    std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let opened = std::fs::OpenOptions::new()
                .write(true)
                .custom_flags(libc::O_NONBLOCK)
                .open(&path);
            match opened {
                Ok(mut file) => {
                    file.write_all(data).expect("write fifo data");
                    return;
                }
                Err(error) if error.raw_os_error() == Some(libc::ENXIO) => {
                    assert!(Instant::now() < deadline, "fifo writer timed out");
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(error) => panic!("open fifo for write: {error}"),
            }
        }
    })
}
