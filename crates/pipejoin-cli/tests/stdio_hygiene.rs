//! Integration tests for closed standard descriptors and fd sentinels.

mod support;

use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use support::{BoundedOutput, run_bounded, run_bounded_closing_fds};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

const LOCALE_KEYS: [&str; 5] = ["LC_ALL", "LC_CTYPE", "LC_COLLATE", "LC_NUMERIC", "LANG"];

fn temp_dir(tag: &str) -> PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("pj-stdio-{tag}-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mk dir");
    dir
}

fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
}

fn apply_env(command: &mut Command, cache: &Path) {
    for key in LOCALE_KEYS {
        command.env_remove(key);
    }
    command.env("LC_ALL", "C");
    command.env("PIPEJOIN_CACHE_DIR", cache);
    command.stdin(Stdio::null());
}

fn pj_command(pipeline: &str, cache: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pj"));
    apply_env(&mut command, cache);
    command.arg("--").arg(pipeline);
    command
}

fn host_command(pipeline: &str) -> Command {
    let mut command = Command::new("/bin/sh");
    for key in LOCALE_KEYS {
        command.env_remove(key);
    }
    command.env("LC_ALL", "C");
    command.stdin(Stdio::null());
    command.arg("-c").arg(pipeline);
    command
}

fn run_closed(mut command: Command, close_fds: &[i32]) -> BoundedOutput {
    run_bounded_closing_fds(&mut command, Duration::from_secs(5), close_fds)
}

fn assert_same(candidate: &BoundedOutput, host: &BoundedOutput, label: &str) {
    assert!(!candidate.timed_out, "candidate timed out: {label}");
    assert!(!host.timed_out, "host timed out: {label}");
    assert_eq!(candidate.stdout, host.stdout, "stdout mismatch: {label}");
    assert_eq!(candidate.code(), host.code(), "status mismatch: {label}");
}

#[test]
fn closed_stdin_routes_stdin_pipelines_to_host_and_keeps_file_fusion() {
    let dir = temp_dir("stdin");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let data = dir.join("data.txt");
    std::fs::write(&data, b"alpha\nbeta\ngamma\n").expect("write data");
    let file_pipeline = format!("cat {} | wc -l", shell_quote(&data));
    for pipeline in ["wc -l", "wc -l | cat", file_pipeline.as_str()] {
        let pj = run_closed(pj_command(pipeline, &cache), &[0]);
        let host = run_closed(host_command(pipeline), &[0]);
        assert_same(&pj, &host, pipeline);
    }
    let file_run = run_closed(pj_command(&file_pipeline, &cache), &[0]);
    assert_eq!(file_run.code(), 0);
    assert!(
        file_run.stderr.is_empty(),
        "file-backed fusion must not fall back"
    );
    assert_eq!(
        std::fs::read(&data).expect("read data"),
        b"alpha\nbeta\ngamma\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn closed_stdout_fails_only_on_actual_output_and_matches_host() {
    let dir = temp_dir("stdout");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let empty = dir.join("empty.txt");
    std::fs::write(&empty, b"").expect("write empty");
    let data = dir.join("data.txt");
    std::fs::write(&data, b"a\nb\nc\n").expect("write data");
    let empty_pipeline = format!("cat {} | tr a-z A-Z", shell_quote(&empty));
    let pj_empty = run_closed(pj_command(&empty_pipeline, &cache), &[1]);
    let host_empty = run_closed(host_command(&empty_pipeline), &[1]);
    assert_same(&pj_empty, &host_empty, &empty_pipeline);
    assert_eq!(pj_empty.code(), 0);
    let dev_null_pipeline = "cat /dev/null | tr a-z A-Z";
    let pj_dev_null = run_closed(pj_command(dev_null_pipeline, &cache), &[1]);
    let host_dev_null = run_closed(host_command(dev_null_pipeline), &[1]);
    assert_same(&pj_dev_null, &host_dev_null, dev_null_pipeline);
    assert_eq!(pj_dev_null.code(), 0);

    let nonempty_pipeline = format!("cat {} | wc -l", shell_quote(&data));
    let pj_nonempty = run_closed(pj_command(&nonempty_pipeline, &cache), &[1]);
    let host_nonempty = run_closed(host_command(&nonempty_pipeline), &[1]);
    assert_same(&pj_nonempty, &host_nonempty, &nonempty_pipeline);
    assert_eq!(pj_nonempty.code(), 1);
    assert!(
        String::from_utf8_lossy(&pj_nonempty.stderr).contains("Bad file descriptor"),
        "stderr: {}",
        String::from_utf8_lossy(&pj_nonempty.stderr)
    );
    assert_eq!(std::fs::read(&data).expect("read data"), b"a\nb\nc\n");

    let hybrid_pipeline = format!("cat {} | sed 's/a/A/' | wc -l", shell_quote(&data));
    let pj_hybrid = run_closed(pj_command(&hybrid_pipeline, &cache), &[1]);
    let host_hybrid = run_closed(host_command(&hybrid_pipeline), &[1]);
    assert_same(&pj_hybrid, &host_hybrid, &hybrid_pipeline);
    assert_eq!(pj_hybrid.code(), 1);
    assert!(
        String::from_utf8_lossy(&pj_hybrid.stderr).contains("Bad file descriptor")
            || !pj_hybrid.stderr.is_empty(),
        "hybrid closed stdout must report the write failure"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn closed_stderr_is_harmless_for_diagnostics_and_children() {
    let dir = temp_dir("stderr");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let missing = dir.join("missing.txt");
    let missing_pipeline = format!("cat {} | wc -l", shell_quote(&missing));
    let pj = run_closed(pj_command(&missing_pipeline, &cache), &[2]);
    let host = run_closed(host_command(&missing_pipeline), &[2]);
    assert_same(&pj, &host, &missing_pipeline);
    assert_eq!(pj.code(), 0);

    let data = dir.join("data.txt");
    std::fs::write(&data, b"a\nb\n").expect("write data");
    let opaque_pipeline = format!("cat {} | sh -c 'echo err >&2; cat'", shell_quote(&data));
    let pj_opaque = run_closed(pj_command(&opaque_pipeline, &cache), &[2]);
    let host_opaque = run_closed(host_command(&opaque_pipeline), &[2]);
    assert_same(&pj_opaque, &host_opaque, &opaque_pipeline);
    assert_eq!(pj_opaque.stdout, b"a\nb\n");
    assert!(pj_opaque.stderr.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn closed_fds_work_through_shell_fallback_and_wrapper_exec_paths() {
    let dir = temp_dir("execpaths");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let pj_sh = dir.join("pj-sh");
    symlink(env!("CARGO_BIN_EXE_pj"), &pj_sh).expect("symlink pj-sh");
    let input = dir.join("input.txt");
    std::fs::write(&input, b"one\ntwo\n").expect("write input");
    let file_pipeline = format!("cat {} | wc -l", shell_quote(&input));

    // Non-C locale routes through run_shell_pipeline.
    let mut pj_fallback = pj_command(&file_pipeline, &cache);
    pj_fallback.env("LC_ALL", "C.UTF-8");
    let pj = run_closed(pj_fallback, &[1]);
    let mut host_fallback = host_command(&file_pipeline);
    host_fallback.env("LC_ALL", "C.UTF-8");
    let host = run_closed(host_fallback, &[1]);
    assert_same(&pj, &host, "non-C shell fallback closed stdout");
    assert_eq!(pj.code(), 1);

    // Wrapper passthrough execs the host shell with closed descriptors.
    let mut wrapper = Command::new(&pj_sh);
    for key in LOCALE_KEYS {
        wrapper.env_remove(key);
    }
    wrapper
        .env("LC_ALL", "C")
        .env("PIPEJOIN_CACHE_DIR", &cache)
        .stdin(Stdio::null())
        .args(["-c", "printf 'out\\n'"]);
    let pj_wrapper = run_closed(wrapper, &[1]);
    let mut host_shell = Command::new("/bin/sh");
    host_shell
        .stdin(Stdio::null())
        .env("LC_ALL", "C")
        .args(["-c", "printf 'out\\n'"]);
    let host_wrapper = run_closed(host_shell, &[1]);
    assert_same(
        &pj_wrapper,
        &host_wrapper,
        "wrapper passthrough closed stdout",
    );

    let mut wrapper_stdin = Command::new(&pj_sh);
    wrapper_stdin
        .stdin(Stdio::null())
        .env("LC_ALL", "C")
        .env("PIPEJOIN_CACHE_DIR", &cache)
        .args(["-c", "wc -l"]);
    let pj_wrapper_stdin = run_closed(wrapper_stdin, &[0]);
    let mut host_shell_stdin = Command::new("/bin/sh");
    host_shell_stdin
        .stdin(Stdio::null())
        .env("LC_ALL", "C")
        .args(["-c", "wc -l"]);
    let host_wrapper_stdin = run_closed(host_shell_stdin, &[0]);
    assert_same(
        &pj_wrapper_stdin,
        &host_wrapper_stdin,
        "wrapper passthrough closed stdin",
    );

    // Middle opaque child with piped stdout still runs while stderr stays closed.
    let middle_pipeline = format!(
        "cat {} | grep -a o | sort | sed 's/^/>/'",
        shell_quote(&input)
    );
    let pj_middle = run_closed(pj_command(&middle_pipeline, &cache), &[2]);
    let host_middle = run_closed(host_command(&middle_pipeline), &[2]);
    assert_same(&pj_middle, &host_middle, "middle child closed stderr");

    let _ = std::fs::remove_dir_all(&dir);
}

fn run_read_only_stdout_program(program: &str, args: &[&str], cache: &Path) -> BoundedOutput {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "exec 1</dev/null; exec \"$@\"", "sh", program]);
    command.args(args);
    apply_env(&mut command, cache);
    run_bounded(&mut command, Duration::from_secs(5))
}

fn assert_read_only_stdout_matches_host(
    pipeline: &str,
    expected_code: i32,
    cache: &Path,
) -> BoundedOutput {
    let pj = run_read_only_stdout_program(env!("CARGO_BIN_EXE_pj"), &["--", pipeline], cache);
    let host = run_read_only_stdout_program("/bin/sh", &["-c", pipeline], cache);
    assert!(!pj.timed_out && !host.timed_out, "timeout: {pipeline}");
    assert_eq!(pj.stdout, host.stdout, "stdout mismatch: {pipeline}");
    assert_eq!(pj.code(), host.code(), "status mismatch: {pipeline}");
    assert_eq!(pj.code(), expected_code, "expected status: {pipeline}");
    pj
}

#[test]
fn read_only_stdout_fails_only_on_actual_output_and_matches_host() {
    let dir = temp_dir("readonly-stdout");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let data = dir.join("data.txt");
    std::fs::write(&data, b"a\nb\nc\nd\n").expect("write data");
    let nonempty = format!("cat {} | wc -l", shell_quote(&data));
    let pj = assert_read_only_stdout_matches_host(&nonempty, 1, &cache);
    assert!(!pj.stderr.is_empty());
    let empty = "cat /dev/null | tr a-z A-Z";
    let pj_empty = assert_read_only_stdout_matches_host(empty, 0, &cache);
    assert!(pj_empty.stderr.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn input_file_is_not_modified_or_reused_as_stdout() {
    let dir = temp_dir("noreuse");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let data = dir.join("data.txt");
    let original = b"line one\nline two\n";
    std::fs::write(&data, original).expect("write data");
    let mut perms = std::fs::metadata(&data).expect("meta").permissions();
    perms.set_mode(0o444);
    std::fs::set_permissions(&data, perms).expect("chmod read-only");
    let pipeline = format!("cat {} | wc -l", shell_quote(&data));
    let pj = run_closed(pj_command(&pipeline, &cache), &[0, 1]);
    let host = run_closed(host_command(&pipeline), &[0, 1]);
    assert_same(&pj, &host, "read-only input for file-backed pipeline");
    assert_eq!(std::fs::read(&data).expect("read data"), original);
    let _ = std::fs::remove_dir_all(&dir);
}
