//! Integration tests for `pj --explain` and fused CLI execution.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

fn temp_dir(tag: &str) -> PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("pj-explain-{tag}-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mk dir");
    dir
}

fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
}

fn run_explain(pipeline: &str, jobs: &str, cache_dir: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pj"))
        .args(["--explain", "--jobs", jobs, pipeline])
        .env("PIPEJOIN_CACHE_DIR", cache_dir)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .expect("run pj --explain")
}

fn run_exec(pipeline: &str, jobs: Option<&str>, cache_dir: &Path) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pj"));
    if let Some(jobs) = jobs {
        command.args(["--jobs", jobs]);
    }
    command
        .arg("--")
        .arg(pipeline)
        .env("PIPEJOIN_CACHE_DIR", cache_dir)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .expect("run pj")
}

fn run_exec_with_stdin(pipeline: &str, jobs: &str, cache_dir: &Path, input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_pj"))
        .args(["--jobs", jobs, "--", pipeline])
        .env("PIPEJOIN_CACHE_DIR", cache_dir)
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn pj");
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(input).expect("write stdin");
    }
    child.wait_with_output().expect("wait pj")
}

fn run_host(pipeline: &str, input: Option<&[u8]>) -> Output {
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", pipeline])
        .env("LC_ALL", "C")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    match input {
        Some(data) => {
            command.stdin(Stdio::piped());
            let mut child = command.spawn().expect("spawn host");
            if let Some(mut stdin) = child.stdin.take() {
                stdin.write_all(data).expect("write host stdin");
            }
            child.wait_with_output().expect("host output")
        }
        None => command.stdin(Stdio::null()).output().expect("host output"),
    }
}

fn explain_text(output: &Output) -> String {
    assert_eq!(output.status.code(), Some(0));
    String::from_utf8(output.stdout.clone()).expect("utf8 explain")
}

fn assert_contains_all(text: &str, expected: &[&str]) {
    for item in expected {
        assert!(text.contains(item), "missing {item:?} in:\n{text}");
    }
}

fn assert_no_cache_entries(cache_dir: &Path) {
    let entries: Vec<_> = std::fs::read_dir(cache_dir)
        .expect("read cache dir")
        .collect();
    assert!(entries.is_empty(), "cache dir must stay untouched");
}

fn large_text_file(dir: &Path) -> PathBuf {
    let path = dir.join("large.txt");
    let mut file = std::io::BufWriter::new(std::fs::File::create(&path).expect("create"));
    let line = b"row:other:payload-xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\n";
    let mut written = 0_usize;
    while written < 8 * 1024 * 1024 + 4096 {
        file.write_all(line).expect("write line");
        written += line.len();
    }
    file.write_all(b"row:needle:1\nrow:needle:2\nrow:needle:3\n")
        .expect("write needles");
    file.flush().expect("flush");
    path
}

fn large_binary_file(dir: &Path) -> PathBuf {
    let path = dir.join("large.bin");
    let mut data = vec![0_u8];
    let line = b"row:other:payload-xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\n";
    while data.len() < 8 * 1024 * 1024 + 4096 {
        data.extend_from_slice(line);
    }
    data.extend_from_slice(b"row:needle:1\nrow:needle:2\nrow:needle:3\n");
    std::fs::write(&path, data).expect("write binary");
    path
}

#[test]
fn explain_regular_file_all_fused_has_no_side_effects() {
    let dir = temp_dir("fused");
    let data = dir.join("data.txt");
    std::fs::write(&data, b"foo:1\nbar:2\n").expect("write data");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache dir");
    let pipeline = format!("cat {} | grep foo | cut -d: -f1", data.display());
    let text = explain_text(&run_explain(&pipeline, "4", &cache));
    assert_contains_all(
        &text,
        &[
            "Stage 2: supported | grep foo | op=grep | Tier 1 | group=1\n",
            "  Supported stages: 2\n",
            "  Fallback boundaries: 0\n",
            "  Processes spawned by Pipejoin: 1\n",
            "Parallel: serial (reason=small input)\n",
        ],
    );
    assert!(!text.contains("foo:1"));
    assert_no_cache_entries(&cache);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn explain_binary_file_lowers_plain_grep() {
    let dir = temp_dir("binary");
    let data = dir.join("data.bin");
    std::fs::write(&data, b"foo\0bar\n").expect("write data");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache dir");
    let pipeline = format!("cat {} | grep foo | wc -l", data.display());
    let text = explain_text(&run_explain(&pipeline, "4", &cache));
    assert_contains_all(
        &text,
        &[
            "fallback=profile fallback",
            "  Supported stages: 1\n",
            "  Opaque runs: 1\n",
            "  Fallback boundaries: 2\n",
            "  Processes spawned by Pipejoin: 2\n",
            "Parallel: serial (reason=fallback present)\n",
        ],
    );
    assert_no_cache_entries(&cache);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn explain_missing_file_and_whole_fallback() {
    let dir = temp_dir("missing");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache dir");
    let missing = dir.join("does-not-exist");
    let pipeline = format!("cat {} | grep x", missing.display());
    let text = explain_text(&run_explain(&pipeline, "4", &cache));
    assert_contains_all(
        &text,
        &["fallback=profile fallback", "reason=fallback present"],
    );
    let whole = explain_text(&run_explain("cat a && grep b", "4", &cache));
    assert_eq!(
        whole,
        "Pipeline: cat a && grep b\nWhole-pipeline fallback\nParallel: serial (reason=fallback present)\n"
    );
    assert_no_cache_entries(&cache);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn explain_multiple_files_reason_and_jobs_one() {
    let dir = temp_dir("multi");
    let first = dir.join("a.txt");
    let second = dir.join("b.txt");
    std::fs::write(&first, b"a\n").expect("write first");
    std::fs::write(&second, b"b\n").expect("write second");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache dir");
    let pipeline = format!(
        "cat {} {} | grep -a a",
        shell_quote(&first),
        shell_quote(&second)
    );
    let text = explain_text(&run_explain(&pipeline, "4", &cache));
    assert_contains_all(
        &text,
        &[
            "Stage 1: source | cat",
            "Parallel: serial (reason=multiple files)\n",
        ],
    );
    let large_pipeline = format!(
        "cat {} | grep -a needle",
        shell_quote(&large_text_file(&dir))
    );
    let jobs_one = explain_text(&run_explain(&large_pipeline, "1", &cache));
    assert!(jobs_one.contains("Parallel: serial (reason=jobs=1)\n"));
    assert_no_cache_entries(&cache);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_parallel_jobs_matrix_and_explain_match_host() {
    let dir = temp_dir("parallel");
    let large = large_text_file(&dir);
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache dir");
    let pipeline = format!(
        "cat {} | cut -d: -f2 | grep needle | wc -l",
        shell_quote(&large)
    );
    let host = run_host(&pipeline, None);
    assert_eq!(host.status.code(), Some(0));
    let mut outputs = Vec::new();
    for jobs in [Some("4"), Some("1"), None] {
        let result = run_exec(&pipeline, jobs, &cache);
        assert_eq!(result.status.code(), Some(0), "{jobs:?}");
        assert_eq!(result.stdout, host.stdout, "{jobs:?}");
        outputs.push(result.stdout);
    }
    assert!(outputs.windows(2).all(|pair| pair[0] == pair[1]));
    assert_no_cache_entries(&cache);

    let explain = explain_text(&run_explain(&pipeline, "4", &cache));
    assert_contains_all(
        &explain,
        &[
            "Stage 2: supported | cut -d: -f2 | op=cut | Tier 1 | group=1\n",
            "Stage 3: supported | grep needle | op=grep | Tier 1 | group=1\n",
            "Stage 4: supported | wc -l | op=wc-l | Tier 1 | group=1\n",
            "  Fallback boundaries: 0\n",
            "Parallel: enabled (jobs=4, prefix=stages 2-3, parallel_sort=none, thresholds=prefix>=8388608,sort>=8388608)\n",
        ],
    );
    let explain_one = explain_text(&run_explain(&pipeline, "1", &cache));
    assert!(explain_one.contains("Parallel: serial (reason=jobs=1)\n"));
    assert_no_cache_entries(&cache);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_explain_prefix_none_sort_is_enabled() {
    let dir = temp_dir("sortplan");
    let large = large_text_file(&dir);
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache dir");
    let pipeline = format!("cat {} | sort | head -n 1", shell_quote(&large));
    let text = explain_text(&run_explain(&pipeline, "4", &cache));
    assert_contains_all(
        &text,
        &[
            "Stage 2: supported | sort | op=sort | Tier 1 | group=1 | barrier\n",
            "Parallel: enabled (jobs=4, prefix=none, parallel_sort=stages 2, thresholds=prefix>=8388608,sort>=8388608)\n",
        ],
    );
    assert_no_cache_entries(&cache);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_binary_large_input_and_streamed_stdin_stay_serial_and_match_host() {
    let dir = temp_dir("binarystream");
    let binary = large_binary_file(&dir);
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache dir");
    let pipeline = format!("cat {} | grep -a needle | wc -l", shell_quote(&binary));
    let explain = explain_text(&run_explain(&pipeline, "4", &cache));
    assert!(explain.contains("Parallel: serial (reason=binary input)\n"));
    let host = run_host(&pipeline, None);
    let result = run_exec(&pipeline, Some("4"), &cache);
    assert_eq!(result.status.code(), host.status.code());
    assert_eq!(result.stdout, host.stdout);

    let stream_explain = Command::new(env!("CARGO_BIN_EXE_pj"))
        .args(["--explain", "--jobs", "4", "grep -a needle | wc -l"])
        .env("PIPEJOIN_CACHE_DIR", &cache)
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn explain")
        .wait_with_output()
        .expect("explain output");
    let stream_text = explain_text(&stream_explain);
    assert!(stream_text.contains("Parallel: serial (reason=streamed input)\n"));
    let stream_data = b"needle 1\nother\nneedle\0 2\n";
    let stream_result = run_exec_with_stdin("grep -a needle | wc -l", "4", &cache, stream_data);
    let stream_host = run_host("grep -a needle | wc -l", Some(stream_data));
    assert_eq!(stream_result.status.code(), stream_host.status.code());
    assert_eq!(stream_result.stdout, stream_host.stdout);
    assert_no_cache_entries(&cache);
    let _ = std::fs::remove_dir_all(&dir);
}
