//! Runtime tests for the data-parallel fused prefix executor.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use pipejoin_ir::{
    InputProfile, ParallelThresholds, PassManager, PipelineIr, StageOp, StageRow, TrMode, TrSpec,
    apply_input_profile,
};
use pipejoin_ops::{CommandRegistry, Emit, OperatorError, Record, build_pipeline};

use crate::input::Input;
use crate::output::OutputWriter;
use crate::parallel::execute_planned_with_spawn_limit;
use crate::{PipelineOutcome, RuntimeError, execute_planned};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

const SMALL: ParallelThresholds = ParallelThresholds {
    prefix_min_bytes: 1,
    sort_min_bytes: 1,
};

fn temp_file(tag: &str, data: &[u8]) -> (PathBuf, PathBuf) {
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("pj-par-{tag}-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mk dir");
    let file = dir.join("input");
    std::fs::write(&file, data).expect("write input");
    (dir, file)
}

fn profile_for(data: &[u8], nul_free: bool) -> InputProfile {
    InputProfile::SingleRegular {
        size_bytes: data.len() as u64,
        nul_free,
    }
}

fn planned_ir(pipeline: &str, profile: &InputProfile) -> PipelineIr {
    let registry = CommandRegistry::new();
    let ir = build_pipeline(pipeline, &registry);
    let lowered = apply_input_profile(ir, profile);
    PassManager::new().run(lowered).expect("passes")
}

fn run_with(
    ir: &PipelineIr,
    profile: &InputProfile,
    file: &std::path::Path,
    jobs: usize,
    spawn_failure: Option<usize>,
) -> (Vec<u8>, PipelineOutcome) {
    let mut input =
        Input::open(&pipejoin_ir::Source::Files(vec![file.to_path_buf()])).expect("open");
    let mut sink = OutputWriter::with_capacity(Vec::new(), 16);
    let outcome = if spawn_failure.is_some() {
        execute_planned_with_spawn_limit(
            ir,
            profile,
            &mut input,
            jobs,
            SMALL,
            &mut sink,
            spawn_failure,
        )
        .expect("execute")
    } else {
        execute_planned(ir, profile, &mut input, jobs, SMALL, &mut sink).expect("execute")
    };
    let bytes = sink.finish().expect("finish");
    (bytes, outcome)
}

fn run_pipeline(pipeline: &str, data: &[u8], jobs: usize) -> (Vec<u8>, PipelineOutcome) {
    let profile = profile_for(data, true);
    let ir = planned_ir(pipeline, &profile);
    let (dir, file) = temp_file("run", data);
    let result = run_with(&ir, &profile, &file, jobs, None);
    let _ = std::fs::remove_dir_all(&dir);
    result
}

fn run_host(pipeline: &str, data: &[u8]) -> (Vec<u8>, i32) {
    let (dir, file) = temp_file("host", data);
    let input = std::fs::File::open(&file).expect("open host input");
    let output = Command::new("/bin/sh")
        .arg("-c")
        .arg(pipeline)
        .stdin(std::process::Stdio::from(input))
        .env("LC_ALL", "C")
        .output()
        .expect("host shell");
    let _ = std::fs::remove_dir_all(&dir);
    (output.stdout, output.status.code().unwrap_or(128))
}

fn assert_parallel_matches(pipeline: &str, data: &[u8]) {
    let (serial_out, serial) = run_pipeline(pipeline, data, 1);
    let (parallel_out, parallel) = run_pipeline(pipeline, data, 4);
    let (host_out, host_status) = run_host(pipeline, data);
    assert_eq!(
        parallel_out, serial_out,
        "serial/parallel mismatch for {pipeline}"
    );
    assert_eq!(parallel.exit_status(), serial.exit_status(), "{pipeline}");
    assert_eq!(
        parallel_out, host_out,
        "host stdout mismatch for {pipeline}"
    );
    assert_eq!(
        parallel.exit_status(),
        host_status,
        "host status for {pipeline}"
    );
    assert!(!serial.used_parallel_prefix, "jobs=1 must be serial");
    assert!(serial.chunks == 0);
    assert!(
        parallel.used_parallel_prefix,
        "expected parallel for {pipeline}"
    );
    assert!(parallel.chunks >= 2);
}

fn sample_lines() -> Vec<u8> {
    let mut data = Vec::new();
    for index in 0..40 {
        data.extend_from_slice(format!("alpha:{index}:x y\n").as_bytes());
        if index % 7 == 0 {
            data.extend_from_slice(b"beta line without colon\n");
        }
        if index % 11 == 0 {
            data.extend_from_slice(b"a very long record ");
            data.extend(std::iter::repeat_n(b'z', 6000));
            data.push(b'\n');
        }
    }
    data
}

#[test]
fn chunk_safe_operators_and_combined_prefixes_match_serial_and_host() {
    let data = sample_lines();
    for pipeline in [
        "grep alpha",
        "grep -a alpha",
        "cut -d: -f1",
        "cut -d: -f2",
        "awk '{print $2}'",
        "tr a-z A-Z",
        "tr -d 0123456789",
        "grep alpha | cut -d: -f2",
        "cut -d: -f1 | tr a-z A-Z",
        "awk '{print $1}' | grep alpha",
        "tr a-z A-Z | grep ALPHA | cut -d: -f3",
    ] {
        assert_parallel_matches(pipeline, &data);
    }
}

#[test]
fn serial_vs_parallel_identity_for_awk_print_and_long_records() {
    let mut data = Vec::new();
    for index in 0..25 {
        data.extend_from_slice(format!("  f1   f2_{index}  f3\tf4\n").as_bytes());
        if index % 5 == 0 {
            data.extend_from_slice(b"long ");
            data.extend(std::iter::repeat_n(b'l', 70_000));
            data.extend_from_slice(b" tail\n");
        }
    }
    assert_parallel_matches("awk '{print $2, $4}'", &data);
    assert_parallel_matches("grep f2 | cut -d' ' -f2", &data);
}

#[test]
fn chunk_boundaries_and_trailing_unterminated_record() {
    let cases: Vec<Vec<u8>> = vec![
        b"a:1\nb:2".to_vec(),
        b"a:1\nb:2\n".to_vec(),
        b"x\ny\nz\nw\nv\nu\n".to_vec(),
        b"single\n".to_vec(),
        b"a:1\n\nb:2\n\n".to_vec(),
    ];
    for data in cases {
        let profile = profile_for(&data, true);
        let ir = planned_ir("cut -d: -f2", &profile);
        let (dir, file) = temp_file("bounds", &data);
        let (out, _) = run_with(&ir, &profile, &file, 4, None);
        let (host_out, _) = run_host("cut -d: -f2", &data);
        assert_eq!(out, host_out, "data {data:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn early_head_stop_cancels_workers_silently() {
    let mut data = Vec::new();
    for index in 0..2000 {
        data.extend_from_slice(format!("a{index}:value\n").as_bytes());
    }
    let pipeline = "grep a | head -n 1";
    let (serial_out, serial) = run_pipeline(pipeline, &data, 1);
    let (parallel_out, parallel) = run_pipeline(pipeline, &data, 4);
    let (host_out, host_status) = run_host(pipeline, &data);
    assert_eq!(parallel_out, b"a0:value\n");
    assert_eq!(parallel_out, serial_out);
    assert_eq!(parallel_out, host_out);
    assert_eq!(parallel.exit_status(), 0);
    assert_eq!(serial.exit_status(), host_status);
    assert!(parallel.used_parallel_prefix);
    assert!(parallel.stopped);
}

struct SlowSink {
    bytes: Vec<u8>,
    records: usize,
}

impl Emit for SlowSink {
    fn emit(&mut self, record: Record<'_>) -> Result<(), OperatorError> {
        self.records += 1;
        self.bytes.extend_from_slice(record.bytes);
        if record.terminated {
            self.bytes.push(b'\n');
        }
        if self.records.is_multiple_of(50) {
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(())
    }
}

#[test]
fn bounded_channels_with_slow_sink_preserve_order() {
    let mut data = Vec::new();
    for index in 0..3000 {
        data.extend_from_slice(format!("k{index:04}:v{index}\n").as_bytes());
    }
    let profile = profile_for(&data, true);
    let ir = planned_ir("cut -d: -f1", &profile);
    let (dir, file) = temp_file("slow", &data);
    let mut input = Input::open(&pipejoin_ir::Source::Files(vec![file])).expect("open");
    let mut sink = SlowSink {
        bytes: Vec::new(),
        records: 0,
    };
    let outcome = execute_planned(&ir, &profile, &mut input, 4, SMALL, &mut sink).expect("execute");
    assert!(outcome.used_parallel_prefix);
    let mut expected = Vec::new();
    for index in 0..3000 {
        expected.extend_from_slice(format!("k{index:04}\n").as_bytes());
    }
    assert_eq!(sink.bytes, expected);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn serial_jq_after_parallel_prefix_preserves_stdout_and_status() {
    let data = b"{\"a\":1}\n{\"a\":2}\n{\"a\":\n{\"a\":4}\n";
    let pipeline = "grep -a a | jq -r '.a'";
    let (serial_out, serial) = run_pipeline(pipeline, data, 1);
    let (parallel_out, parallel) = run_pipeline(pipeline, data, 4);
    let (host_out, host_status) = run_host(pipeline, data);
    assert_eq!(serial_out, b"1\n2\n");
    assert_eq!(parallel_out, serial_out);
    assert_eq!(parallel_out, host_out);
    assert_eq!(parallel.exit_status(), 5);
    assert_eq!(parallel.exit_status(), serial.exit_status());
    assert_eq!(parallel.exit_status(), host_status);
    assert!(parallel.used_parallel_prefix);
    assert_eq!(parallel.stage_statuses, vec![0, 5]);
}

#[test]
fn grep_no_match_status_aggregates_and_last_stage_controls_exit() {
    let no_match: &[u8] = b"one\ntwo\nthree\nfour\nfive\nsix\n";
    let (out, outcome) = run_pipeline("grep zzz", no_match, 4);
    assert_eq!(out, b"");
    assert_eq!(outcome.exit_status(), 1);
    assert_eq!(outcome.stage_statuses, vec![1]);
    assert!(outcome.used_parallel_prefix);
    let (out, outcome) = run_pipeline("grep zzz | wc -l", no_match, 4);
    let (host_out, host_status) = run_host("grep zzz | wc -l", no_match);
    assert_eq!(out, host_out);
    assert_eq!(outcome.exit_status(), host_status);
    assert_eq!(outcome.exit_status(), 0);
    assert_eq!(outcome.stage_statuses, vec![1, 0]);
}

#[test]
fn grep_match_in_last_chunk_sets_zero_status() {
    let mut only_last = Vec::new();
    for index in 0..40 {
        let line = if index == 38 { "match\n" } else { "other\n" };
        only_last.extend_from_slice(line.as_bytes());
    }
    let (out, outcome) = run_pipeline("grep match", &only_last, 4);
    assert_eq!(out, b"match\n");
    assert_eq!(outcome.exit_status(), 0);
    assert_eq!(outcome.stage_statuses, vec![0]);
    assert!(outcome.used_parallel_prefix);
}

#[test]
fn spawn_failure_falls_back_to_serial_with_identical_output() {
    let data = sample_lines();
    let profile = profile_for(&data, true);
    let ir = planned_ir("grep alpha | cut -d: -f2", &profile);
    let (dir, file) = temp_file("spawn", &data);
    let (baseline_out, baseline) = run_with(&ir, &profile, &file, 1, None);
    let (direct_out, direct) = run_with(&ir, &profile, &file, 4, None);
    assert!(direct.used_parallel_prefix);
    assert_eq!(direct_out, baseline_out);
    for fail_after in [Some(0), Some(1)] {
        let (out, outcome) = run_with(&ir, &profile, &file, 4, fail_after);
        assert_eq!(out, direct_out);
        assert_eq!(out, baseline_out);
        assert_eq!(outcome.exit_status(), baseline.exit_status());
        assert!(!outcome.used_parallel_prefix);
        assert_eq!(outcome.chunks, 0);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn typed_operator_error_propagates_from_worker() {
    let data = b"a\nb\n";
    let file_dir = temp_file("error", data);
    let tr = StageOp::Map(TrSpec {
        mode: TrMode::Translate,
        set1: b"a".to_vec(),
        set2: Vec::new(),
    });
    let raw = "tr a ''".to_owned();
    let row = StageRow::new(
        1,
        raw.clone(),
        "tr".to_owned(),
        tr.kind().to_owned(),
        tr.properties().tier,
        pipejoin_ir::RowStatus::Supported,
    );
    let ir = PipelineIr {
        source: pipejoin_ir::Source::Stdin,
        items: vec![pipejoin_ir::PlanItem::Stage(pipejoin_ir::Stage {
            raw,
            op: tr,
            origin: 1,
        })],
        rows: vec![row],
        whole_fallback: None,
    };
    let profile = profile_for(data, true);
    let mut input =
        Input::open(&pipejoin_ir::Source::Files(vec![file_dir.1.clone()])).expect("open");
    let mut sink = OutputWriter::with_capacity(Vec::new(), 16);
    let error = execute_planned(&ir, &profile, &mut input, 4, SMALL, &mut sink)
        .expect_err("expected typed error");
    assert!(
        matches!(error, RuntimeError::Operator { stage: 1, .. }),
        "{error:?}"
    );
    let _ = std::fs::remove_dir_all(&file_dir.0);
}

#[test]
fn binary_input_runs_serially_even_with_parallel_jobs() {
    let data = b"a\0b\nc\0d\n";
    let profile = profile_for(data, false);
    let ir = planned_ir("grep -a a", &profile);
    let (dir, file) = temp_file("binary", data);
    let (out, outcome) = run_with(&ir, &profile, &file, 4, None);
    assert_eq!(out, b"a\0b\n");
    assert_eq!(outcome.exit_status(), 0);
    assert!(!outcome.used_parallel_prefix);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn first_stage_sort_with_empty_prefix_is_serial_until_parallel_sort() {
    let data = b"b\na\nc\nd\ne\nf\n";
    let (out, outcome) = run_pipeline("sort", data, 4);
    let (host_out, host_status) = run_host("sort", data);
    assert_eq!(out, host_out);
    assert_eq!(outcome.exit_status(), host_status);
    assert!(!outcome.used_parallel_prefix);
}
