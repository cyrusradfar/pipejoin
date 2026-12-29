//! Integration tests for stdout EPIPE status, hybrid internal EPIPE, and fused early stop.

mod support;

use std::io::Write as _;
use std::os::fd::FromRawFd as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use support::{BoundedOutput, run_bounded};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

const LOCALE_KEYS: [&str; 5] = ["LC_ALL", "LC_CTYPE", "LC_COLLATE", "LC_NUMERIC", "LANG"];
const FIRST_UPPER: &[u8] = b"ALPHA BETA GAMMA\n";

fn temp_dir(tag: &str) -> PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("pj-pipe-{tag}-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mk dir");
    dir
}

fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
}

fn write_large(dir: &Path, min_bytes: usize) -> PathBuf {
    let path = dir.join("large.txt");
    let mut file = std::io::BufWriter::new(std::fs::File::create(&path).expect("create"));
    let line = b"alpha beta gamma\n";
    let mut written = 0_usize;
    while written < min_bytes {
        file.write_all(line).expect("write line");
        written += line.len();
    }
    file.flush().expect("flush");
    path
}

fn apply_env(command: &mut Command, cache: &Path) {
    for key in LOCALE_KEYS {
        command.env_remove(key);
    }
    command.env("LC_ALL", "C");
    command.env("PIPEJOIN_CACHE_DIR", cache);
    command.stdin(Stdio::null());
}

fn pj_command(pipeline: &str, cache: &Path, extra: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pj"));
    apply_env(&mut command, cache);
    command.args(extra);
    command.arg("--").arg(pipeline);
    command
}

fn run_bounded_command(mut command: Command) -> BoundedOutput {
    run_bounded(&mut command, Duration::from_secs(10))
}

fn pipefail_to_head(file: &Path, cache: &Path, pj_args: &str) -> BoundedOutput {
    let pipeline = format!("cat {} | tr a-z A-Z", shell_quote(file));
    let pj = env!("CARGO_BIN_EXE_pj");
    let script = format!("\"$0\" {pj_args} -- \"$1\" | head -n 1");
    let mut command = Command::new("/bin/bash");
    apply_env(&mut command, cache);
    command
        .args(["-o", "pipefail", "-c", &script, pj])
        .arg(pipeline);
    run_bounded_command(command)
}

fn run_with_closed_stdout_pipe(args: &[&str]) -> std::process::Output {
    let mut fds = [0_i32; 2];
    // SAFETY: `fds` has room for two descriptors; `pipe` initializes both on success.
    assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
    // SAFETY: the read end is open and is not used after closing it.
    unsafe {
        libc::close(fds[0]);
    }
    // SAFETY: the write end was returned by `pipe`; ownership transfers to `File`.
    let write_end = unsafe { std::fs::File::from_raw_fd(fds[1]) };
    let mut command = Command::new(env!("CARGO_BIN_EXE_pj"));
    command
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::from(write_end))
        .stderr(Stdio::piped());
    command.output().expect("run pj with closed stdout pipe")
}

#[test]
fn cli_stdout_epipe_reports_141_without_stderr() {
    let cases: &[&[&str]] = &[
        &["--help"],
        &["--version"],
        &["init", "bash"],
        &["shell-eligible", "--", "cat a | wc -l"],
        &["--explain", "--", "cat a | wc -l"],
        &["--explain", "--", ""],
    ];
    for args in cases {
        let output = run_with_closed_stdout_pipe(args);
        assert_eq!(output.status.code(), Some(141), "args {args:?}");
        assert!(
            output.stderr.is_empty(),
            "args {args:?} must not print stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn broken_stdout_pipe_reports_141_without_stderr() {
    let dir = temp_dir("serial");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let large = write_large(&dir, 1024 * 1024);
    for args in ["", "--jobs 1"] {
        let result = pipefail_to_head(&large, &cache, args);
        assert!(!result.timed_out);
        assert_eq!(result.code(), 141, "args {args:?}");
        assert_eq!(result.stdout, FIRST_UPPER);
        assert!(
            result.stderr.is_empty(),
            "EPIPE must not print stderr: {}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn broken_stdout_pipe_reports_141_on_parallel_prefix_path() {
    let dir = temp_dir("parallel");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let large = write_large(&dir, 9 * 1024 * 1024);
    let result = pipefail_to_head(&large, &cache, "--jobs 4");
    assert!(!result.timed_out);
    assert_eq!(result.code(), 141);
    assert_eq!(result.stdout, FIRST_UPPER);
    assert!(
        result.stderr.is_empty(),
        "EPIPE must not print stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn internal_child_pipe_epipe_keeps_host_last_stage_status() {
    let dir = temp_dir("hybrid");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let large = write_large(&dir, 2 * 1024 * 1024);
    let pipeline = format!(
        "cat {} | tr a-z A-Z | awk 'NR==1{{print; exit}}'",
        shell_quote(&large)
    );
    let pj = run_bounded_command(pj_command(&pipeline, &cache, &[]));
    let mut host_command = Command::new("/bin/sh");
    host_command
        .args(["-c", &pipeline])
        .env("LC_ALL", "C")
        .stdin(Stdio::null());
    let host = run_bounded_command(host_command);
    assert!(!pj.timed_out);
    assert!(!host.timed_out);
    assert_eq!(pj.stdout, host.stdout);
    assert_eq!(pj.code(), host.code());
    assert_eq!(pj.code(), 0);
    assert_eq!(pj.stdout, FIRST_UPPER);
    assert!(pj.stderr.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fused_in_process_early_stop_keeps_success_status() {
    let dir = temp_dir("early");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let large = write_large(&dir, 1024 * 1024);
    let pipeline = format!("cat {} | tr a-z A-Z | head -n 1", shell_quote(&large));
    let pj = run_bounded_command(pj_command(&pipeline, &cache, &[]));
    let mut host_command = Command::new("/bin/sh");
    host_command
        .args(["-c", &pipeline])
        .env("LC_ALL", "C")
        .stdin(Stdio::null());
    let host = run_bounded_command(host_command);
    assert_eq!(pj.stdout, host.stdout);
    assert_eq!(pj.code(), host.code());
    assert_eq!(pj.code(), 0);
    assert_eq!(pj.stdout, FIRST_UPPER);
    let _ = std::fs::remove_dir_all(&dir);
}
