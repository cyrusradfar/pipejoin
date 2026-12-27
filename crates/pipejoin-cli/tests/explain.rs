//! Integration tests for the `pj --explain` binary path.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

fn temp_dir(tag: &str) -> PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("pj-explain-{tag}-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mk dir");
    dir
}

fn run_explain(pipeline: &str, cache_dir: &std::path::Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_pj"))
        .arg("--explain")
        .arg(pipeline)
        .env("PIPEJOIN_CACHE_DIR", cache_dir)
        .stdin(Stdio::null())
        .output()
        .expect("run pj")
}

fn assert_no_cache_entries(cache_dir: &std::path::Path) {
    let entries: Vec<_> = std::fs::read_dir(cache_dir)
        .expect("read cache dir")
        .collect();
    assert!(entries.is_empty(), "cache dir must stay untouched");
}

#[test]
fn explain_regular_file_all_fused_has_no_side_effects() {
    let dir = temp_dir("fused");
    let data = dir.join("data.txt");
    std::fs::write(&data, b"foo:1\nbar:2\n").expect("write data");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache dir");
    let pipeline = format!("cat {} | grep foo | cut -d: -f1", data.display());
    let output = run_explain(&pipeline, &cache);
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8(output.stdout).expect("utf8 explain");
    assert!(text.contains("Stage 2: supported | grep foo | op=grep | Tier 1 | group=1\n"));
    assert!(text.contains("  Supported stages: 2\n"));
    assert!(text.contains("  Fallback boundaries: 0\n"));
    assert!(text.contains("  Processes spawned by Pipejoin: 1\n"));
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
    let output = run_explain(&pipeline, &cache);
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8(output.stdout).expect("utf8 explain");
    assert!(text.contains("fallback=profile fallback"));
    assert!(text.contains("  Supported stages: 1\n"));
    assert!(text.contains("  Opaque runs: 1\n"));
    assert!(text.contains("  Fallback boundaries: 2\n"));
    assert!(text.contains("  Processes spawned by Pipejoin: 2\n"));
    assert_no_cache_entries(&cache);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn explain_missing_file_streamed_profile_and_whole_fallback() {
    let dir = temp_dir("missing");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache dir");
    let missing = dir.join("does-not-exist");
    let pipeline = format!("cat {} | grep x", missing.display());
    let output = run_explain(&pipeline, &cache);
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8(output.stdout).expect("utf8 explain");
    assert!(text.contains("fallback=profile fallback"));
    let whole = run_explain("cat a && grep b", &cache);
    assert_eq!(whole.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(whole.stdout).expect("utf8"),
        "Pipeline: cat a && grep b\nWhole-pipeline fallback\n"
    );
    assert_no_cache_entries(&cache);
    let _ = std::fs::remove_dir_all(&dir);
}
