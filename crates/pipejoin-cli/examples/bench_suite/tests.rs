//! End-to-end negative tests using a fake `pj` script and data invariants.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::model::{CASES_COLUMNS, META_KEYS, PLANS_COLUMNS, parse_results, render_meta};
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
        "generated-log".to_owned(),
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
