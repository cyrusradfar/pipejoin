//! Integration tests for the Tier 2 `awk` numeric-sum path.

use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

const LOCALE_KEYS: [&str; 5] = ["LC_ALL", "LC_CTYPE", "LC_COLLATE", "LC_NUMERIC", "LANG"];
const SUM_FIELD1: &str = "awk '{s += $1} END {print s}'";

fn temp_dir(tag: &str) -> PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("pj-t2-{tag}-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mk dir");
    dir
}

fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
}

fn apply_env(command: &mut Command, cache: &Path, envs: &[(&str, &str)]) {
    for key in LOCALE_KEYS {
        command.env_remove(key);
    }
    command.env_remove("PIPEJOIN_JIT_FORCE_FAIL");
    command.env("LC_ALL", "C");
    command.env("PIPEJOIN_CACHE_DIR", cache);
    for (key, value) in envs {
        command.env(key, value);
    }
}

fn pj_command(pipeline: &str, cache: &Path, envs: &[(&str, &str)]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pj"));
    apply_env(&mut command, cache, envs);
    command.arg("--").arg(pipeline);
    command
}

fn host_command(pipeline: &str) -> Command {
    let mut command = Command::new("/bin/sh");
    for key in LOCALE_KEYS {
        command.env_remove(key);
    }
    command.env_remove("PIPEJOIN_JIT_FORCE_FAIL");
    command.env("LC_ALL", "C");
    command.arg("-c").arg(pipeline);
    command
}

fn run_pj(pipeline: &str, cache: &Path, envs: &[(&str, &str)]) -> Output {
    pj_command(pipeline, cache, envs)
        .stdin(Stdio::null())
        .output()
        .expect("run pj")
}

fn run_host(pipeline: &str) -> Output {
    host_command(pipeline)
        .stdin(Stdio::null())
        .output()
        .expect("run host")
}

fn code(output: &Output) -> i32 {
    output.status.code().unwrap_or(-1)
}

fn assert_pj_matches_host(pipeline: &str, cache: &Path, envs: &[(&str, &str)]) {
    let pj = run_pj(pipeline, cache, envs);
    let host = run_host(pipeline);
    assert_eq!(pj.stdout, host.stdout, "stdout mismatch for {pipeline}");
    assert_eq!(code(&pj), code(&host), "status mismatch for {pipeline}");
}

fn explain_pj(pipeline: &str, jobs: &str, cache: &Path) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pj"));
    apply_env(&mut command, cache, &[]);
    command.args(["--explain", "--jobs", jobs, "--", pipeline]);
    let output = command.stdin(Stdio::null()).output().expect("run explain");
    assert_eq!(code(&output), 0);
    String::from_utf8(output.stdout).expect("utf8 explain")
}

fn cache_entries(cache: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(cache)
        .expect("read cache")
        .map(|entry| entry.expect("cache entry").path())
        .collect();
    entries.sort();
    entries
}

fn write_file(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).expect("write input");
    path
}

#[test]
fn awk_sum_regular_file_parity_matches_host() {
    let dir = temp_dir("parity");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let cases: &[&[u8]] = &[
        b"1\n2\n3\n",
        b"1.5\n2.25\n-3\n0\n",
        b"-0\n0\n",
        b"",
        b"abc\nxyz\n",
        b"12abc\n3\n",
        b"  2\t3\n\t4  5\n",
        b"1 2\n\n  \n3\n",
        b"0.1\n0.2\n",
        b"1000000\n",
        b"123456.789\n",
        b"1e-7\n0.000001\n",
        b"1e20\n1\n",
        b"1\n2\n3",
        b"+4\n-.5\n",
    ];
    for (index, input) in cases.iter().enumerate() {
        let file = write_file(&dir, &format!("case{index}.txt"), input);
        let pipeline = format!("cat {} | {SUM_FIELD1}", shell_quote(&file));
        assert_pj_matches_host(&pipeline, &cache, &[]);
    }
    let field2 = write_file(&dir, "field2.txt", b"a 2\nb 3.5\nc\n");
    let pipeline = format!(
        "cat {} | awk '{{total += $2}} END {{print total}}'",
        shell_quote(&field2)
    );
    assert_pj_matches_host(&pipeline, &cache, &[]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn awk_sum_order_sensitive_values_across_batch_boundaries_match_host() {
    let dir = temp_dir("batch");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let mut input = Vec::new();
    for _ in 0..4095 {
        input.extend_from_slice(b"0\n");
    }
    input.extend_from_slice(b"1\n1e16\n1\n-1e16\n");
    let file = write_file(&dir, "batch.txt", &input);
    let pipeline = format!("cat {} | {SUM_FIELD1}", shell_quote(&file));
    assert_pj_matches_host(&pipeline, &cache, &[]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn awk_sum_explain_reports_tier2_and_serial_plan_without_probing_cache() {
    let dir = temp_dir("explain");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let large = dir.join("large.txt");
    let mut file = std::io::BufWriter::new(std::fs::File::create(&large).expect("create"));
    let line = b"1234567\n";
    let mut written = 0_usize;
    while written < 8 * 1024 * 1024 + 1024 {
        std::io::Write::write_all(&mut file, line).expect("write");
        written += line.len();
    }
    std::io::Write::flush(&mut file).expect("flush");
    let pipeline = format!("cat {} | {SUM_FIELD1}", shell_quote(&large));
    let explain = explain_pj(&pipeline, "4", &cache);
    assert!(explain.contains("Stage 2: supported | awk '{s += $1} END {print s}' | op=awk-sum | Tier 2 (Cranelift) | group=1\n"), "{explain}");
    assert!(explain.contains("  Tier 2 stages: 1\n"), "{explain}");
    assert!(
        explain.contains("Parallel: serial (reason=no chunk-safe leading stage or sort stage)\n"),
        "{explain}"
    );
    assert!(!explain.contains("Parallel: enabled"), "{explain}");
    assert!(!explain.contains("prefix=stages"), "{explain}");
    assert!(explain.contains("Fallback boundaries: 0\n"), "{explain}");
    assert!(cache_entries(&cache).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

fn single_cache_entry(cache: &Path) -> PathBuf {
    let entries = cache_entries(cache);
    assert_eq!(entries.len(), 1, "cache entries: {entries:?}");
    let path = entries.into_iter().next().expect("cache entry");
    assert_eq!(path.extension().and_then(|ext| ext.to_str()), Some("pjobj"));
    path
}

fn assert_cache_unchanged(before: &std::fs::Metadata, after: &std::fs::Metadata) {
    assert_eq!(before.ino(), after.ino(), "cache file was rewritten");
    assert_eq!(before.modified().ok(), after.modified().ok());
    assert_eq!(before.len(), after.len());
}

#[test]
fn awk_sum_default_execution_uses_cache_on_second_run() {
    let dir = temp_dir("cache");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let file = write_file(&dir, "input.txt", b"1\n2.5\n-3\n");
    let pipeline = format!("cat {} | {SUM_FIELD1}", shell_quote(&file));
    let first = run_pj(&pipeline, &cache, &[]);
    let host = run_host(&pipeline);
    assert_eq!(first.stdout, host.stdout);
    assert_eq!(code(&first), code(&host));
    let entry = single_cache_entry(&cache);
    let before = std::fs::metadata(&entry).expect("first metadata");
    let second = run_pj(&pipeline, &cache, &[]);
    assert_eq!(second.stdout, host.stdout);
    assert_eq!(code(&second), code(&host));
    assert_eq!(cache_entries(&cache), vec![entry.clone()]);
    let after = std::fs::metadata(&entry).expect("second metadata");
    assert_cache_unchanged(&before, &after);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn awk_sum_forced_jit_failure_falls_back_to_host_awk() {
    let dir = temp_dir("forcefail");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let file = write_file(&dir, "input.txt", b"1\n2.5\n-3\n1e20\n");
    let pipeline = format!("cat {} | {SUM_FIELD1}", shell_quote(&file));
    assert_pj_matches_host(&pipeline, &cache, &[("PIPEJOIN_JIT_FORCE_FAIL", "1")]);
    assert!(
        cache_entries(&cache).is_empty(),
        "fallback must not compile or write a cache artifact"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn awk_sum_binary_and_streamed_inputs_lower_to_host_fallback() {
    let dir = temp_dir("fallback");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let binary = write_file(&dir, "binary.dat", b"1\n2\0 99\n3\n4\n");
    let binary_pipeline = format!("cat {} | {SUM_FIELD1}", shell_quote(&binary));
    let explain = explain_pj(&binary_pipeline, "4", &cache);
    assert!(explain.contains(
        "Stage 2: opaque | awk '{s += $1} END {print s}' | op=awk-sum | Tier 2 (Cranelift) | group=none | fallback=profile fallback\n"
    ), "{explain}");
    assert!(
        explain.contains("Parallel: serial (reason=fallback present)\n"),
        "{explain}"
    );
    assert_pj_matches_host(&binary_pipeline, &cache, &[]);
    assert!(cache_entries(&cache).is_empty());

    let streamed_input = b"1\n2.5\n-3\n";
    let mut child = pj_command(SUM_FIELD1, &cache, &[])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn pj");
    std::io::Write::write_all(&mut child.stdin.take().expect("stdin"), streamed_input)
        .expect("write stdin");
    let pj = child.wait_with_output().expect("pj output");
    let host = host_command(SUM_FIELD1)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map(|mut host_child| {
            std::io::Write::write_all(
                &mut host_child.stdin.take().expect("host stdin"),
                streamed_input,
            )
            .expect("write host stdin");
            host_child.wait_with_output().expect("host output")
        })
        .expect("spawn host");
    assert_eq!(pj.stdout, host.stdout);
    assert_eq!(code(&pj), code(&host));
    assert!(cache_entries(&cache).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unsupported_awk_forms_remain_opaque_and_print_forms_stay_tier1() {
    let dir = temp_dir("opaque");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let file = write_file(&dir, "input.txt", b"1 10\n2 20\n3 30\n");
    let unsupported = format!(
        "cat {} | awk '{{s += $1 + 1}} END {{print s}}'",
        shell_quote(&file)
    );
    let explain = explain_pj(&unsupported, "4", &cache);
    assert!(explain.contains(
        "Stage 2: opaque | awk '{s += $1 + 1} END {print s}' | op=opaque | Tier 1 | group=none | fallback=unsupported\n"
    ), "{explain}");
    assert!(
        explain.contains("Parallel: serial (reason=fallback present)\n"),
        "{explain}"
    );
    assert_pj_matches_host(&unsupported, &cache, &[]);

    let print_pipeline = format!("cat {} | awk '{{print $2}}'", shell_quote(&file));
    let print_explain = explain_pj(&print_pipeline, "4", &cache);
    assert!(
        print_explain
            .contains("Stage 2: supported | awk '{print $2}' | op=awk-print | Tier 1 | group=1\n"),
        "{print_explain}"
    );
    assert_pj_matches_host(&print_pipeline, &cache, &[]);
    assert!(cache_entries(&cache).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
