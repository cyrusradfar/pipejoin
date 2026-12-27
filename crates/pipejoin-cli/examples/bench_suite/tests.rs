//! End-to-end negative tests using a fake `pj` script and data invariants.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::model::{
    CASES_COLUMNS, META_KEYS, PLANS_COLUMNS, parse_meta, parse_results, render_meta,
};
use crate::runner::{SuiteConfig, run_suite};
use crate::tsv::{Table, render_table};

static NEXT_ROOT: AtomicUsize = AtomicUsize::new(0);

struct TempRoot {
    path: PathBuf,
}

impl TempRoot {
    fn new(label: &str) -> Result<Self, String> {
        let id = NEXT_ROOT.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "pj-bench-suite-{}-{label}-{id}",
            std::process::id()
        ));
        if path.exists() {
            let _ = fs::remove_dir_all(&path);
        }
        fs::create_dir_all(path.join("benchmarks"))
            .map_err(|error| format!("create temp root: {error}"))?;
        Ok(Self { path })
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

const FAKE_PJ: &str = r#"#!/bin/sh
mode=${FAKE_MODE:-pass}
if [ "$1" = "--version" ]; then
  echo "pj fake 0.0"
  exit 0
fi
is_explain=0
pipeline=""
prev=""
for arg in "$@"; do
  if [ "$arg" = "--explain" ]; then is_explain=1; fi
  pipeline=$arg
done
if [ "$is_explain" = "1" ]; then
  case "$mode" in
    explain_drift)
      printf 'Summary:\n  Tier 1 stages: 0\n  Tier 2 stages: 0\n  Opaque runs: 0\n  Fallback boundaries: 0\nParallel: serial (reason=small input)\n'
      exit 0
      ;;
    silent_fallback)
      printf 'Summary:\n  Tier 1 stages: 0\n  Tier 2 stages: 0\n  Opaque runs: 1\n  Fallback boundaries: 2\nParallel: serial (reason=fallback present)\n'
      exit 0
      ;;
    whole_fallback)
      printf 'Whole-pipeline fallback\nParallel: serial (reason=fallback present)\n'
      exit 0
      ;;
  esac
  reason="small input"
  for arg in "$@"; do
    if [ "$prev" = "--jobs" ] && [ "$arg" = "1" ]; then reason="jobs=1"; fi
    prev=$arg
  done
  printf 'Summary:\n  Tier 1 stages: 1\n  Tier 2 stages: 0\n  Opaque runs: 0\n  Fallback boundaries: 0\nParallel: serial (reason=%s)\n' "$reason"
  exit 0
fi
if [ "$mode" = "stdout_mismatch" ]; then
  tmp=$(mktemp)
  /bin/sh -c "$pipeline" > "$tmp"
  status=$?
  printf 'X'
  tail -c +2 "$tmp"
  rm -f "$tmp"
  exit $status
fi
if [ "$mode" = "exit_mismatch" ]; then
  /bin/sh -c "$pipeline"
  status=$?
  if [ "$status" -eq 0 ]; then exit 7; fi
  exit $status
fi
exec /bin/sh -c "$pipeline"
"#;

struct FakePlan<'a> {
    pipeline: &'a str,
    case_class: &'a str,
    mode: &'a str,
    corpus: &'a str,
    whole: bool,
    tier1: u32,
    opacity: u32,
    boundaries: u32,
    serial_jobs1: &'a str,
    serial_other: &'a str,
}

fn write_fake_manifests(root: &Path, plan: &FakePlan<'_>) -> Result<PathBuf, String> {
    let cases_header: Vec<String> = CASES_COLUMNS
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    let env = format!("FAKE_MODE={}", plan.mode);
    let case_row = vec![
        "fake-case".to_owned(),
        "search_extraction".to_owned(),
        plan.corpus.to_owned(),
        "fake pj negative fixture".to_owned(),
        plan.pipeline.to_owned(),
        plan.case_class.to_owned(),
        "xs".to_owned(),
        "none".to_owned(),
        env,
        String::new(),
    ];
    let cases = render_table(&cases_header, &[case_row]);
    fs::write(root.join("benchmarks/cases.tsv"), cases)
        .map_err(|error| format!("write cases: {error}"))?;

    let plans_header: Vec<String> = PLANS_COLUMNS
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    let mut plan_rows = Vec::new();
    let arms = [
        ("pj_serial", plan.serial_jobs1),
        ("pj_j4", plan.serial_other),
        ("pj_default", plan.serial_other),
    ];
    for (arm, reason) in arms {
        let serial_reason = if plan.whole {
            "fallback present".to_owned()
        } else {
            reason.to_owned()
        };
        let parallel = if plan.whole { "serial" } else { "serial" };
        plan_rows.push(vec![
            "fake-case".to_owned(),
            "xs".to_owned(),
            arm.to_owned(),
            if plan.whole {
                "none".to_owned()
            } else {
                "Tier 1".to_owned()
            },
            if plan.whole {
                "0".to_owned()
            } else {
                plan.tier1.to_string()
            },
            "0".to_owned(),
            if plan.whole {
                "0".to_owned()
            } else {
                plan.opacity.to_string()
            },
            if plan.whole {
                "0".to_owned()
            } else {
                plan.boundaries.to_string()
            },
            parallel.to_owned(),
            serial_reason,
            if plan.whole { "1" } else { "0" }.to_owned(),
            String::new(),
            "explain".to_owned(),
            "2026-12-27".to_owned(),
            String::new(),
        ]);
    }
    let plans = render_table(&plans_header, &plan_rows);
    fs::write(root.join("benchmarks/plans.tsv"), plans)
        .map_err(|error| format!("write plans: {error}"))?;

    let script = root.join("fake_pj");
    fs::write(&script, FAKE_PJ).map_err(|error| format!("write fake pj: {error}"))?;
    let mut permissions = fs::metadata(&script)
        .map_err(|error| format!("stat fake pj: {error}"))?
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&script, permissions).map_err(|error| format!("chmod fake pj: {error}"))?;
    Ok(script)
}

fn config_for(temp: &TempRoot, script: PathBuf) -> SuiteConfig {
    SuiteConfig {
        root: temp.path().to_path_buf(),
        pj: script,
        out_dir: Some(temp.path().join("out")),
        smoke: true,
        segment: None,
        case_filter: None,
        runs: None,
        warmup: None,
    }
}

fn pass_plan<'a>(pipeline: &'a str, case_class: &'a str, mode: &'a str) -> FakePlan<'a> {
    FakePlan {
        pipeline,
        case_class,
        mode,
        corpus: "generated-log",
        whole: false,
        tier1: 1,
        opacity: 0,
        boundaries: 0,
        serial_jobs1: "jobs=1",
        serial_other: "small input",
    }
}

#[test]
fn fake_pj_pass_through_succeeds() {
    let temp = match TempRoot::new("pass") {
        Ok(temp) => temp,
        Err(error) => panic!("temp root: {error}"),
    };
    let plan = pass_plan("cat {file} | wc -l", "self_test", "pass");
    let script = match write_fake_manifests(temp.path(), &plan) {
        Ok(script) => script,
        Err(error) => panic!("manifests: {error}"),
    };
    let config = config_for(&temp, script);
    if let Err(error) = run_suite(&config) {
        panic!("expected pass-through success, got: {error}");
    }
    let text = match fs::read_to_string(temp.path().join("out/results.tsv")) {
        Ok(text) => text,
        Err(error) => panic!("read results: {error}"),
    };
    let rows = match parse_results(&text) {
        Ok(rows) => rows,
        Err(error) => panic!("parse results: {error}"),
    };
    assert_eq!(rows.len(), 4);
    for row in &rows {
        assert_eq!(row.status, "ok");
        assert_eq!(row.parity_ok, 1);
        assert_eq!(row.outcome, "not_applicable");
        assert_eq!(row.headline_eligible, 0);
        assert_eq!(row.exclusion_reason, "self_test");
    }
}

#[test]
fn one_byte_stdout_mismatch_fails_parity() {
    let temp = match TempRoot::new("stdout-mismatch") {
        Ok(temp) => temp,
        Err(error) => panic!("temp root: {error}"),
    };
    let plan = pass_plan("cat {file} | wc -l", "self_test", "stdout_mismatch");
    let script = match write_fake_manifests(temp.path(), &plan) {
        Ok(script) => script,
        Err(error) => panic!("manifests: {error}"),
    };
    let error = run_suite(&config_for(&temp, script)).err();
    let Some(error) = error else {
        panic!("expected parity failure");
    };
    assert!(error.contains("parity mismatch"), "error: {error}");
}

#[test]
fn exit_code_only_mismatch_fails_parity() {
    let temp = match TempRoot::new("exit-mismatch") {
        Ok(temp) => temp,
        Err(error) => panic!("temp root: {error}"),
    };
    let plan = pass_plan("cat {file} | wc -l", "self_test", "exit_mismatch");
    let script = match write_fake_manifests(temp.path(), &plan) {
        Ok(script) => script,
        Err(error) => panic!("manifests: {error}"),
    };
    let error = run_suite(&config_for(&temp, script)).err();
    let Some(error) = error else {
        panic!("expected parity failure");
    };
    assert!(error.contains("parity mismatch"), "error: {error}");
    assert!(error.contains("shell_exit=0"), "error: {error}");
    assert!(error.contains("arm_exit=7"), "error: {error}");
}

#[test]
fn equal_nonzero_exit_passes_parity() {
    let temp = match TempRoot::new("nonzero") {
        Ok(temp) => temp,
        Err(error) => panic!("temp root: {error}"),
    };
    let plan = pass_plan(
        "cat {file} | grep -F 'NO_MATCH_AT_ALL'",
        "self_test",
        "pass",
    );
    let script = match write_fake_manifests(temp.path(), &plan) {
        Ok(script) => script,
        Err(error) => panic!("manifests: {error}"),
    };
    if let Err(error) = run_suite(&config_for(&temp, script)) {
        panic!("expected equal non-zero exit to pass, got: {error}");
    }
    let text = match fs::read_to_string(temp.path().join("out/results.tsv")) {
        Ok(text) => text,
        Err(error) => panic!("read results: {error}"),
    };
    let rows = match parse_results(&text) {
        Ok(rows) => rows,
        Err(error) => panic!("parse results: {error}"),
    };
    assert!(rows.iter().all(|row| row.exit_code == Some(1)));
    assert!(rows.iter().all(|row| row.parity_ok == 1));
    assert!(rows.iter().all(|row| row.status == "ok"));
}

#[test]
fn silent_fallback_fails_plan_gate() {
    let temp = match TempRoot::new("silent-fallback") {
        Ok(temp) => temp,
        Err(error) => panic!("temp root: {error}"),
    };
    let plan = pass_plan("cat {file} | wc -l", "self_test", "silent_fallback");
    let script = match write_fake_manifests(temp.path(), &plan) {
        Ok(script) => script,
        Err(error) => panic!("manifests: {error}"),
    };
    let error = run_suite(&config_for(&temp, script)).err();
    let Some(error) = error else {
        panic!("expected plan gate failure");
    };
    assert!(error.contains("plan gate mismatch"), "error: {error}");
}

#[test]
fn explain_drift_fails_plan_gate() {
    let temp = match TempRoot::new("explain-drift") {
        Ok(temp) => temp,
        Err(error) => panic!("temp root: {error}"),
    };
    let plan = pass_plan("cat {file} | wc -l", "self_test", "explain_drift");
    let script = match write_fake_manifests(temp.path(), &plan) {
        Ok(script) => script,
        Err(error) => panic!("manifests: {error}"),
    };
    let error = run_suite(&config_for(&temp, script)).err();
    let Some(error) = error else {
        panic!("expected plan gate failure");
    };
    assert!(error.contains("plan gate mismatch"), "error: {error}");
    assert!(error.contains("tier1_stages"), "error: {error}");
}

const CACHE_PJ: &str = r#"#!/bin/sh
if [ "$1" = "--version" ]; then
  echo "pj fake 0.0"
  exit 0
fi
is_explain=0
pipeline=""
prev=""
for arg in "$@"; do
  if [ "$arg" = "--explain" ]; then is_explain=1; fi
  pipeline=$arg
done
if [ "$is_explain" = "1" ]; then
  reason="small input"
  prev=""
  for arg in "$@"; do
    if [ "$prev" = "--jobs" ] && [ "$arg" = "1" ]; then reason="jobs=1"; fi
    prev=$arg
  done
  printf 'Summary:\n  Tier 1 stages: 0\n  Tier 2 stages: 1\n  Opaque runs: 0\n  Fallback boundaries: 0\nParallel: serial (reason=%s)\n' "$reason"
  exit 0
fi
if [ -f "$PIPEJOIN_CACHE_DIR/cache.marker" ]; then state="present"; else state="empty"; fi
printf '%s\t%s\n' "$PIPEJOIN_CACHE_DIR" "$state" >> "$CACHE_LOG"
: > "$PIPEJOIN_CACHE_DIR/cache.marker"
exec /bin/sh -c "$pipeline"
"#;

fn write_cache_manifests(root: &Path, log_path: &Path) -> Result<PathBuf, String> {
    let cases_header: Vec<String> = CASES_COLUMNS
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    let env = format!("CACHE_LOG={}", log_path.display());
    let case_row = vec![
        "cache-case".to_owned(),
        "analysis_aggregation".to_owned(),
        "generated-log".to_owned(),
        "fake jit cache fixture".to_owned(),
        "cat {file} | awk '{s += $2} END {print s}'".to_owned(),
        "self_test".to_owned(),
        "xs".to_owned(),
        "warm,cold".to_owned(),
        env,
        String::new(),
    ];
    let cases = render_table(&cases_header, &[case_row]);
    fs::write(root.join("benchmarks/cases.tsv"), cases)
        .map_err(|error| format!("write cases: {error}"))?;
    let plans_header: Vec<String> = PLANS_COLUMNS
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    let mut plan_rows = Vec::new();
    for (arm, reason) in [
        ("pj_serial", "jobs=1"),
        ("pj_j4", "small input"),
        ("pj_default", "small input"),
    ] {
        plan_rows.push(vec![
            "cache-case".to_owned(),
            "xs".to_owned(),
            arm.to_owned(),
            "Tier 2".to_owned(),
            "0".to_owned(),
            "1".to_owned(),
            "0".to_owned(),
            "0".to_owned(),
            "serial".to_owned(),
            reason.to_owned(),
            "0".to_owned(),
            String::new(),
            "explain".to_owned(),
            "2026-12-27".to_owned(),
            String::new(),
        ]);
    }
    let plans = render_table(&plans_header, &plan_rows);
    fs::write(root.join("benchmarks/plans.tsv"), plans)
        .map_err(|error| format!("write plans: {error}"))?;
    let script = root.join("cache_pj");
    fs::write(&script, CACHE_PJ).map_err(|error| format!("write cache pj: {error}"))?;
    let mut permissions = fs::metadata(&script)
        .map_err(|error| format!("stat cache pj: {error}"))?
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&script, permissions)
        .map_err(|error| format!("chmod cache pj: {error}"))?;
    Ok(script)
}

#[test]
fn warm_and_cold_cache_modes_behave_separately() {
    let temp = match TempRoot::new("cache-modes") {
        Ok(temp) => temp,
        Err(error) => panic!("temp root: {error}"),
    };
    let log_path = temp.path().join("cache.log");
    let script = match write_cache_manifests(temp.path(), &log_path) {
        Ok(script) => script,
        Err(error) => panic!("manifests: {error}"),
    };
    let config = SuiteConfig {
        root: temp.path().to_path_buf(),
        pj: script,
        out_dir: Some(temp.path().join("out")),
        smoke: false,
        segment: None,
        case_filter: None,
        runs: Some(2),
        warmup: Some(1),
    };
    if let Err(error) = run_suite(&config) {
        panic!("cache-mode run failed: {error}");
    }
    let log = match fs::read_to_string(&log_path) {
        Ok(log) => log,
        Err(error) => panic!("read cache log: {error}"),
    };
    let states: Vec<&str> = log
        .lines()
        .filter_map(|line| line.split('\t').nth(1))
        .collect();
    // Warm: prepopulate (empty), then 1 warmup round x 3 pj arms + 2 timed
    // rounds x 3 pj arms, all with a populated cache.
    // Cold: no prepopulate, no warmup, fresh empty cache for every timed run.
    assert_eq!(states.len(), 16, "log: {log}");
    assert_eq!(states[0], "empty", "warm prepopulate should start empty");
    assert!(
        states[1..10].iter().all(|state| *state == "present"),
        "warm runs should see a populated cache: {states:?}"
    );
    assert!(
        states[10..].iter().all(|state| *state == "empty"),
        "cold runs should each start with an empty cache: {states:?}"
    );
    let text = match fs::read_to_string(temp.path().join("out/results.tsv")) {
        Ok(text) => text,
        Err(error) => panic!("read results: {error}"),
    };
    let rows = match parse_results(&text) {
        Ok(rows) => rows,
        Err(error) => panic!("parse results: {error}"),
    };
    let modes: std::collections::BTreeSet<&str> =
        rows.iter().map(|row| row.jit_cache_mode.as_str()).collect();
    assert_eq!(modes.into_iter().collect::<Vec<_>>(), vec!["cold", "warm"]);
    let serial_rows: Vec<_> = rows.iter().filter(|row| row.arm == "pj_serial").collect();
    assert_eq!(serial_rows.len(), 2);
    assert!(serial_rows.iter().all(|row| row.status == "ok"));
    assert!(serial_rows.iter().all(|row| row.parity_ok == 1));
    assert!(serial_rows.iter().all(|row| row.plan_tier == "Tier 2"));
    let warm_row = serial_rows.iter().find(|row| row.jit_cache_mode == "warm");
    let cold_row = serial_rows.iter().find(|row| row.jit_cache_mode == "cold");
    assert!(warm_row.is_some() && cold_row.is_some());
}

fn write_locale_skip_manifests(root: &Path) -> Result<PathBuf, String> {
    let cases_header: Vec<String> = CASES_COLUMNS
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    let case_row = vec![
        "locale-skip-case".to_owned(),
        "fallback".to_owned(),
        "generated-log".to_owned(),
        "skipped locale fixture".to_owned(),
        "cat {file} | wc -l".to_owned(),
        "fallback".to_owned(),
        "xs".to_owned(),
        "none".to_owned(),
        "FAKE_MODE=pass;LC_ALL=xx_YY.UTF-8".to_owned(),
        String::new(),
    ];
    let cases = render_table(&cases_header, &[case_row]);
    fs::write(root.join("benchmarks/cases.tsv"), cases)
        .map_err(|error| format!("write cases: {error}"))?;
    let plans_header: Vec<String> = PLANS_COLUMNS
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    let plans = render_table(&plans_header, &[]);
    fs::write(root.join("benchmarks/plans.tsv"), plans)
        .map_err(|error| format!("write plans: {error}"))?;
    let script = root.join("fake_pj");
    fs::write(&script, FAKE_PJ).map_err(|error| format!("write fake pj: {error}"))?;
    let mut permissions = fs::metadata(&script)
        .map_err(|error| format!("stat fake pj: {error}"))?
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&script, permissions).map_err(|error| format!("chmod fake pj: {error}"))?;
    Ok(script)
}

#[test]
fn unavailable_locale_rows_are_explicitly_skipped() {
    let temp = match TempRoot::new("locale-skip") {
        Ok(temp) => temp,
        Err(error) => panic!("temp root: {error}"),
    };
    let script = match write_locale_skip_manifests(temp.path()) {
        Ok(script) => script,
        Err(error) => panic!("manifests: {error}"),
    };
    let config = SuiteConfig {
        root: temp.path().to_path_buf(),
        pj: script,
        out_dir: Some(temp.path().join("out")),
        smoke: true,
        segment: None,
        case_filter: None,
        runs: None,
        warmup: None,
    };
    if let Err(error) = run_suite(&config) {
        panic!("expected skipped locale suite to succeed, got: {error}");
    }
    let text = match fs::read_to_string(temp.path().join("out/results.tsv")) {
        Ok(text) => text,
        Err(error) => panic!("read results: {error}"),
    };
    let rows = match parse_results(&text) {
        Ok(rows) => rows,
        Err(error) => panic!("parse results: {error}"),
    };
    assert_eq!(rows.len(), 4);
    for row in &rows {
        assert_eq!(row.status, "skipped");
        assert_eq!(row.skip_reason, "required locale unavailable: xx_YY.UTF-8");
        assert_eq!(row.outcome, "not_applicable");
        assert_eq!(row.headline_eligible, 0);
        assert_eq!(row.exclusion_reason, "skipped");
        assert_eq!(row.n_runs, 0);
        assert!(row.wall_ms_median.is_none());
        assert!(row.shell_wall_ms_median.is_none());
        assert!(row.wall_ratio_median.is_none());
        assert!(row.output_bytes.is_none());
        assert!(row.exit_code.is_none());
        assert_eq!(row.parity_ok, 0);
    }
    let samples = match fs::read_to_string(temp.path().join("out/samples.tsv")) {
        Ok(text) => text,
        Err(error) => panic!("read samples: {error}"),
    };
    assert_eq!(
        samples.lines().count(),
        1,
        "skipped rows must have no samples"
    );
}

#[test]
fn meta_contains_all_canonical_keys_and_required_fields() {
    let temp = match TempRoot::new("meta-complete") {
        Ok(temp) => temp,
        Err(error) => panic!("temp root: {error}"),
    };
    let plan = pass_plan("cat {file} | wc -l", "self_test", "pass");
    let script = match write_fake_manifests(temp.path(), &plan) {
        Ok(script) => script,
        Err(error) => panic!("manifests: {error}"),
    };
    if let Err(error) = run_suite(&config_for(&temp, script)) {
        panic!("run failed: {error}");
    }
    let text = match fs::read_to_string(temp.path().join("out/meta.tsv")) {
        Ok(text) => text,
        Err(error) => panic!("read meta: {error}"),
    };
    let meta = match parse_meta(&text) {
        Ok(meta) => meta,
        Err(error) => panic!("parse meta: {error}"),
    };
    assert_eq!(meta.get_u32("schema_version"), Ok(1));
    assert_eq!(meta.get_u32("runs"), Ok(1));
    assert_eq!(meta.get_u32("warmups"), Ok(0));
    assert_eq!(meta.get_u32("min_claim_runs"), Ok(5));
    for key in META_KEYS {
        assert!(meta.require(key).is_ok(), "missing meta key {key}");
    }
    let non_empty = [
        "run_id",
        "host_id",
        "host_label",
        "is_primary_host",
        "run_kind",
        "os",
        "kernel",
        "arch",
        "platform",
        "emulated",
        "cpu_model",
        "logical_cpus",
        "tool_paths",
        "tool_versions",
        "path_env",
        "shell_path",
        "shell_version",
        "pj_version",
        "pj_sha256",
        "bench_suite_sha256",
        "git_commit",
        "git_dirty",
        "manifest_sha256",
        "bootstrap_seed",
        "slice_targets",
        "max_load",
        "host_headline_eligible",
        "started_utc",
        "finished_utc",
    ];
    for key in non_empty {
        assert!(!meta.get(key).is_empty(), "empty meta key {key}");
    }
    assert!(meta.get("started_utc").ends_with('Z'));
    assert!(meta.get("finished_utc").ends_with('Z'));
    assert_eq!(
        meta.get("slice_targets"),
        "xs=16384;s=1048576;m=16777216;l=67108864"
    );
}

#[test]
fn deliberate_plan_edit_fails_gate() {
    let temp = match TempRoot::new("plan-edit") {
        Ok(temp) => temp,
        Err(error) => panic!("temp root: {error}"),
    };
    // Fake explain reports 1 Tier 1 stage; the edited manifest expects 2.
    let mut plan = pass_plan("cat {file} | wc -l", "self_test", "pass");
    plan.tier1 = 2;
    let script = match write_fake_manifests(temp.path(), &plan) {
        Ok(script) => script,
        Err(error) => panic!("manifests: {error}"),
    };
    let error = run_suite(&config_for(&temp, script)).err();
    let Some(error) = error else {
        panic!("expected plan gate failure after plan edit");
    };
    assert!(error.contains("plan gate mismatch"), "error: {error}");
    assert!(
        error.contains("tier1_stages expected=2 observed=1"),
        "error: {error}"
    );
}

#[test]
fn whole_fallback_explain_passes_without_summary_counters() {
    let temp = match TempRoot::new("whole-fallback") {
        Ok(temp) => temp,
        Err(error) => panic!("temp root: {error}"),
    };
    let plan = FakePlan {
        pipeline: "cat {file} && echo done",
        case_class: "self_test",
        mode: "whole_fallback",
        corpus: "generated-log",
        whole: true,
        tier1: 0,
        opacity: 0,
        boundaries: 0,
        serial_jobs1: "fallback present",
        serial_other: "fallback present",
    };
    let script = match write_fake_manifests(temp.path(), &plan) {
        Ok(script) => script,
        Err(error) => panic!("manifests: {error}"),
    };
    if let Err(error) = run_suite(&config_for(&temp, script)) {
        panic!("expected whole-fallback plan to pass, got: {error}");
    }
    let text = match fs::read_to_string(temp.path().join("out/results.tsv")) {
        Ok(text) => text,
        Err(error) => panic!("read results: {error}"),
    };
    let rows = match parse_results(&text) {
        Ok(rows) => rows,
        Err(error) => panic!("parse results: {error}"),
    };
    let pj_rows: Vec<_> = rows.iter().filter(|row| row.arm != "shell").collect();
    assert_eq!(pj_rows.len(), 3);
    assert!(pj_rows.iter().all(|row| row.plan_tier == "none"));
    assert!(pj_rows.iter().all(|row| row.plan_opaque.is_none()));
    assert!(pj_rows.iter().all(|row| row.plan_boundaries.is_none()));
}

const CORPORA_HEADER: &str = "id\turl\trevision_or_etag\tarchive_sha256\tarchive_bytes\tpayload\tmember\textract_rule\tsample_bytes\tsample_sha256\tlicense\tattribution\tnotes";

fn write_corpus_fixture(
    root: &Path,
    corpus_id: &str,
    sample: &[u8],
    write_sample: bool,
) -> Result<(u64, String), String> {
    let sha = crate::common::sha256_hex(sample);
    let bytes = u64::try_from(sample.len()).unwrap_or(0);
    let manifest = format!(
        "{CORPORA_HEADER}\n{corpus_id}\tfile://x\trev\t-\t-\tpayload\t-\traw:full\t{bytes}\t{sha}\ttest\ttest\tfixture\n"
    );
    fs::write(root.join("benchmarks/corpora.tsv"), manifest)
        .map_err(|error| format!("write corpora: {error}"))?;
    if write_sample {
        let dir = root.join("target/bench-suite/corpora").join(corpus_id);
        fs::create_dir_all(&dir).map_err(|error| format!("create corpus dir: {error}"))?;
        fs::write(dir.join("sample"), sample).map_err(|error| format!("write sample: {error}"))?;
    }
    Ok((bytes, sha))
}

fn non_smoke_config(temp: &TempRoot, script: PathBuf) -> SuiteConfig {
    SuiteConfig {
        root: temp.path().to_path_buf(),
        pj: script,
        out_dir: Some(temp.path().join("out")),
        smoke: false,
        segment: None,
        case_filter: None,
        runs: Some(1),
        warmup: Some(0),
    }
}

#[test]
fn corpus_slice_is_verified_and_materialized() {
    let temp = match TempRoot::new("slice-ok") {
        Ok(temp) => temp,
        Err(error) => panic!("temp root: {error}"),
    };
    let sample = b"alpha beta\ngamma\n";
    let (bytes, sha) = match write_corpus_fixture(temp.path(), "corpus-x", sample, true) {
        Ok(values) => values,
        Err(error) => panic!("corpus fixture: {error}"),
    };
    let plan = FakePlan {
        pipeline: "cat {file} | wc -l",
        case_class: "self_test",
        mode: "pass",
        corpus: "corpus-x",
        whole: false,
        tier1: 1,
        opacity: 0,
        boundaries: 0,
        serial_jobs1: "jobs=1",
        serial_other: "small input",
    };
    let script = match write_fake_manifests(temp.path(), &plan) {
        Ok(script) => script,
        Err(error) => panic!("manifests: {error}"),
    };
    if let Err(error) = run_suite(&non_smoke_config(&temp, script)) {
        panic!("expected sliced corpus run to succeed, got: {error}");
    }
    let text = match fs::read_to_string(temp.path().join("out/results.tsv")) {
        Ok(text) => text,
        Err(error) => panic!("read results: {error}"),
    };
    let rows = match parse_results(&text) {
        Ok(rows) => rows,
        Err(error) => panic!("parse results: {error}"),
    };
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|row| row.slice_bytes == bytes));
    assert!(rows.iter().all(|row| row.slice_sha256 == sha));
    assert!(rows.iter().all(|row| row.status == "ok"));
    assert!(rows.iter().all(|row| row.parity_ok == 1));
    assert!(rows.iter().all(|row| row.exit_code == Some(0)));
}

#[test]
fn missing_corpus_sample_fails_closed() {
    let temp = match TempRoot::new("slice-missing") {
        Ok(temp) => temp,
        Err(error) => panic!("temp root: {error}"),
    };
    if let Err(error) = write_corpus_fixture(temp.path(), "corpus-x", b"alpha\n", false) {
        panic!("corpus fixture: {error}");
    }
    let plan = FakePlan {
        pipeline: "cat {file} | wc -l",
        case_class: "self_test",
        mode: "pass",
        corpus: "corpus-x",
        whole: false,
        tier1: 1,
        opacity: 0,
        boundaries: 0,
        serial_jobs1: "jobs=1",
        serial_other: "small input",
    };
    let script = match write_fake_manifests(temp.path(), &plan) {
        Ok(script) => script,
        Err(error) => panic!("manifests: {error}"),
    };
    let error = run_suite(&non_smoke_config(&temp, script)).err();
    let Some(error) = error else {
        panic!("expected missing sample failure");
    };
    assert!(error.contains("sample missing"), "error: {error}");
}

#[test]
fn corrupt_corpus_sample_fails_closed() {
    let temp = match TempRoot::new("slice-corrupt") {
        Ok(temp) => temp,
        Err(error) => panic!("temp root: {error}"),
    };
    let sample = b"alpha beta\ngamma\n";
    if let Err(error) = write_corpus_fixture(temp.path(), "corpus-x", sample, false) {
        panic!("corpus fixture: {error}");
    }
    let dir = temp.path().join("target/bench-suite/corpora/corpus-x");
    if let Err(error) = fs::create_dir_all(&dir) {
        panic!("create dir: {error}");
    }
    // Same byte length, different bytes -> checksum mismatch before timing.
    let corrupt = vec![b'x'; sample.len()];
    if let Err(error) = fs::write(dir.join("sample"), corrupt) {
        panic!("write corrupt sample: {error}");
    }
    let plan = FakePlan {
        pipeline: "cat {file} | wc -l",
        case_class: "self_test",
        mode: "pass",
        corpus: "corpus-x",
        whole: false,
        tier1: 1,
        opacity: 0,
        boundaries: 0,
        serial_jobs1: "jobs=1",
        serial_other: "small input",
    };
    let script = match write_fake_manifests(temp.path(), &plan) {
        Ok(script) => script,
        Err(error) => panic!("manifests: {error}"),
    };
    let error = run_suite(&non_smoke_config(&temp, script)).err();
    let Some(error) = error else {
        panic!("expected corrupt sample failure");
    };
    assert!(error.contains("checksum mismatch"), "error: {error}");
}

#[test]
fn meta_round_trip_matches_canonical_keys() {
    let mut meta = crate::model::Meta::new();
    for key in META_KEYS.iter().filter(|key| **key != "schema_version") {
        meta.set(key, "0");
    }
    meta.set("run_id", "smoke");
    let text = render_meta(&meta);
    let table = match Table::parse(&text) {
        Ok(table) => table,
        Err(error) => panic!("parse meta: {error}"),
    };
    assert_eq!(table.rows.len(), META_KEYS.len());
    assert!(
        table
            .headers
            .iter()
            .zip(["key", "value"])
            .all(|(a, b)| a == b)
    );
}
