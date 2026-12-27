//! Data schemas for manifests and raw benchmark result tables.

use std::collections::BTreeMap;
use std::path::Path;

use crate::constants::SCHEMA_VERSION;
use crate::tsv::Table;

/// Column names of `cases.tsv`.
pub(crate) const CASES_COLUMNS: [&str; 10] = [
    "id",
    "segment",
    "corpus",
    "provenance",
    "pipeline",
    "case_class",
    "sizes",
    "jit_cache_modes",
    "env",
    "notes",
];

/// Column names of `plans.tsv`.
pub(crate) const PLANS_COLUMNS: [&str; 15] = [
    "case_id",
    "slice_id",
    "arm",
    "expected_tier",
    "expected_tier1_stages",
    "expected_tier2_stages",
    "expected_opaque",
    "expected_boundaries",
    "expected_parallel",
    "expected_serial_reason",
    "expected_whole_fallback",
    "expected_whole_detail",
    "plan_assertion",
    "reviewed_utc",
    "notes",
];

/// Column names of `meta.tsv` (key/value layout).
pub(crate) const META_COLUMNS: [&str; 2] = ["key", "value"];

/// Run-level metadata keys in canonical order.
pub(crate) const META_KEYS: [&str; 41] = [
    "schema_version",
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
    "cgroup_cpu_max",
    "cgroup_cpuset",
    "cgroup_memory_max",
    "image_digest",
    "base_image_digest",
    "apt_snapshot",
    "apt_packages",
    "packages_lock_sha256",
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
    "runs",
    "warmups",
    "min_claim_runs",
    "bootstrap_seed",
    "slice_targets",
    "max_load",
    "host_headline_eligible",
    "started_utc",
    "finished_utc",
];

/// Column names of `results.tsv`.
pub(crate) const RESULTS_COLUMNS: [&str; 50] = [
    "schema_version",
    "run_id",
    "host_id",
    "case_id",
    "case_label",
    "segment",
    "corpus_id",
    "slice_id",
    "slice_bytes",
    "slice_sha256",
    "jit_cache_mode",
    "arm",
    "jobs",
    "case_class",
    "status",
    "skip_reason",
    "n_runs",
    "shell_wall_ms_median",
    "wall_ms_median",
    "wall_ms_mad",
    "wall_ratio_median",
    "wall_ratio_ci_low",
    "wall_ratio_ci_high",
    "shell_cpu_ms_median",
    "cpu_ms_median",
    "cpu_ms_mad",
    "cpu_ratio_median",
    "cpu_ratio_ci_low",
    "cpu_ratio_ci_high",
    "cpu_delta_ms_median",
    "cpu_delta_ci_low",
    "cpu_delta_ci_high",
    "output_bytes",
    "exit_code",
    "parity_ok",
    "evidence_class",
    "outcome",
    "headline_eligible",
    "exclusion_reason",
    "flags",
    "load_before",
    "load_after",
    "noisy",
    "plan_tier",
    "plan_parallel",
    "plan_serial_reason",
    "plan_opaque",
    "plan_boundaries",
    "plan_raw",
    "notes",
];

/// Column names of `samples.tsv`.
pub(crate) const SAMPLES_COLUMNS: [&str; 21] = [
    "schema_version",
    "run_id",
    "host_id",
    "case_id",
    "segment",
    "slice_id",
    "slice_bytes",
    "jit_cache_mode",
    "arm",
    "round",
    "round_order",
    "shell_wall_ms",
    "arm_wall_ms",
    "wall_ratio",
    "shell_cpu_ms",
    "arm_cpu_ms",
    "cpu_ratio",
    "parity_ok",
    "output_bytes",
    "exit_code",
    "case_class",
];

/// Read a required column value from a row.
pub(crate) fn col<'a>(table: &Table, row: &'a [String], name: &str) -> Result<&'a str, String> {
    let index = table.column(name)?;
    row.get(index)
        .map(String::as_str)
        .ok_or_else(|| format!("row is missing column {name}"))
}

fn col_string(table: &Table, row: &[String], name: &str) -> Result<String, String> {
    Ok(col(table, row, name)?.to_owned())
}

fn col_u32(table: &Table, row: &[String], name: &str) -> Result<u32, String> {
    parse_u32(col(table, row, name)?, name)
}

#[cfg(test)]
fn col_u64(table: &Table, row: &[String], name: &str) -> Result<u64, String> {
    parse_u64(col(table, row, name)?, name)
}

#[cfg(test)]
fn col_i32(table: &Table, row: &[String], name: &str) -> Result<i32, String> {
    parse_i32(col(table, row, name)?, name)
}

#[cfg(test)]
fn col_flag(table: &Table, row: &[String], name: &str) -> Result<u8, String> {
    parse_flag(col(table, row, name)?, name)
}

#[cfg(test)]
fn col_opt_f64(table: &Table, row: &[String], name: &str) -> Result<Option<f64>, String> {
    parse_opt_f64(col(table, row, name)?, name)
}

#[cfg(test)]
fn col_opt_u64(table: &Table, row: &[String], name: &str) -> Result<Option<u64>, String> {
    let raw = col(table, row, name)?;
    if raw.is_empty() {
        return Ok(None);
    }
    parse_u64(raw, name).map(Some)
}

#[cfg(test)]
fn col_opt_i32(table: &Table, row: &[String], name: &str) -> Result<Option<i32>, String> {
    let raw = col(table, row, name)?;
    if raw.is_empty() {
        return Ok(None);
    }
    parse_i32(raw, name).map(Some)
}

#[cfg(test)]
fn col_opt_u32(table: &Table, row: &[String], name: &str) -> Result<Option<u32>, String> {
    let raw = col(table, row, name)?;
    if raw.is_empty() {
        return Ok(None);
    }
    parse_u32(raw, name).map(Some)
}

/// Parse an unsigned integer field.
pub(crate) fn parse_u32(raw: &str, name: &str) -> Result<u32, String> {
    raw.parse::<u32>()
        .map_err(|error| format!("invalid u32 for {name}: {raw:?} ({error})"))
}

/// Parse a 64-bit unsigned integer field.
#[cfg(test)]
pub(crate) fn parse_u64(raw: &str, name: &str) -> Result<u64, String> {
    raw.parse::<u64>()
        .map_err(|error| format!("invalid u64 for {name}: {raw:?} ({error})"))
}

/// Parse a signed integer field.
#[cfg(test)]
pub(crate) fn parse_i32(raw: &str, name: &str) -> Result<i32, String> {
    raw.parse::<i32>()
        .map_err(|error| format!("invalid i32 for {name}: {raw:?} ({error})"))
}

/// Parse a 0/1 flag field.
pub(crate) fn parse_flag(raw: &str, name: &str) -> Result<u8, String> {
    match raw {
        "0" => Ok(0),
        "1" => Ok(1),
        other => Err(format!(
            "invalid flag for {name}: {other:?} (expected 0 or 1)"
        )),
    }
}

/// Parse an optional float field, rejecting non-finite values.
#[cfg(test)]
pub(crate) fn parse_opt_f64(raw: &str, name: &str) -> Result<Option<f64>, String> {
    if raw.is_empty() {
        return Ok(None);
    }
    let value = raw
        .parse::<f64>()
        .map_err(|error| format!("invalid number for {name}: {raw:?} ({error})"))?;
    if !value.is_finite() {
        return Err(format!("non-finite number for {name}: {raw:?}"));
    }
    Ok(Some(value))
}

/// Parse a required finite float field.
#[cfg(test)]
pub(crate) fn parse_f64(raw: &str, name: &str) -> Result<f64, String> {
    let value = raw
        .parse::<f64>()
        .map_err(|error| format!("invalid number for {name}: {raw:?} ({error})"))?;
    if !value.is_finite() {
        return Err(format!("non-finite number for {name}: {raw:?}"));
    }
    Ok(value)
}

/// Format a float for TSV output with fixed microsecond/ratio precision.
pub(crate) fn fmt_f64(value: f64) -> String {
    format!("{value:.6}")
}

/// Format an optional float, using an empty field for `None`.
pub(crate) fn fmt_opt_f64(value: Option<f64>) -> String {
    value.map_or_else(String::new, fmt_f64)
}

fn opt_u64_text(value: Option<u64>) -> String {
    value.map_or_else(String::new, |inner| inner.to_string())
}

fn opt_i32_text(value: Option<i32>) -> String {
    value.map_or_else(String::new, |inner| inner.to_string())
}

fn opt_u32_text(value: Option<u32>) -> String {
    value.map_or_else(String::new, |inner| inner.to_string())
}

/// Metadata for one workload case from `cases.tsv`.
#[derive(Debug, Clone)]
pub(crate) struct CaseDef {
    pub id: String,
    pub segment: String,
    pub corpus: String,
    pub pipeline: String,
    pub case_class: String,
    pub sizes: Vec<String>,
    pub jit_cache_modes: Vec<String>,
    pub env: String,
}

fn split_list(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Parse `cases.tsv` into case definitions, rejecting duplicate ids.
pub(crate) fn load_cases(path: &Path) -> Result<Vec<CaseDef>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("read {}: {error}", path.display()))?;
    let table = Table::parse(&text)?;
    table.require_headers(&CASES_COLUMNS)?;
    let mut cases = Vec::with_capacity(table.rows.len());
    let mut seen = std::collections::BTreeSet::new();
    for row in &table.rows {
        let case = CaseDef {
            id: col_string(&table, row, "id")?,
            segment: col_string(&table, row, "segment")?,
            corpus: col_string(&table, row, "corpus")?,
            pipeline: col_string(&table, row, "pipeline")?,
            case_class: col_string(&table, row, "case_class")?,
            sizes: split_list(col(&table, row, "sizes")?),
            jit_cache_modes: split_list(col(&table, row, "jit_cache_modes")?),
            env: col_string(&table, row, "env")?,
        };
        if !seen.insert(case.id.clone()) {
            return Err(format!("duplicate case id in cases.tsv: {}", case.id));
        }
        cases.push(case);
    }
    Ok(cases)
}

/// Parse `KEY=VALUE;KEY=VALUE` environment overrides.
pub(crate) fn parse_env_overrides(raw: &str) -> Result<Vec<(String, String)>, String> {
    let mut overrides = Vec::new();
    for item in raw
        .split(';')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        let Some((key, value)) = item.split_once('=') else {
            return Err(format!(
                "invalid env override {item:?} (expected KEY=VALUE)"
            ));
        };
        if key.is_empty() {
            return Err("empty env override key".to_owned());
        }
        overrides.push((key.to_owned(), value.to_owned()));
    }
    Ok(overrides)
}

/// Expected `--explain` plan for one `(case_id, slice_id, arm)`.
#[derive(Debug, Clone)]
pub(crate) struct PlanExpectation {
    pub case_id: String,
    pub slice_id: String,
    pub arm: String,
    pub expected_tier: String,
    pub expected_tier1_stages: u32,
    pub expected_tier2_stages: u32,
    pub expected_opaque: u32,
    pub expected_boundaries: u32,
    pub expected_parallel: String,
    pub expected_serial_reason: String,
    pub expected_whole_fallback: bool,
    pub expected_whole_detail: String,
    pub plan_assertion: String,
}

/// Load `plans.tsv` keyed by `(case_id, slice_id, arm)`.
pub(crate) fn load_plans(
    path: &Path,
) -> Result<BTreeMap<(String, String, String), PlanExpectation>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("read {}: {error}", path.display()))?;
    let table = Table::parse(&text)?;
    table.require_headers(&PLANS_COLUMNS)?;
    let mut plans = BTreeMap::new();
    for row in &table.rows {
        let plan = PlanExpectation {
            case_id: col_string(&table, row, "case_id")?,
            slice_id: col_string(&table, row, "slice_id")?,
            arm: col_string(&table, row, "arm")?,
            expected_tier: col_string(&table, row, "expected_tier")?,
            expected_tier1_stages: col_u32(&table, row, "expected_tier1_stages")?,
            expected_tier2_stages: col_u32(&table, row, "expected_tier2_stages")?,
            expected_opaque: col_u32(&table, row, "expected_opaque")?,
            expected_boundaries: col_u32(&table, row, "expected_boundaries")?,
            expected_parallel: col_string(&table, row, "expected_parallel")?,
            expected_serial_reason: col_string(&table, row, "expected_serial_reason")?,
            expected_whole_fallback: parse_flag(
                col(&table, row, "expected_whole_fallback")?,
                "expected_whole_fallback",
            )? == 1,
            expected_whole_detail: col_string(&table, row, "expected_whole_detail")?,
            plan_assertion: col_string(&table, row, "plan_assertion")?,
        };
        let key = (
            plan.case_id.clone(),
            plan.slice_id.clone(),
            plan.arm.clone(),
        );
        if plans.insert(key.clone(), plan).is_some() {
            return Err(format!(
                "duplicate plan key: ({}, {}, {})",
                key.0, key.1, key.2
            ));
        }
    }
    Ok(plans)
}

/// Run-level metadata key/value store.
#[derive(Debug, Clone, Default)]
pub(crate) struct Meta {
    values: BTreeMap<String, String>,
}

impl Meta {
    /// Create metadata with `schema_version=1`.
    pub(crate) fn new() -> Self {
        let mut meta = Self::default();
        meta.set("schema_version", SCHEMA_VERSION.to_string());
        meta
    }

    /// Set a metadata field.
    pub(crate) fn set(&mut self, key: &str, value: impl Into<String>) {
        self.values.insert(key.to_owned(), value.into());
    }

    /// Read a field, returning an empty string when absent.
    pub(crate) fn get(&self, key: &str) -> &str {
        self.values.get(key).map_or("", String::as_str)
    }

    /// Read a required field.
    pub(crate) fn require(&self, key: &str) -> Result<&str, String> {
        self.values
            .get(key)
            .map(String::as_str)
            .ok_or_else(|| format!("meta is missing key {key}"))
    }

    /// Read a `u32` field.
    pub(crate) fn get_u32(&self, key: &str) -> Result<u32, String> {
        parse_u32(self.require(key)?, key)
    }

    /// Read a 0/1 flag field.
    pub(crate) fn get_flag(&self, key: &str) -> Result<u8, String> {
        parse_flag(self.require(key)?, key)
    }

    /// Read a finite float field.
    #[cfg(test)]
    pub(crate) fn get_f64(&self, key: &str) -> Result<f64, String> {
        parse_f64(self.require(key)?, key)
    }

    /// Serialize to a key/value table in canonical key order.
    pub(crate) fn to_table(&self) -> Table {
        let mut rows = Vec::with_capacity(META_KEYS.len());
        for key in META_KEYS {
            rows.push(vec![key.to_owned(), self.get(key).to_owned()]);
        }
        Table {
            headers: META_COLUMNS.iter().map(|name| (*name).to_owned()).collect(),
            rows,
        }
    }

    /// Parse and validate a metadata key/value table.
    #[cfg(test)]
    pub(crate) fn from_table(table: &Table) -> Result<Self, String> {
        table.require_headers(&META_COLUMNS)?;
        let mut meta = Self::default();
        for row in &table.rows {
            let key = col(table, row, "key")?;
            if !META_KEYS.contains(&key) {
                return Err(format!("unknown meta key: {key}"));
            }
            if meta
                .values
                .insert(key.to_owned(), col_string(table, row, "value")?)
                .is_some()
            {
                return Err(format!("duplicate meta key: {key}"));
            }
        }
        for key in META_KEYS {
            if !meta.values.contains_key(key) {
                return Err(format!("meta is missing key {key}"));
            }
        }
        if meta.get_u32("schema_version")? != SCHEMA_VERSION {
            return Err(format!(
                "unsupported meta schema_version: {}",
                meta.get("schema_version")
            ));
        }
        Ok(meta)
    }
}

/// One aggregate result row (`results.tsv`).
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct ResultRow {
    pub schema_version: u32,
    pub run_id: String,
    pub host_id: String,
    pub case_id: String,
    pub case_label: String,
    pub segment: String,
    pub corpus_id: String,
    pub slice_id: String,
    pub slice_bytes: u64,
    pub slice_sha256: String,
    pub jit_cache_mode: String,
    pub arm: String,
    pub jobs: u32,
    pub case_class: String,
    pub status: String,
    pub skip_reason: String,
    pub n_runs: u32,
    pub shell_wall_ms_median: Option<f64>,
    pub wall_ms_median: Option<f64>,
    pub wall_ms_mad: Option<f64>,
    pub wall_ratio_median: Option<f64>,
    pub wall_ratio_ci_low: Option<f64>,
    pub wall_ratio_ci_high: Option<f64>,
    pub shell_cpu_ms_median: Option<f64>,
    pub cpu_ms_median: Option<f64>,
    pub cpu_ms_mad: Option<f64>,
    pub cpu_ratio_median: Option<f64>,
    pub cpu_ratio_ci_low: Option<f64>,
    pub cpu_ratio_ci_high: Option<f64>,
    pub cpu_delta_ms_median: Option<f64>,
    pub cpu_delta_ci_low: Option<f64>,
    pub cpu_delta_ci_high: Option<f64>,
    pub output_bytes: Option<u64>,
    pub exit_code: Option<i32>,
    pub parity_ok: u8,
    pub evidence_class: String,
    pub outcome: String,
    pub headline_eligible: u8,
    pub exclusion_reason: String,
    pub flags: String,
    pub load_before: Option<f64>,
    pub load_after: Option<f64>,
    pub noisy: u8,
    pub plan_tier: String,
    pub plan_parallel: String,
    pub plan_serial_reason: String,
    pub plan_opaque: Option<u32>,
    pub plan_boundaries: Option<u32>,
    pub plan_raw: String,
    pub notes: String,
}

impl ResultRow {
    /// Serialize a row in `RESULTS_COLUMNS` order.
    pub(crate) fn to_fields(&self) -> Vec<String> {
        vec![
            self.schema_version.to_string(),
            self.run_id.clone(),
            self.host_id.clone(),
            self.case_id.clone(),
            self.case_label.clone(),
            self.segment.clone(),
            self.corpus_id.clone(),
            self.slice_id.clone(),
            self.slice_bytes.to_string(),
            self.slice_sha256.clone(),
            self.jit_cache_mode.clone(),
            self.arm.clone(),
            self.jobs.to_string(),
            self.case_class.clone(),
            self.status.clone(),
            self.skip_reason.clone(),
            self.n_runs.to_string(),
            fmt_opt_f64(self.shell_wall_ms_median),
            fmt_opt_f64(self.wall_ms_median),
            fmt_opt_f64(self.wall_ms_mad),
            fmt_opt_f64(self.wall_ratio_median),
            fmt_opt_f64(self.wall_ratio_ci_low),
            fmt_opt_f64(self.wall_ratio_ci_high),
            fmt_opt_f64(self.shell_cpu_ms_median),
            fmt_opt_f64(self.cpu_ms_median),
            fmt_opt_f64(self.cpu_ms_mad),
            fmt_opt_f64(self.cpu_ratio_median),
            fmt_opt_f64(self.cpu_ratio_ci_low),
            fmt_opt_f64(self.cpu_ratio_ci_high),
            fmt_opt_f64(self.cpu_delta_ms_median),
            fmt_opt_f64(self.cpu_delta_ci_low),
            fmt_opt_f64(self.cpu_delta_ci_high),
            opt_u64_text(self.output_bytes),
            opt_i32_text(self.exit_code),
            self.parity_ok.to_string(),
            self.evidence_class.clone(),
            self.outcome.clone(),
            self.headline_eligible.to_string(),
            self.exclusion_reason.clone(),
            self.flags.clone(),
            fmt_opt_f64(self.load_before),
            fmt_opt_f64(self.load_after),
            self.noisy.to_string(),
            self.plan_tier.clone(),
            self.plan_parallel.clone(),
            self.plan_serial_reason.clone(),
            opt_u32_text(self.plan_opaque),
            opt_u32_text(self.plan_boundaries),
            self.plan_raw.clone(),
            self.notes.clone(),
        ]
    }

    /// Parse one row from a validated `results.tsv` table.
    #[cfg(test)]
    pub(crate) fn from_row(table: &Table, row: &[String]) -> Result<Self, String> {
        Ok(Self {
            schema_version: col_u32(table, row, "schema_version")?,
            run_id: col_string(table, row, "run_id")?,
            host_id: col_string(table, row, "host_id")?,
            case_id: col_string(table, row, "case_id")?,
            case_label: col_string(table, row, "case_label")?,
            segment: col_string(table, row, "segment")?,
            corpus_id: col_string(table, row, "corpus_id")?,
            slice_id: col_string(table, row, "slice_id")?,
            slice_bytes: col_u64(table, row, "slice_bytes")?,
            slice_sha256: col_string(table, row, "slice_sha256")?,
            jit_cache_mode: col_string(table, row, "jit_cache_mode")?,
            arm: col_string(table, row, "arm")?,
            jobs: col_u32(table, row, "jobs")?,
            case_class: col_string(table, row, "case_class")?,
            status: col_string(table, row, "status")?,
            skip_reason: col_string(table, row, "skip_reason")?,
            n_runs: col_u32(table, row, "n_runs")?,
            shell_wall_ms_median: col_opt_f64(table, row, "shell_wall_ms_median")?,
            wall_ms_median: col_opt_f64(table, row, "wall_ms_median")?,
            wall_ms_mad: col_opt_f64(table, row, "wall_ms_mad")?,
            wall_ratio_median: col_opt_f64(table, row, "wall_ratio_median")?,
            wall_ratio_ci_low: col_opt_f64(table, row, "wall_ratio_ci_low")?,
            wall_ratio_ci_high: col_opt_f64(table, row, "wall_ratio_ci_high")?,
            shell_cpu_ms_median: col_opt_f64(table, row, "shell_cpu_ms_median")?,
            cpu_ms_median: col_opt_f64(table, row, "cpu_ms_median")?,
            cpu_ms_mad: col_opt_f64(table, row, "cpu_ms_mad")?,
            cpu_ratio_median: col_opt_f64(table, row, "cpu_ratio_median")?,
            cpu_ratio_ci_low: col_opt_f64(table, row, "cpu_ratio_ci_low")?,
            cpu_ratio_ci_high: col_opt_f64(table, row, "cpu_ratio_ci_high")?,
            cpu_delta_ms_median: col_opt_f64(table, row, "cpu_delta_ms_median")?,
            cpu_delta_ci_low: col_opt_f64(table, row, "cpu_delta_ci_low")?,
            cpu_delta_ci_high: col_opt_f64(table, row, "cpu_delta_ci_high")?,
            output_bytes: col_opt_u64(table, row, "output_bytes")?,
            exit_code: col_opt_i32(table, row, "exit_code")?,
            parity_ok: col_flag(table, row, "parity_ok")?,
            evidence_class: col_string(table, row, "evidence_class")?,
            outcome: col_string(table, row, "outcome")?,
            headline_eligible: col_flag(table, row, "headline_eligible")?,
            exclusion_reason: col_string(table, row, "exclusion_reason")?,
            flags: col_string(table, row, "flags")?,
            load_before: col_opt_f64(table, row, "load_before")?,
            load_after: col_opt_f64(table, row, "load_after")?,
            noisy: col_flag(table, row, "noisy")?,
            plan_tier: col_string(table, row, "plan_tier")?,
            plan_parallel: col_string(table, row, "plan_parallel")?,
            plan_serial_reason: col_string(table, row, "plan_serial_reason")?,
            plan_opaque: col_opt_u32(table, row, "plan_opaque")?,
            plan_boundaries: col_opt_u32(table, row, "plan_boundaries")?,
            plan_raw: col_string(table, row, "plan_raw")?,
            notes: col_string(table, row, "notes")?,
        })
    }
}

/// One raw round sample (`samples.tsv`).
#[derive(Debug, Clone)]
pub(crate) struct SampleRow {
    pub schema_version: u32,
    pub run_id: String,
    pub host_id: String,
    pub case_id: String,
    pub segment: String,
    pub slice_id: String,
    pub slice_bytes: u64,
    pub jit_cache_mode: String,
    pub arm: String,
    pub round: u32,
    pub round_order: u32,
    pub shell_wall_ms: f64,
    pub arm_wall_ms: f64,
    pub wall_ratio: Option<f64>,
    pub shell_cpu_ms: f64,
    pub arm_cpu_ms: f64,
    pub cpu_ratio: Option<f64>,
    pub parity_ok: u8,
    pub output_bytes: u64,
    pub exit_code: i32,
    pub case_class: String,
}

impl SampleRow {
    /// Serialize a row in `SAMPLES_COLUMNS` order.
    pub(crate) fn to_fields(&self) -> Vec<String> {
        vec![
            self.schema_version.to_string(),
            self.run_id.clone(),
            self.host_id.clone(),
            self.case_id.clone(),
            self.segment.clone(),
            self.slice_id.clone(),
            self.slice_bytes.to_string(),
            self.jit_cache_mode.clone(),
            self.arm.clone(),
            self.round.to_string(),
            self.round_order.to_string(),
            fmt_f64(self.shell_wall_ms),
            fmt_f64(self.arm_wall_ms),
            fmt_opt_f64(self.wall_ratio),
            fmt_f64(self.shell_cpu_ms),
            fmt_f64(self.arm_cpu_ms),
            fmt_opt_f64(self.cpu_ratio),
            self.parity_ok.to_string(),
            self.output_bytes.to_string(),
            self.exit_code.to_string(),
            self.case_class.clone(),
        ]
    }

    /// Parse one row from a validated `samples.tsv` table.
    #[cfg(test)]
    pub(crate) fn from_row(table: &Table, row: &[String]) -> Result<Self, String> {
        Ok(Self {
            schema_version: col_u32(table, row, "schema_version")?,
            run_id: col_string(table, row, "run_id")?,
            host_id: col_string(table, row, "host_id")?,
            case_id: col_string(table, row, "case_id")?,
            segment: col_string(table, row, "segment")?,
            slice_id: col_string(table, row, "slice_id")?,
            slice_bytes: col_u64(table, row, "slice_bytes")?,
            jit_cache_mode: col_string(table, row, "jit_cache_mode")?,
            arm: col_string(table, row, "arm")?,
            round: col_u32(table, row, "round")?,
            round_order: col_u32(table, row, "round_order")?,
            shell_wall_ms: parse_f64(col(table, row, "shell_wall_ms")?, "shell_wall_ms")?,
            arm_wall_ms: parse_f64(col(table, row, "arm_wall_ms")?, "arm_wall_ms")?,
            wall_ratio: col_opt_f64(table, row, "wall_ratio")?,
            shell_cpu_ms: parse_f64(col(table, row, "shell_cpu_ms")?, "shell_cpu_ms")?,
            arm_cpu_ms: parse_f64(col(table, row, "arm_cpu_ms")?, "arm_cpu_ms")?,
            cpu_ratio: col_opt_f64(table, row, "cpu_ratio")?,
            parity_ok: col_flag(table, row, "parity_ok")?,
            output_bytes: col_u64(table, row, "output_bytes")?,
            exit_code: col_i32(table, row, "exit_code")?,
            case_class: col_string(table, row, "case_class")?,
        })
    }
}

/// Render results rows as a TSV file body.
pub(crate) fn render_results(rows: &[ResultRow]) -> String {
    let headers: Vec<String> = RESULTS_COLUMNS
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    let body: Vec<Vec<String>> = rows.iter().map(ResultRow::to_fields).collect();
    crate::tsv::render_table(&headers, &body)
}

/// Render samples rows as a TSV file body.
pub(crate) fn render_samples(rows: &[SampleRow]) -> String {
    let headers: Vec<String> = SAMPLES_COLUMNS
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    let body: Vec<Vec<String>> = rows.iter().map(SampleRow::to_fields).collect();
    crate::tsv::render_table(&headers, &body)
}

/// Render `meta.tsv` from metadata.
pub(crate) fn render_meta(meta: &Meta) -> String {
    let table = meta.to_table();
    crate::tsv::render_table(&table.headers, &table.rows)
}

/// Parse `results.tsv` into rows.
#[cfg(test)]
pub(crate) fn parse_results(text: &str) -> Result<Vec<ResultRow>, String> {
    let table = Table::parse(text)?;
    table.require_headers(&RESULTS_COLUMNS)?;
    table
        .rows
        .iter()
        .map(|row| ResultRow::from_row(&table, row))
        .collect()
}

/// Parse `samples.tsv` into rows.
#[cfg(test)]
pub(crate) fn parse_samples(text: &str) -> Result<Vec<SampleRow>, String> {
    let table = Table::parse(text)?;
    table.require_headers(&SAMPLES_COLUMNS)?;
    table
        .rows
        .iter()
        .map(|row| SampleRow::from_row(&table, row))
        .collect()
}

/// Parse `meta.tsv` into metadata.
#[cfg(test)]
pub(crate) fn parse_meta(text: &str) -> Result<Meta, String> {
    let table = Table::parse(text)?;
    Meta::from_table(&table)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_result() -> ResultRow {
        ResultRow {
            schema_version: 1,
            run_id: "run-1".to_owned(),
            host_id: "host-1".to_owned(),
            case_id: "case-1".to_owned(),
            case_label: "case one".to_owned(),
            segment: "search_extraction".to_owned(),
            corpus_id: "corpus".to_owned(),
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
            load_after: Some(0.6),
            noisy: 0,
            plan_tier: "Tier 1".to_owned(),
            plan_parallel: "serial".to_owned(),
            plan_serial_reason: "jobs=1".to_owned(),
            plan_opaque: Some(0),
            plan_boundaries: Some(0),
            plan_raw: "Pipeline: x\n".to_owned(),
            notes: String::new(),
        }
    }

    #[test]
    fn result_row_round_trips_through_tsv() {
        let row = sample_result();
        let text = render_results(&[row.clone()]);
        let parsed = match parse_results(&text) {
            Ok(rows) => rows,
            Err(error) => panic!("parse failed: {error}"),
        };
        assert_eq!(parsed.len(), 1);
        let fields = parsed[0].to_fields();
        assert_eq!(fields, row.to_fields());
        assert_eq!(parsed[0].plan_raw, "Pipeline: x\n");
    }

    #[test]
    fn sample_row_round_trips_through_tsv() {
        let row = SampleRow {
            schema_version: 1,
            run_id: "run-1".to_owned(),
            host_id: "host-1".to_owned(),
            case_id: "case-1".to_owned(),
            segment: "search_extraction".to_owned(),
            slice_id: "xs".to_owned(),
            slice_bytes: 1024,
            jit_cache_mode: "none".to_owned(),
            arm: "pj_serial".to_owned(),
            round: 0,
            round_order: 1,
            shell_wall_ms: 10.5,
            arm_wall_ms: 5.25,
            wall_ratio: Some(2.0),
            shell_cpu_ms: 8.0,
            arm_cpu_ms: 4.0,
            cpu_ratio: Some(2.0),
            parity_ok: 1,
            output_bytes: 12,
            exit_code: 0,
            case_class: "headline".to_owned(),
        };
        let text = render_samples(&[row]);
        let parsed = match parse_samples(&text) {
            Ok(rows) => rows,
            Err(error) => panic!("parse failed: {error}"),
        };
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].round, 0);
        assert_eq!(parsed[0].wall_ratio, Some(2.0));
    }

    #[test]
    fn meta_round_trips_and_rejects_unknown_or_missing_keys() {
        let mut meta = Meta::new();
        for key in META_KEYS.iter().filter(|key| **key != "schema_version") {
            meta.set(key, "x");
        }
        meta.set("runs", "7");
        let text = render_meta(&meta);
        let parsed = match parse_meta(&text) {
            Ok(parsed) => parsed,
            Err(error) => panic!("parse failed: {error}"),
        };
        assert_eq!(parsed.get_u32("runs"), Ok(7));
        assert_eq!(parsed.get("host_id"), "x");
        let bad = Table::parse("key\tvalue\nschema_version\t1\nunknown\tx\n");
        assert!(matches!(bad, Ok(table) if Meta::from_table(&table).is_err()));
        let missing = Table::parse("key\tvalue\nschema_version\t1\n");
        assert!(matches!(missing, Ok(table) if Meta::from_table(&table).is_err()));
    }

    #[test]
    fn env_overrides_parse_and_reject_malformed() {
        assert_eq!(
            parse_env_overrides("LC_ALL=en_US.UTF-8;PIPEJOIN_JIT_FORCE_FAIL=1"),
            Ok(vec![
                ("LC_ALL".to_owned(), "en_US.UTF-8".to_owned()),
                ("PIPEJOIN_JIT_FORCE_FAIL".to_owned(), "1".to_owned()),
            ])
        );
        assert!(parse_env_overrides("NOT_AN_ASSIGNMENT").is_err());
        assert!(parse_env_overrides("=value").is_err());
        assert!(parse_env_overrides("").is_ok());
    }

    #[test]
    fn non_finite_numbers_are_rejected() {
        assert!(parse_opt_f64("NaN", "x").is_err());
        assert!(parse_opt_f64("inf", "x").is_err());
        assert!(parse_f64("-inf", "x").is_err());
        assert_eq!(parse_opt_f64("", "x"), Ok(None));
        assert_eq!(parse_opt_f64("1.25", "x"), Ok(Some(1.25)));
    }
}
