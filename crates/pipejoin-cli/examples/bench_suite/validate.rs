//! Shared validation and claim derivation for benchmark result data.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::constants::{
    ARMS, CACHE_MODES, CASE_CLASSES, EVIDENCE_CLASSES, EXCLUSION_REASONS, MIN_CLAIM_RUNS, OUTCOMES,
    SCHEMA_VERSION, SEGMENTS, STATUSES,
};
use crate::model::{Meta, ResultRow, SampleRow, parse_meta, parse_results, parse_samples};

/// Inputs to the single claim-derivation function.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct ClaimInput<'a> {
    pub case_class: &'a str,
    pub arm: &'a str,
    pub status: &'a str,
    pub evidence_class: &'a str,
    pub n_runs: u32,
    pub min_claim_runs: u32,
    pub wall_ratio_blank: bool,
    pub wall_ci_low: Option<f64>,
    pub wall_ci_high: Option<f64>,
    pub host_emulated: bool,
    pub git_dirty: bool,
    pub noisy: bool,
}

/// Derived claim fields stored on a result row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ClaimVerdict {
    pub outcome: String,
    pub headline_eligible: u8,
    pub exclusion_reason: String,
}

fn excluded(reason: &str) -> ClaimVerdict {
    ClaimVerdict {
        outcome: "not_applicable".to_owned(),
        headline_eligible: 0,
        exclusion_reason: reason.to_owned(),
    }
}

fn validate_claim_enums(input: &ClaimInput<'_>) -> Result<(), String> {
    let checks = [
        ("case_class", input.case_class, &CASE_CLASSES[..]),
        ("arm", input.arm, &ARMS[..]),
        ("status", input.status, &STATUSES[..]),
        (
            "evidence_class",
            input.evidence_class,
            &EVIDENCE_CLASSES[..],
        ),
    ];
    for (label, value, allowed) in checks {
        if !allowed.contains(&value) {
            return Err(format!("unknown {label}: {value:?}"));
        }
    }
    Ok(())
}

fn non_claim_reason(input: &ClaimInput<'_>) -> Option<&'static str> {
    if input.status == "skipped" {
        return Some("skipped");
    }
    if input.status == "failed" {
        return Some("failed");
    }
    if input.case_class == "fallback" {
        return Some("fallback");
    }
    if input.case_class == "self_test" {
        return Some("self_test");
    }
    if input.host_emulated {
        return Some("emulated_platform");
    }
    if input.noisy {
        return Some("noisy_run");
    }
    if input.git_dirty {
        return Some("dirty_source");
    }
    if input.evidence_class != "measured" {
        return Some("modeled");
    }
    None
}

fn ratio_outcome(low: f64, high: f64, n_runs: u32, min_claim_runs: u32) -> &'static str {
    if n_runs < min_claim_runs {
        "inconclusive"
    } else if low > 1.0 {
        "faster"
    } else if high < 1.0 {
        "regression"
    } else {
        "inconclusive"
    }
}

/// Derive `headline_eligible`, `exclusion_reason`, and `outcome` from one
/// shared rule set (design §3.1).
pub(crate) fn evaluate_claim(input: &ClaimInput<'_>) -> Result<ClaimVerdict, String> {
    validate_claim_enums(input)?;
    if let Some(reason) = non_claim_reason(input) {
        return Ok(excluded(reason));
    }
    if input.wall_ratio_blank {
        return Ok(excluded("zero_baseline"));
    }
    if input.arm == "shell" {
        return Ok(ClaimVerdict {
            outcome: "baseline".to_owned(),
            headline_eligible: 1,
            exclusion_reason: String::new(),
        });
    }
    let (Some(low), Some(high)) = (input.wall_ci_low, input.wall_ci_high) else {
        return Err(format!(
            "headline-eligible row is missing wall ratio CI (case_class={})",
            input.case_class
        ));
    };
    if !low.is_finite() || !high.is_finite() {
        return Err("non-finite wall ratio CI".to_owned());
    }
    if low > high {
        return Err(format!("reversed wall ratio CI: low={low} high={high}"));
    }
    let outcome = ratio_outcome(low, high, input.n_runs, input.min_claim_runs);
    Ok(ClaimVerdict {
        outcome: outcome.to_owned(),
        headline_eligible: 1,
        exclusion_reason: String::new(),
    })
}

/// Context shared by all rows of one run.
#[derive(Debug, Clone)]
pub(crate) struct ValidationContext {
    pub host_emulated: bool,
    pub git_dirty: bool,
    pub runs: u32,
    pub min_claim_runs: u32,
}

impl ValidationContext {
    /// Build validation context from parsed run metadata.
    pub(crate) fn from_meta(meta: &Meta) -> Result<Self, String> {
        if meta.get_u32("schema_version")? != SCHEMA_VERSION {
            return Err(format!(
                "unsupported schema_version: {}",
                meta.get("schema_version")
            ));
        }
        let runs = meta.get_u32("runs")?;
        if runs == 0 {
            return Err("meta runs must be positive".to_owned());
        }
        let min_claim_runs = meta.get_u32("min_claim_runs")?;
        if min_claim_runs != MIN_CLAIM_RUNS {
            return Err(format!(
                "meta min_claim_runs must be {MIN_CLAIM_RUNS}, found {min_claim_runs}"
            ));
        }
        Ok(Self {
            host_emulated: meta.get_flag("emulated")? == 1,
            git_dirty: meta.get_flag("git_dirty")? == 1,
            runs,
            min_claim_runs,
        })
    }
}

/// Parse a semicolon-separated flag list.
pub(crate) fn flag_list(flags: &str) -> Vec<String> {
    flags
        .split(';')
        .map(str::trim)
        .filter(|flag| !flag.is_empty())
        .map(str::to_owned)
        .collect()
}

fn all_metrics_blank(row: &ResultRow) -> bool {
    let floats = [
        row.shell_wall_ms_median,
        row.wall_ms_median,
        row.wall_ms_mad,
        row.wall_ratio_median,
        row.wall_ratio_ci_low,
        row.wall_ratio_ci_high,
        row.shell_cpu_ms_median,
        row.cpu_ms_median,
        row.cpu_ms_mad,
        row.cpu_ratio_median,
        row.cpu_ratio_ci_low,
        row.cpu_ratio_ci_high,
        row.cpu_delta_ms_median,
        row.cpu_delta_ci_low,
        row.cpu_delta_ci_high,
    ];
    floats.iter().all(Option::is_none)
        && row.output_bytes.is_none()
        && row.exit_code.is_none()
        && row.parity_ok == 0
        && row.n_runs == 0
}

fn check_finite_result(row: &ResultRow) -> Result<(), String> {
    let floats = [
        row.shell_wall_ms_median,
        row.wall_ms_median,
        row.wall_ms_mad,
        row.wall_ratio_median,
        row.wall_ratio_ci_low,
        row.wall_ratio_ci_high,
        row.shell_cpu_ms_median,
        row.cpu_ms_median,
        row.cpu_ms_mad,
        row.cpu_ratio_median,
        row.cpu_ratio_ci_low,
        row.cpu_ratio_ci_high,
        row.cpu_delta_ms_median,
        row.cpu_delta_ci_low,
        row.cpu_delta_ci_high,
        row.load_before,
        row.load_after,
    ];
    for value in floats.into_iter().flatten() {
        if !value.is_finite() {
            return Err(format!(
                "non-finite number in result row case={} arm={}",
                row.case_id, row.arm
            ));
        }
    }
    Ok(())
}

fn check_enum(label: &str, value: &str, allowed: &[&str]) -> Result<(), String> {
    if allowed.contains(&value) {
        Ok(())
    } else {
        Err(format!("unknown {label}: {value:?}"))
    }
}

fn check_zero_baseline(
    row: &ResultRow,
    wall_blank: bool,
    cpu_blank: bool,
    flags: &[String],
) -> Result<(), String> {
    let has_flag = |name: &str| flags.iter().any(|flag| flag == name);
    if wall_blank != has_flag("zero_denominator") {
        return Err(format!(
            "wall ratio blank/flag mismatch for case={} arm={}",
            row.case_id, row.arm
        ));
    }
    if cpu_blank != has_flag("zero_cpu_baseline") {
        return Err(format!(
            "cpu ratio blank/flag mismatch for case={} arm={}",
            row.case_id, row.arm
        ));
    }
    if let Some(shell_wall) = row.shell_wall_ms_median {
        if shell_wall <= 0.0 && !wall_blank {
            return Err("zero shell wall median must blank wall ratios".to_owned());
        }
        if shell_wall > 0.0 && wall_blank && row.n_runs > 0 && row.arm != "shell" {
            // A zero arm denominator may also blank wall ratios.
            let flag = has_flag("zero_denominator");
            if !flag {
                return Err("blank wall ratio without zero_denominator flag".to_owned());
            }
        }
    }
    if let Some(shell_cpu) = row.shell_cpu_ms_median {
        if shell_cpu <= 0.0 && !cpu_blank {
            return Err("zero shell CPU median must blank CPU ratios".to_owned());
        }
        if shell_cpu > 0.0 && cpu_blank && row.n_runs > 0 && row.arm != "shell" {
            let flag = has_flag("zero_cpu_baseline");
            if !flag {
                return Err("blank CPU ratio without zero_cpu_baseline flag".to_owned());
            }
        }
    }
    Ok(())
}

fn check_ok_fields(row: &ResultRow, flags: &[String]) -> Result<(bool, bool), String> {
    if row.parity_ok != 1 {
        return Err(format!(
            "status=ok requires parity_ok=1 for case={} arm={}",
            row.case_id, row.arm
        ));
    }
    if row.n_runs == 0 || row.output_bytes.is_none() || row.exit_code.is_none() {
        return Err(format!(
            "status=ok is missing run fields for case={} arm={}",
            row.case_id, row.arm
        ));
    }
    let core_present = row.shell_wall_ms_median.is_some()
        && row.wall_ms_median.is_some()
        && row.wall_ms_mad.is_some()
        && row.shell_cpu_ms_median.is_some()
        && row.cpu_ms_median.is_some()
        && row.cpu_ms_mad.is_some();
    if !core_present {
        return Err(format!(
            "status=ok is missing median metrics for case={} arm={}",
            row.case_id, row.arm
        ));
    }
    let wall_blank = row.wall_ratio_median.is_none()
        || row.wall_ratio_ci_low.is_none()
        || row.wall_ratio_ci_high.is_none();
    let cpu_blank = row.cpu_ratio_median.is_none()
        || row.cpu_ratio_ci_low.is_none()
        || row.cpu_ratio_ci_high.is_none()
        || row.cpu_delta_ms_median.is_none()
        || row.cpu_delta_ci_low.is_none()
        || row.cpu_delta_ci_high.is_none();
    let wall_partial = row.wall_ratio_median.is_some() != row.wall_ratio_ci_low.is_some()
        || row.wall_ratio_ci_low.is_some() != row.wall_ratio_ci_high.is_some();
    let cpu_partial = row.cpu_ratio_median.is_some() != row.cpu_ratio_ci_low.is_some()
        || row.cpu_ratio_ci_low.is_some() != row.cpu_ratio_ci_high.is_some()
        || row.cpu_delta_ms_median.is_some() != row.cpu_delta_ci_low.is_some()
        || row.cpu_delta_ci_low.is_some() != row.cpu_delta_ci_high.is_some();
    if wall_partial || cpu_partial {
        return Err(format!(
            "partially blank ratio/CI fields for case={} arm={}",
            row.case_id, row.arm
        ));
    }
    check_zero_baseline(row, wall_blank, cpu_blank, flags)?;
    if let (Some(low), Some(high)) = (row.wall_ratio_ci_low, row.wall_ratio_ci_high)
        && low > high
    {
        return Err(format!(
            "reversed wall ratio CI for case={} arm={}",
            row.case_id, row.arm
        ));
    }
    Ok((wall_blank, cpu_blank))
}

/// Validate one result row and verify its stored derived claim fields.
pub(crate) fn validate_result_row(row: &ResultRow, ctx: &ValidationContext) -> Result<(), String> {
    if row.schema_version != SCHEMA_VERSION {
        return Err(format!(
            "unsupported results schema_version: {}",
            row.schema_version
        ));
    }
    check_enum("segment", &row.segment, &SEGMENTS)?;
    check_enum("case_class", &row.case_class, &CASE_CLASSES)?;
    check_enum("jit_cache_mode", &row.jit_cache_mode, &CACHE_MODES)?;
    check_enum("arm", &row.arm, &ARMS)?;
    check_enum("status", &row.status, &STATUSES)?;
    check_enum("evidence_class", &row.evidence_class, &EVIDENCE_CLASSES)?;
    check_enum("outcome", &row.outcome, &OUTCOMES)?;
    if row.run_id.is_empty()
        || row.host_id.is_empty()
        || row.case_id.is_empty()
        || row.slice_id.is_empty()
    {
        return Err("result row has empty identity field".to_owned());
    }
    check_finite_result(row)?;
    let flags = flag_list(&row.flags);
    let mut wall_blank = false;
    match row.status.as_str() {
        "ok" => {
            if !row.skip_reason.is_empty() {
                return Err(format!(
                    "status=ok must not have skip_reason (case={} arm={})",
                    row.case_id, row.arm
                ));
            }
            if row.n_runs != ctx.runs {
                return Err(format!(
                    "n_runs={} does not match runs={} (case={} arm={})",
                    row.n_runs, ctx.runs, row.case_id, row.arm
                ));
            }
            let (wall, _cpu) = check_ok_fields(row, &flags)?;
            wall_blank = wall;
        }
        "skipped" | "failed" => {
            if row.skip_reason.is_empty() {
                return Err(format!(
                    "status={} requires skip_reason (case={} arm={})",
                    row.status, row.case_id, row.arm
                ));
            }
            if !all_metrics_blank(row) {
                return Err(format!(
                    "status={} requires blank metrics (case={} arm={})",
                    row.status, row.case_id, row.arm
                ));
            }
        }
        other => return Err(format!("unknown status: {other}")),
    }
    let input = ClaimInput {
        case_class: &row.case_class,
        arm: &row.arm,
        status: &row.status,
        evidence_class: &row.evidence_class,
        n_runs: row.n_runs,
        min_claim_runs: ctx.min_claim_runs,
        wall_ratio_blank: wall_blank,
        wall_ci_low: row.wall_ratio_ci_low,
        wall_ci_high: row.wall_ratio_ci_high,
        host_emulated: ctx.host_emulated,
        git_dirty: ctx.git_dirty,
        noisy: row.noisy == 1,
    };
    let verdict = evaluate_claim(&input)?;
    if row.outcome != verdict.outcome
        || row.headline_eligible != verdict.headline_eligible
        || row.exclusion_reason != verdict.exclusion_reason
    {
        return Err(format!(
            "claim mismatch for case={} arm={}: expected outcome={} eligible={} exclusion={:?}, found outcome={} eligible={} exclusion={:?}",
            row.case_id,
            row.arm,
            verdict.outcome,
            verdict.headline_eligible,
            verdict.exclusion_reason,
            row.outcome,
            row.headline_eligible,
            row.exclusion_reason
        ));
    }
    if row.headline_eligible == 0
        && !EXCLUSION_REASONS.contains(&row.exclusion_reason.as_str())
        && row.evidence_class == "measured"
    {
        return Err(format!(
            "unknown exclusion_reason {:?} for case={} arm={}",
            row.exclusion_reason, row.case_id, row.arm
        ));
    }
    Ok(())
}

fn result_key(row: &ResultRow) -> (String, String, String, String, String, String) {
    (
        row.run_id.clone(),
        row.host_id.clone(),
        row.case_id.clone(),
        row.slice_id.clone(),
        row.jit_cache_mode.clone(),
        row.arm.clone(),
    )
}

fn sample_composite(sample: &SampleRow) -> (String, String, String, String, String, String) {
    (
        sample.run_id.clone(),
        sample.host_id.clone(),
        sample.case_id.clone(),
        sample.slice_id.clone(),
        sample.jit_cache_mode.clone(),
        sample.arm.clone(),
    )
}

/// Validate the full in-memory dataset before publication.
pub(crate) fn validate_dataset(
    meta: &Meta,
    results: &[ResultRow],
    samples: &[SampleRow],
) -> Result<(), String> {
    let ctx = ValidationContext::from_meta(meta)?;
    let run_id = meta.require("run_id")?;
    let host_id = meta.require("host_id")?;
    let mut result_keys = BTreeSet::new();
    for row in results {
        validate_result_row(row, &ctx)?;
        if row.run_id != run_id || row.host_id != host_id {
            return Err(format!(
                "result row run_id/host_id does not match meta (case={} arm={})",
                row.case_id, row.arm
            ));
        }
        if !result_keys.insert(result_key(row)) {
            return Err(format!(
                "duplicate composite key in results: ({}, {}, {}, {}, {}, {})",
                row.run_id, row.host_id, row.case_id, row.slice_id, row.jit_cache_mode, row.arm
            ));
        }
    }
    validate_samples(samples, &result_keys)?;
    check_sample_counts(results, samples)?;
    Ok(())
}

fn validate_samples(
    samples: &[SampleRow],
    result_keys: &BTreeSet<(String, String, String, String, String, String)>,
) -> Result<(), String> {
    let mut sample_keys = BTreeSet::new();
    for sample in samples {
        if sample.schema_version != SCHEMA_VERSION {
            return Err(format!(
                "unsupported samples schema_version: {}",
                sample.schema_version
            ));
        }
        check_enum("segment", &sample.segment, &SEGMENTS)?;
        check_enum("jit_cache_mode", &sample.jit_cache_mode, &CACHE_MODES)?;
        check_enum("arm", &sample.arm, &ARMS)?;
        check_enum("case_class", &sample.case_class, &CASE_CLASSES)?;
        check_sample_numbers(sample)?;
        if sample.parity_ok != 1 {
            return Err(format!(
                "sample parity_ok must be 1 (case={} arm={} round={})",
                sample.case_id, sample.arm, sample.round
            ));
        }
        let key = (
            sample.run_id.clone(),
            sample.host_id.clone(),
            sample.case_id.clone(),
            sample.slice_id.clone(),
            sample.jit_cache_mode.clone(),
            sample.arm.clone(),
            sample.round.to_string(),
        );
        if !sample_keys.insert(key) {
            return Err(format!(
                "duplicate sample key: case={} arm={} round={}",
                sample.case_id, sample.arm, sample.round
            ));
        }
        if !result_keys.contains(&sample_composite(sample)) {
            return Err(format!(
                "sample has no matching result row: case={} arm={}",
                sample.case_id, sample.arm
            ));
        }
    }
    Ok(())
}

fn check_sample_numbers(sample: &SampleRow) -> Result<(), String> {
    let numbers = [
        sample.shell_wall_ms,
        sample.arm_wall_ms,
        sample.shell_cpu_ms,
        sample.arm_cpu_ms,
    ];
    if numbers
        .iter()
        .any(|value| !value.is_finite() || *value < 0.0)
    {
        return Err(format!(
            "invalid sample timing (case={} arm={} round={})",
            sample.case_id, sample.arm, sample.round
        ));
    }
    for (ratio, shell, arm, present) in [
        (
            sample.wall_ratio,
            sample.shell_wall_ms,
            sample.arm_wall_ms,
            sample.wall_ratio.is_some(),
        ),
        (
            sample.cpu_ratio,
            sample.shell_cpu_ms,
            sample.arm_cpu_ms,
            sample.cpu_ratio.is_some(),
        ),
    ] {
        if let Some(value) = ratio
            && !value.is_finite()
        {
            return Err("non-finite sample ratio".to_owned());
        }
        let valid = shell > 0.0 && arm > 0.0;
        if present != valid {
            return Err(format!(
                "sample ratio presence mismatch (case={} arm={} round={})",
                sample.case_id, sample.arm, sample.round
            ));
        }
    }
    Ok(())
}

fn check_sample_counts(results: &[ResultRow], samples: &[SampleRow]) -> Result<(), String> {
    for row in results {
        let key = result_key(row);
        let count = samples
            .iter()
            .filter(|sample| sample_composite(sample) == key)
            .count();
        let expected = if row.status == "ok" {
            usize::try_from(row.n_runs).unwrap_or(0)
        } else {
            0
        };
        if count != expected {
            return Err(format!(
                "sample count {count} does not match n_runs={} for case={} arm={}",
                row.n_runs, row.case_id, row.arm
            ));
        }
    }
    Ok(())
}

/// One validated run dataset loaded from a result directory.
#[derive(Debug, Clone)]
pub(crate) struct Dataset {
    pub dir: PathBuf,
    pub meta: Meta,
    pub results: Vec<ResultRow>,
    pub samples: Vec<SampleRow>,
}

impl Dataset {
    /// Run identifier recorded in metadata.
    pub(crate) fn run_id(&self) -> &str {
        self.meta.get("run_id")
    }

    /// Host identifier recorded in metadata.
    pub(crate) fn host_id(&self) -> &str {
        self.meta.get("host_id")
    }

    /// Whether this dataset is the primary native Linux Docker host.
    pub(crate) fn is_primary(&self) -> bool {
        self.meta.get_flag("is_primary_host").unwrap_or(0) == 1
    }
}

/// Load and validate one result directory (`meta.tsv`, `results.tsv`, `samples.tsv`).
pub(crate) fn load_dataset(dir: &Path) -> Result<Dataset, String> {
    let read = |name: &str| -> Result<String, String> {
        fs::read_to_string(dir.join(name))
            .map_err(|error| format!("read {}/{name}: {error}", dir.display()))
    };
    let meta = parse_meta(&read("meta.tsv")?)?;
    let results = parse_results(&read("results.tsv")?)?;
    let samples = parse_samples(&read("samples.tsv")?)?;
    validate_dataset(&meta, &results, &samples)?;
    Ok(Dataset {
        dir: dir.to_path_buf(),
        meta,
        results,
        samples,
    })
}

/// Load, validate, and order multiple host datasets (primary host first, then
/// host id). Rejects duplicate host ids and missing primary hosts.
pub(crate) fn load_datasets(dirs: &[PathBuf]) -> Result<Vec<Dataset>, String> {
    if dirs.is_empty() {
        return Err("no result directories provided".to_owned());
    }
    let mut datasets = Vec::with_capacity(dirs.len());
    let mut hosts = BTreeSet::new();
    for dir in dirs {
        let dataset = load_dataset(dir)?;
        let host = dataset.meta.require("host_id")?.to_owned();
        if !hosts.insert(host.clone()) {
            return Err(format!("duplicate host_id in inputs: {host}"));
        }
        let primary = dataset.meta.get_flag("is_primary_host")? == 1;
        let emulated = dataset.meta.get_flag("emulated")? == 1;
        let run_kind = dataset.meta.require("run_kind")?;
        if primary && (run_kind != "docker" || emulated) {
            return Err(format!(
                "host {host}: is_primary_host=1 requires a native Docker run (run_kind=docker, emulated=0)"
            ));
        }
        datasets.push(dataset);
    }
    if !datasets.iter().any(Dataset::is_primary) {
        return Err(
            "missing primary host: inputs need at least one native Linux Docker run with is_primary_host=1"
                .to_owned(),
        );
    }
    datasets.sort_by(|left, right| {
        let left_key = (u8::from(!left.is_primary()), left.host_id().to_owned());
        let right_key = (u8::from(!right.is_primary()), right.host_id().to_owned());
        left_key.cmp(&right_key)
    });
    Ok(datasets)
}

/// One-line headline claim summary; all-inconclusive data yields `no headline claim`.
pub(crate) fn headline_statement(rows: &[ResultRow]) -> String {
    let faster = rows
        .iter()
        .filter(|row| row.headline_eligible == 1 && row.outcome == "faster")
        .count();
    let regressions = rows
        .iter()
        .filter(|row| row.headline_eligible == 1 && row.outcome == "regression")
        .count();
    if faster == 0 && regressions == 0 {
        "no headline claim".to_owned()
    } else {
        format!("{faster} faster and {regressions} regression headline rows")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_result() -> ResultRow {
        ResultRow {
            schema_version: 1,
            run_id: "run".to_owned(),
            host_id: "host".to_owned(),
            case_id: "case".to_owned(),
            case_label: "case".to_owned(),
            segment: "search_extraction".to_owned(),
            corpus_id: "generated-log".to_owned(),
            slice_id: "xs".to_owned(),
            slice_bytes: 1024,
            slice_sha256: "abc".to_owned(),
            jit_cache_mode: "none".to_owned(),
            arm: "pj_serial".to_owned(),
            jobs: 1,
            case_class: "headline".to_owned(),
            status: "ok".to_owned(),
            skip_reason: String::new(),
            n_runs: 7,
            shell_wall_ms_median: Some(10.0),
            wall_ms_median: Some(5.0),
            wall_ms_mad: Some(0.1),
            wall_ratio_median: Some(2.0),
            wall_ratio_ci_low: Some(1.5),
            wall_ratio_ci_high: Some(2.5),
            shell_cpu_ms_median: Some(8.0),
            cpu_ms_median: Some(4.0),
            cpu_ms_mad: Some(0.1),
            cpu_ratio_median: Some(2.0),
            cpu_ratio_ci_low: Some(1.5),
            cpu_ratio_ci_high: Some(2.5),
            cpu_delta_ms_median: Some(4.0),
            cpu_delta_ci_low: Some(3.0),
            cpu_delta_ci_high: Some(5.0),
            output_bytes: Some(12),
            exit_code: Some(0),
            parity_ok: 1,
            evidence_class: "measured".to_owned(),
            outcome: "faster".to_owned(),
            headline_eligible: 1,
            exclusion_reason: String::new(),
            flags: String::new(),
            load_before: Some(0.5),
            load_after: Some(0.5),
            noisy: 0,
            plan_tier: "Tier 1".to_owned(),
            plan_parallel: "serial".to_owned(),
            plan_serial_reason: "jobs=1".to_owned(),
            plan_opaque: Some(0),
            plan_boundaries: Some(0),
            plan_raw: String::new(),
            notes: String::new(),
        }
    }

    fn default_ctx(runs: u32) -> ValidationContext {
        ValidationContext {
            host_emulated: false,
            git_dirty: false,
            runs,
            min_claim_runs: MIN_CLAIM_RUNS,
        }
    }

    fn expect_valid(row: &ResultRow, ctx: &ValidationContext) {
        if let Err(error) = validate_result_row(row, ctx) {
            panic!("expected valid row, got: {error}");
        }
    }

    fn expect_invalid(row: &ResultRow, ctx: &ValidationContext) {
        assert!(
            validate_result_row(row, ctx).is_err(),
            "expected invalid row to be rejected"
        );
    }

    #[test]
    fn accepts_valid_rows_and_all_inconclusive_data() {
        let ctx = default_ctx(7);
        let valid = sample_result();
        expect_valid(&valid, &ctx);

        let mut slow = sample_result();
        slow.wall_ratio_ci_low = Some(1.01);
        slow.wall_ratio_ci_high = Some(1.2);
        expect_valid(&slow, &ctx);

        let mut spans = sample_result();
        spans.wall_ratio_ci_low = Some(0.9);
        spans.wall_ratio_ci_high = Some(1.1);
        spans.outcome = "inconclusive".to_owned();
        expect_valid(&spans, &ctx);

        let mut regression = sample_result();
        regression.wall_ratio_ci_low = Some(0.4);
        regression.wall_ratio_ci_high = Some(0.8);
        regression.outcome = "regression".to_owned();
        expect_valid(&regression, &ctx);

        let mut baseline = sample_result();
        baseline.arm = "shell".to_owned();
        baseline.jobs = 0;
        baseline.wall_ratio_median = Some(1.0);
        baseline.wall_ratio_ci_low = Some(1.0);
        baseline.wall_ratio_ci_high = Some(1.0);
        baseline.outcome = "baseline".to_owned();
        expect_valid(&baseline, &ctx);
    }

    #[test]
    fn rejects_invalid_claims_and_ci_shapes() {
        let ctx = default_ctx(7);
        let mut low = sample_result();
        low.wall_ratio_ci_low = Some(1.0);
        expect_invalid(&low, &ctx);

        let mut reversed = sample_result();
        reversed.wall_ratio_ci_low = Some(3.0);
        reversed.wall_ratio_ci_high = Some(2.0);
        expect_invalid(&reversed, &ctx);

        let mut missing = sample_result();
        missing.wall_ratio_ci_low = None;
        missing.wall_ratio_ci_high = None;
        expect_invalid(&missing, &ctx);

        let mut n_mismatch = sample_result();
        n_mismatch.n_runs = 5;
        expect_invalid(&n_mismatch, &ctx);

        let smoke_ctx = default_ctx(1);
        let mut smoke_faster = sample_result();
        smoke_faster.n_runs = 1;
        expect_invalid(&smoke_faster, &smoke_ctx);

        let mut smoke_inconclusive = smoke_faster;
        smoke_inconclusive.outcome = "inconclusive".to_owned();
        expect_valid(&smoke_inconclusive, &smoke_ctx);
    }

    #[test]
    fn rejects_headline_rows_for_excluded_classes_and_hosts() {
        let ctx = default_ctx(7);
        for mutate in [
            (|row: &mut ResultRow| row.case_class = "fallback".to_owned()) as fn(&mut ResultRow),
            |row: &mut ResultRow| row.case_class = "self_test".to_owned(),
            |row: &mut ResultRow| row.noisy = 1,
            |row: &mut ResultRow| row.evidence_class = "modeled".to_owned(),
        ] {
            let mut row = sample_result();
            mutate(&mut row);
            expect_invalid(&row, &ctx);
        }
        let mut emulated_ctx = default_ctx(7);
        emulated_ctx.host_emulated = true;
        expect_invalid(&sample_result(), &emulated_ctx);
        let mut dirty_ctx = default_ctx(7);
        dirty_ctx.git_dirty = true;
        expect_invalid(&sample_result(), &dirty_ctx);
        // Excluded rows are accepted when properly labeled.
        let mut fallback = sample_result();
        fallback.case_class = "fallback".to_owned();
        fallback.outcome = "not_applicable".to_owned();
        fallback.headline_eligible = 0;
        fallback.exclusion_reason = "fallback".to_owned();
        expect_valid(&fallback, &ctx);
    }

    #[test]
    fn rejects_skipped_without_reason_and_missing_metrics() {
        let ctx = default_ctx(7);
        let mut skipped = sample_result();
        skipped.status = "skipped".to_owned();
        skipped.n_runs = 0;
        skipped.shell_wall_ms_median = None;
        skipped.wall_ms_median = None;
        skipped.wall_ms_mad = None;
        skipped.wall_ratio_median = None;
        skipped.wall_ratio_ci_low = None;
        skipped.wall_ratio_ci_high = None;
        skipped.shell_cpu_ms_median = None;
        skipped.cpu_ms_median = None;
        skipped.cpu_ms_mad = None;
        skipped.cpu_ratio_median = None;
        skipped.cpu_ratio_ci_low = None;
        skipped.cpu_ratio_ci_high = None;
        skipped.cpu_delta_ms_median = None;
        skipped.cpu_delta_ci_low = None;
        skipped.cpu_delta_ci_high = None;
        skipped.output_bytes = None;
        skipped.exit_code = None;
        skipped.parity_ok = 0;
        skipped.outcome = "not_applicable".to_owned();
        skipped.headline_eligible = 0;
        skipped.exclusion_reason = "skipped".to_owned();
        expect_invalid(&skipped, &ctx);
        skipped.skip_reason = "locale absent".to_owned();
        expect_valid(&skipped, &ctx);

        let mut missing_metric = sample_result();
        missing_metric.cpu_ms_median = None;
        expect_invalid(&missing_metric, &ctx);
    }

    #[test]
    fn zero_denominator_rules_blank_ratio_and_block_claims() {
        let ctx = default_ctx(7);
        let mut zero_wall = sample_result();
        zero_wall.shell_wall_ms_median = Some(0.0);
        zero_wall.wall_ratio_median = None;
        zero_wall.wall_ratio_ci_low = None;
        zero_wall.wall_ratio_ci_high = None;
        zero_wall.flags = "zero_denominator".to_owned();
        zero_wall.outcome = "not_applicable".to_owned();
        zero_wall.headline_eligible = 0;
        zero_wall.exclusion_reason = "zero_baseline".to_owned();
        expect_valid(&zero_wall, &ctx);

        let mut missing_flag = zero_wall.clone();
        missing_flag.flags.clear();
        expect_invalid(&missing_flag, &ctx);

        let mut zero_cpu = sample_result();
        zero_cpu.shell_cpu_ms_median = Some(0.0);
        zero_cpu.cpu_ratio_median = None;
        zero_cpu.cpu_ratio_ci_low = None;
        zero_cpu.cpu_ratio_ci_high = None;
        zero_cpu.cpu_delta_ms_median = None;
        zero_cpu.cpu_delta_ci_low = None;
        zero_cpu.cpu_delta_ci_high = None;
        zero_cpu.flags = "zero_cpu_baseline".to_owned();
        expect_valid(&zero_cpu, &ctx);
    }

    #[test]
    fn rejects_zero_runs_non_finite_and_renders_no_headline_claim() {
        let ctx = default_ctx(7);
        let mut zero_runs = sample_result();
        zero_runs.n_runs = 0;
        expect_invalid(&zero_runs, &ctx);

        let mut nan = sample_result();
        nan.wall_ms_median = Some(f64::NAN);
        expect_invalid(&nan, &ctx);

        let mut infinite = sample_result();
        infinite.wall_ratio_ci_high = Some(f64::INFINITY);
        expect_invalid(&infinite, &ctx);

        let mut inconclusive = sample_result();
        inconclusive.wall_ratio_ci_low = Some(0.9);
        inconclusive.wall_ratio_ci_high = Some(1.1);
        inconclusive.outcome = "inconclusive".to_owned();
        assert_eq!(headline_statement(&[inconclusive]), "no headline claim");

        let mut faster = sample_result();
        faster.outcome = "faster".to_owned();
        assert!(headline_statement(&[faster]).contains("1 faster"));
    }

    #[test]
    fn dataset_rejects_duplicates_and_mixed_schema_versions() {
        let mut meta = Meta::new();
        for key in crate::model::META_KEYS
            .iter()
            .filter(|key| **key != "schema_version")
        {
            meta.set(key, "0");
        }
        meta.set("run_id", "run");
        meta.set("host_id", "host");
        meta.set("runs", "7");
        meta.set("min_claim_runs", "5");
        let row = sample_result();
        let samples: Vec<SampleRow> = (0..7)
            .map(|round| SampleRow {
                schema_version: 1,
                run_id: "run".to_owned(),
                host_id: "host".to_owned(),
                case_id: "case".to_owned(),
                segment: "search_extraction".to_owned(),
                slice_id: "xs".to_owned(),
                slice_bytes: 1024,
                jit_cache_mode: "none".to_owned(),
                arm: "pj_serial".to_owned(),
                round,
                round_order: 1,
                shell_wall_ms: 10.0,
                arm_wall_ms: 5.0,
                wall_ratio: Some(2.0),
                shell_cpu_ms: 8.0,
                arm_cpu_ms: 4.0,
                cpu_ratio: Some(2.0),
                parity_ok: 1,
                output_bytes: 12,
                exit_code: 0,
                case_class: "headline".to_owned(),
            })
            .collect();
        if let Err(error) = validate_dataset(&meta, &[row.clone()], &samples) {
            panic!("expected valid dataset: {error}");
        }
        let dup = validate_dataset(&meta, &[row.clone(), row.clone()], &samples);
        assert!(dup.is_err());
        let mut mixed = samples.clone();
        mixed[0].schema_version = 2;
        assert!(validate_dataset(&meta, &[row.clone()], &mixed).is_err());
        let mut mixed_results = row.clone();
        mixed_results.schema_version = 2;
        assert!(validate_dataset(&meta, &[mixed_results], &samples).is_err());
        let mut wrong_count = samples.clone();
        wrong_count.pop();
        assert!(validate_dataset(&meta, &[row], &wrong_count).is_err());
    }
}
