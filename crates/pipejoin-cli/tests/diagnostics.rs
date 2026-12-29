//! Integration tests for stderr diagnostics formatting and propagation.

mod support;

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use support::{BoundedOutput, run_bounded};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);
const LOCALE_KEYS: [&str; 5] = ["LC_ALL", "LC_CTYPE", "LC_COLLATE", "LC_NUMERIC", "LANG"];

fn temp_dir(tag: &str) -> PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("pj-diag-{tag}-{}-{id}", std::process::id()));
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

fn pj_command(pipeline: &str, cache: &Path, extra: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pj"));
    apply_env(&mut command, cache);
    command.args(extra);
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

fn run_bounded_command(mut command: Command) -> BoundedOutput {
    run_bounded(&mut command, Duration::from_secs(10))
}

fn run_pj(pipeline: &str, cache: &Path) -> BoundedOutput {
    run_bounded_command(pj_command(pipeline, cache, &[]))
}

fn assert_host_parity(pj: &BoundedOutput, pipeline: &str) {
    let host = run_bounded_command(host_command(pipeline));
    assert!(!pj.timed_out, "pj timed out for {pipeline}");
    assert!(!host.timed_out, "host timed out for {pipeline}");
    assert_eq!(pj.stdout, host.stdout, "stdout mismatch for {pipeline}");
    assert_eq!(pj.code(), host.code(), "status mismatch for {pipeline}");
}

fn stderr_text(output: &BoundedOutput) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn assert_parse_failure(
    pj: &BoundedOutput,
    pipeline: &str,
    expected_stdout: &[u8],
    expected_code: i32,
) {
    assert_host_parity(pj, pipeline);
    assert_eq!(pj.code(), expected_code);
    assert_eq!(pj.stdout, expected_stdout);
    let stderr = stderr_text(pj);
    assert!(stderr.contains("jq: parse error"), "stderr: {stderr}");
    assert_eq!(stderr.lines().count(), 1, "stderr: {stderr}");
}

fn assert_path_failure(pj: &BoundedOutput, pipeline: &str) {
    assert_host_parity(pj, pipeline);
    assert_eq!(pj.code(), 5);
    assert_eq!(pj.stdout, b"");
    let stderr = stderr_text(pj);
    assert!(stderr.contains("jq: error"), "stderr: {stderr}");
    assert!(stderr.contains("Cannot index"), "stderr: {stderr}");
    assert_eq!(stderr.lines().count(), 1, "stderr: {stderr}");
}

fn write_jsonl_file(dir: &Path, min_bytes: usize) -> PathBuf {
    let path = dir.join("large.jsonl");
    let mut file = std::io::BufWriter::new(std::fs::File::create(&path).expect("create"));
    file.write_all(b"{\"a\":1}\n{\"a\":2}\n{\"a\":}\n")
        .expect("write prefix");
    let line = b"{\"a\":9}\n";
    let mut written = 0_usize;
    while written < min_bytes {
        file.write_all(line).expect("write filler");
        written += line.len();
    }
    file.flush().expect("flush");
    path
}

fn write_fixture(dir: &Path, name: &str, data: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, data).expect("write fixture");
    path
}

#[test]
fn missing_file_diagnostic_uses_os_message_text_without_os_error_suffix() {
    let dir = temp_dir("missing");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let missing = dir.join("missing.txt");
    let pipeline = format!("cat {}", shell_quote(&missing));
    let pj = run_pj(&pipeline, &cache);
    assert_host_parity(&pj, &pipeline);
    let expected = format!("cat: {}: No such file or directory\n", missing.display());
    assert_eq!(stderr_text(&pj), expected);
    assert!(!stderr_text(&pj).contains("os error"));

    let counted = format!("cat {} | wc -l", shell_quote(&missing));
    let pj_counted = run_pj(&counted, &cache);
    assert_host_parity(&pj_counted, &counted);
    assert_eq!(stderr_text(&pj_counted), expected);
    assert_eq!(pj_counted.code(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn jq_parse_diagnostic_propagates_in_fused_serial() {
    let dir = temp_dir("serial-parse");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let malformed = write_fixture(&dir, "malformed.jsonl", b"{\"a\":1}\n{\"a\":}\n{\"a\":3}\n");
    let pipeline = format!("cat {} | jq -r '.a'", shell_quote(&malformed));
    let pj = run_pj(&pipeline, &cache);
    assert_parse_failure(&pj, &pipeline, b"1\n", 5);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn jq_path_diagnostic_propagates_in_fused_serial() {
    let dir = temp_dir("serial-path");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let root_number = write_fixture(&dir, "root.jsonl", b"5\n");
    let pipeline = format!("cat {} | jq -r '.a'", shell_quote(&root_number));
    let pj = run_pj(&pipeline, &cache);
    assert_path_failure(&pj, &pipeline);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn jq_diagnostic_propagates_in_parallel_prefix_and_serial_chain_jobs_matrix() {
    let dir = temp_dir("jobs");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let large = write_jsonl_file(&dir, 9 * 1024 * 1024);
    let pipeline = format!("cat {} | grep -a a | jq -r '.a'", shell_quote(&large));
    let mut outputs = Vec::new();
    for args in [&[][..], &["--jobs", "1"][..], &["--jobs", "4"][..]] {
        let pj = run_bounded_command(pj_command(&pipeline, &cache, args));
        assert_parse_failure(&pj, &pipeline, b"1\n2\n", 5);
        let code = pj.code();
        let stderr = stderr_text(&pj);
        outputs.push((pj.stdout, code, stderr));
    }
    assert!(outputs.windows(2).all(|pair| pair[0] == pair[1]));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn jq_parse_diagnostic_propagates_before_opaque_hybrid_component() {
    let dir = temp_dir("hybrid-before");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let malformed = write_fixture(&dir, "malformed.jsonl", b"{\"a\":1}\n{\"a\":}\n{\"a\":3}\n");
    let pipeline = format!(
        "cat {} | jq -r '.a' | sed 's/^/> /'",
        shell_quote(&malformed)
    );
    let pj = run_pj(&pipeline, &cache);
    assert_parse_failure(&pj, &pipeline, b"> 1\n", 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn jq_parse_diagnostic_propagates_after_opaque_hybrid_component() {
    let dir = temp_dir("hybrid-after");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let malformed = write_fixture(&dir, "malformed.jsonl", b"{\"a\":1}\n{\"a\":}\n{\"a\":3}\n");
    let pipeline = format!(
        "cat {} | sed 's/^/ /' | jq -r '.a'",
        shell_quote(&malformed)
    );
    let pj = run_pj(&pipeline, &cache);
    assert_parse_failure(&pj, &pipeline, b"1\n", 5);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn jq_path_diagnostic_propagates_after_opaque_hybrid_component() {
    let dir = temp_dir("hybrid-path");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let root_number = write_fixture(&dir, "root.jsonl", b"5\n");
    let pipeline = format!(
        "cat {} | sed 's/^/ /' | jq -r '.a'",
        shell_quote(&root_number)
    );
    let pj = run_pj(&pipeline, &cache);
    assert_path_failure(&pj, &pipeline);
    let _ = std::fs::remove_dir_all(&dir);
}
