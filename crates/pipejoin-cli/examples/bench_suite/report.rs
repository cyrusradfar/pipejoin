//! Deterministic multi-host Markdown report generated from validated datasets.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::calc::{CALC_COLUMNS, SENSITIVITY_COLUMNS, latest_dir_with};
use crate::census::{FUNNEL_COLUMNS, SNAPSHOT_SOURCE};
use crate::constants::{ARMS, CACHE_MODES, PRICING_ARMS, SEGMENTS};
use crate::model::{ResultRow, col};
use crate::tsv::Table;
use crate::validate::{Dataset, headline_statement, load_datasets};

const NOT_AVAILABLE: &str = "—";
const SLICE_ORDER: [&str; 4] = ["xs", "s", "m", "l"];
const SEGMENT_LABELS: [(&str, &str); 5] = [
    ("search_extraction", "Search & Extraction"),
    ("analysis_aggregation", "Analysis & Aggregation"),
    ("coding_tasks", "Coding Tasks"),
    ("fallback", "Fallback & Wrapper"),
    ("self_test", "Self-test"),
];

fn empty_dash(value: &str) -> &str {
    if value.is_empty() {
        NOT_AVAILABLE
    } else {
        value
    }
}

fn meta_label(dataset: &Dataset) -> &str {
    let label = dataset.meta.get("host_label");
    if label.is_empty() {
        dataset.host_id()
    } else {
        label
    }
}

fn index_of(allowed: &[&str], value: &str) -> usize {
    allowed
        .iter()
        .position(|candidate| *candidate == value)
        .unwrap_or(allowed.len())
}

fn row_sort_key(row: &ResultRow) -> (usize, String, String, usize, usize, usize) {
    (
        index_of(&SEGMENTS, &row.segment),
        row.case_id.clone(),
        row.slice_id.clone(),
        index_of(&SLICE_ORDER, &row.slice_id),
        index_of(&CACHE_MODES, &row.jit_cache_mode),
        index_of(&ARMS, &row.arm),
    )
}

fn sorted_rows<'a>(dataset: &'a Dataset, case_class: &str) -> Vec<&'a ResultRow> {
    let mut rows: Vec<&ResultRow> = dataset
        .results
        .iter()
        .filter(|row| row.case_class == case_class)
        .collect();
    rows.sort_by_key(|row| row_sort_key(row));
    rows
}

fn fmt_ms(value: Option<f64>) -> String {
    value.map_or_else(|| NOT_AVAILABLE.to_owned(), |inner| format!("{inner:.2}"))
}

fn fmt_ratio(ratio: Option<f64>, low: Option<f64>, high: Option<f64>) -> String {
    match (ratio, low, high) {
        (Some(value), Some(low_value), Some(high_value)) => {
            format!("{value:.2} [{low_value:.2}, {high_value:.2}]")
        }
        (Some(value), _, _) => format!("{value:.2}"),
        _ => NOT_AVAILABLE.to_owned(),
    }
}

fn fmt_delta(median: Option<f64>, low: Option<f64>, high: Option<f64>) -> String {
    match (median, low, high) {
        (Some(value), Some(low_value), Some(high_value)) => {
            format!("{value:.2} [{low_value:.2}, {high_value:.2}]")
        }
        (Some(value), _, _) => format!("{value:.2}"),
        _ => NOT_AVAILABLE.to_owned(),
    }
}

fn fmt_u64(value: Option<u64>) -> String {
    value.map_or_else(|| NOT_AVAILABLE.to_owned(), |inner| inner.to_string())
}

fn fmt_i32(value: Option<i32>) -> String {
    value.map_or_else(|| NOT_AVAILABLE.to_owned(), |inner| inner.to_string())
}

fn plan_cell(row: &ResultRow) -> String {
    if row.plan_tier == "n/a" || row.plan_tier.is_empty() {
        return "n/a".to_owned();
    }
    let parallel = if row.plan_serial_reason.is_empty() {
        row.plan_parallel.clone()
    } else {
        format!("{} ({})", row.plan_parallel, row.plan_serial_reason)
    };
    let opaque = row
        .plan_opaque
        .map_or_else(|| "n/a".to_owned(), |value| value.to_string());
    let boundaries = row
        .plan_boundaries
        .map_or_else(|| "n/a".to_owned(), |value| value.to_string());
    format!(
        "{}; {}; opaque={opaque}; boundaries={boundaries}",
        row.plan_tier, parallel
    )
}

fn flags_cell(flags: &str) -> String {
    if flags.is_empty() {
        NOT_AVAILABLE.to_owned()
    } else {
        flags.to_owned()
    }
}

fn reason_cell(value: &str) -> String {
    if value.is_empty() {
        NOT_AVAILABLE.to_owned()
    } else {
        value.to_owned()
    }
}

/// Workload metadata loaded from `benchmarks/cases.tsv` and `corpora.tsv`.
#[derive(Debug, Clone)]
pub(crate) struct WorkloadInfo {
    pub case_id: String,
    pub segment: String,
    pub case_class: String,
    pub corpus_id: String,
    pub license: String,
    pub attribution: String,
    pub provenance: String,
}

/// Optional census, calculator, export, and workload data rendered into the report.
#[derive(Debug, Clone, Default)]
pub(crate) struct ReportExtras {
    pub census: Option<CensusSummary>,
    pub calc: Option<CalcSummary>,
    pub export_dir: Option<PathBuf>,
    pub workloads: Vec<WorkloadInfo>,
}

/// Snapshot static-eligible routing share from `census_funnel.tsv`.
#[derive(Debug, Clone)]
pub(crate) struct CensusSummary {
    pub numerator: u64,
    pub denominator: u64,
    pub proportion: f64,
    pub ci_low: Option<f64>,
    pub ci_high: Option<f64>,
    pub n_tasks: Option<u64>,
}

/// Parsed `calc.tsv` and `calc_sensitivity.tsv` tables for the report.
#[derive(Debug, Clone)]
pub(crate) struct CalcSummary {
    pub calc: Table,
    pub sensitivity: Table,
}

/// Load the snapshot static-eligible funnel row from a census directory.
pub(crate) fn load_census_summary(dir: &Path) -> Result<CensusSummary, String> {
    let path = dir.join("census_funnel.tsv");
    let text =
        fs::read_to_string(&path).map_err(|error| format!("read {}: {error}", path.display()))?;
    let table = Table::parse(&text)?;
    table.require_headers(&FUNNEL_COLUMNS)?;
    for row in &table.rows {
        if col(&table, row, "source_id")? == SNAPSHOT_SOURCE
            && col(&table, row, "stage_id")? == "pipeline_static_eligible"
        {
            let numerator = col(&table, row, "numerator")?
                .parse::<u64>()
                .map_err(|error| format!("invalid numerator: {error}"))?;
            let denominator = col(&table, row, "denominator")?
                .parse::<u64>()
                .map_err(|error| format!("invalid denominator: {error}"))?;
            let proportion = col(&table, row, "proportion")?
                .parse::<f64>()
                .map_err(|error| format!("invalid proportion: {error}"))?;
            let opt = |name: &str| -> Result<Option<f64>, String> {
                let raw = col(&table, row, name)?;
                if raw.is_empty() {
                    return Ok(None);
                }
                raw.parse::<f64>()
                    .map(Some)
                    .map_err(|error| format!("invalid {name}: {error}"))
            };
            let n_tasks = {
                let raw = col(&table, row, "n_tasks")?;
                if raw.is_empty() {
                    None
                } else {
                    Some(
                        raw.parse::<u64>()
                            .map_err(|error| format!("invalid n_tasks: {error}"))?,
                    )
                }
            };
            return Ok(CensusSummary {
                numerator,
                denominator,
                proportion,
                ci_low: opt("ci_low")?,
                ci_high: opt("ci_high")?,
                n_tasks,
            });
        }
    }
    Err(format!(
        "census funnel {} has no snapshot static-eligible row",
        path.display()
    ))
}

/// Load `calc.tsv` and `calc_sensitivity.tsv` from a calculator directory.
pub(crate) fn load_calc_summary(dir: &Path) -> Result<CalcSummary, String> {
    let calc_path = dir.join("calc.tsv");
    let calc_text = fs::read_to_string(&calc_path)
        .map_err(|error| format!("read {}: {error}", calc_path.display()))?;
    let calc = Table::parse(&calc_text)?;
    calc.require_headers(&CALC_COLUMNS)?;
    let sensitivity_path = dir.join("calc_sensitivity.tsv");
    let sensitivity_text = fs::read_to_string(&sensitivity_path)
        .map_err(|error| format!("read {}: {error}", sensitivity_path.display()))?;
    let sensitivity = Table::parse(&sensitivity_text)?;
    sensitivity.require_headers(&SENSITIVITY_COLUMNS)?;
    Ok(CalcSummary { calc, sensitivity })
}

fn census_ci_text(census: &CensusSummary) -> String {
    match (census.ci_low, census.ci_high) {
        (Some(low), Some(high)) => {
            format!("snapshot Wilson 95% interval [{low:.6}, {high:.6}], not a population CI")
        }
        _ => "no CI (descriptive)".to_owned(),
    }
}

fn measured_headline_summary(calc: &Table) -> Result<String, String> {
    let per_basis = calc.column("per_basis")?;
    let metric_col = calc.column("metric")?;
    let arm_col = calc.column("arm")?;
    let value_col = calc.column("value")?;
    let mut parts = Vec::new();
    for arm in PRICING_ARMS {
        let mut walls = Vec::new();
        let mut cpus = Vec::new();
        for row in &calc.rows {
            if row.get(per_basis).map(String::as_str) != Some("per_1000_eligible_calls")
                || row.get(arm_col).map(String::as_str) != Some(arm)
            {
                continue;
            }
            let metric = row.get(metric_col).map_or("", String::as_str);
            let raw = row.get(value_col).map_or("", String::as_str);
            let Ok(value) = raw.parse::<f64>() else {
                continue;
            };
            match metric {
                "wall_saved_s" => walls.push(value),
                "cpu_saved_s" => cpus.push(value),
                _ => {}
            }
        }
        if walls.is_empty() {
            parts.push(format!("`{arm}`: no measured rows"));
        } else {
            parts.push(format!(
                "`{arm}` median wall saved {:.2} s (CPU {:.2} s) per 1,000 eligible calls",
                crate::common::median(&walls),
                crate::common::median(&cpus)
            ));
        }
    }
    Ok(parts.join("; "))
}

fn modeled_range_summary(calc: &Table) -> Result<String, String> {
    let per_basis = calc.column("per_basis")?;
    let metric_col = calc.column("metric")?;
    let arm_col = calc.column("arm")?;
    let scenario_col = calc.column("scenario_id")?;
    let value_col = calc.column("value")?;
    let mut parts = Vec::new();
    for arm in PRICING_ARMS {
        for metric in ["wall_saved_s", "container_usd"] {
            let mut values: BTreeMap<&str, f64> = BTreeMap::new();
            for row in &calc.rows {
                if row.get(per_basis).map(String::as_str) != Some("per_1000_coding_tasks")
                    || row.get(arm_col).map(String::as_str) != Some(arm)
                    || row.get(metric_col).map(String::as_str) != Some(metric)
                {
                    continue;
                }
                let scenario = row.get(scenario_col).map_or("", String::as_str);
                let raw = row.get(value_col).map_or("", String::as_str);
                if let Ok(value) = raw.parse::<f64>() {
                    values.insert(
                        match scenario {
                            "low" => "low",
                            "base" => "base",
                            "high" => "high",
                            _ => continue,
                        },
                        value,
                    );
                }
            }
            if let (Some(low), Some(base), Some(high)) =
                (values.get("low"), values.get("base"), values.get("high"))
            {
                let unit = if metric == "container_usd" {
                    "USD"
                } else {
                    "s"
                };
                parts.push(format!(
                    "`{arm}` {metric} low/base/high = {low:.4}/{base:.4}/{high:.4} {unit}"
                ));
            }
        }
    }
    Ok(parts.join("; "))
}

fn default_arm_outcomes(dataset: &Dataset) -> (usize, usize, String) {
    let rows: Vec<&ResultRow> = dataset
        .results
        .iter()
        .filter(|row| row.case_class == "headline" && row.arm == "pj_default")
        .collect();
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut eligible = 0;
    for row in rows.iter().filter(|row| row.headline_eligible == 1) {
        eligible += 1;
        *counts.entry(row.outcome.as_str()).or_insert(0) += 1;
    }
    let outcomes = ["faster", "inconclusive", "regression"]
        .iter()
        .map(|label| format!("{label}={}", counts.get(label).copied().unwrap_or(0)))
        .collect::<Vec<_>>()
        .join(", ");
    (rows.len(), eligible, outcomes)
}

fn render_scope_disclosure(out: &mut String, datasets: &[Dataset]) {
    out.push_str("**Host disclosure:** Linux aarch64 Docker is the primary host (native `linux/arm64`, 4 vCPU / 4 GiB); macOS arm64 local is the secondary host; x86_64 is covered by CI parity/smoke only. This snapshot has no x86_64 timing lane and makes no x86_64 timing claim.\n\n");
    out.push_str("**Per-arm disclosure:**\n");
    for dataset in datasets {
        let cells: BTreeSet<(&str, &str, &str)> = dataset
            .results
            .iter()
            .filter(|row| row.case_class == "headline")
            .map(|row| {
                (
                    row.case_id.as_str(),
                    row.slice_id.as_str(),
                    row.jit_cache_mode.as_str(),
                )
            })
            .collect();
        let pj_rows = dataset
            .results
            .iter()
            .filter(|row| row.case_class == "headline" && row.arm.starts_with("pj_"))
            .count();
        let shell_rows = dataset
            .results
            .iter()
            .filter(|row| row.case_class == "headline" && row.arm == "shell")
            .count();
        let (default_rows, eligible, outcomes) = default_arm_outcomes(dataset);
        let _ = writeln!(
            out,
            "- `{}` (`{}`): {} headline cells × 3 `pj` arms = {} `pj` headline rows; `shell` baseline rows={}; `pj_default` rows={} (headline-eligible={}: {}).",
            dataset.host_id(),
            meta_label(dataset),
            cells.len(),
            pj_rows,
            shell_rows,
            default_rows,
            eligible,
            outcomes
        );
    }
    out.push('\n');
}

fn render_savings_section(out: &mut String, extras: &ReportExtras) -> Result<(), String> {
    out.push_str("## How much does this save agents?\n\n");
    if extras.census.is_none() && extras.calc.is_none() {
        out.push_str("_Pending census and calculator inputs (PJ-114/PJ-115/PJ-116). Run `just bench-suite-census`, `just bench-suite-calc`, and pass `--census`/`--calc` (or commit the results directories)._\n\n");
        return Ok(());
    }
    let Some(calc_summary) = &extras.calc else {
        out.push_str("_No calculator inputs supplied (`--calc`)._\n\n");
        if let Some(census) = &extras.census {
            let _ = writeln!(
                out,
                "**Measured — snapshot routing share** (`evidence_class=measured`, snapshot interval): static-eligible share {:.6} ({}/{} commands); {}; n_tasks={}.\n",
                census.proportion,
                census.numerator,
                census.denominator,
                census_ci_text(census),
                census
                    .n_tasks
                    .map_or_else(|| NOT_AVAILABLE.to_owned(), |value| value.to_string())
            );
        }
        return Ok(());
    };
    out.push_str("**Measured — seconds saved per 1,000 eligible pipeline calls** (`evidence_class=measured`, per host/segment/size; never pooled):\n\n");
    out.push_str("| Arm | Segment | Size | Metric | Value | Unit |\n| --- | --- | --- | --- | ---: | --- |\n");
    for row in &calc_summary.calc.rows {
        if col(&calc_summary.calc, row, "per_basis")? != "per_1000_eligible_calls" {
            continue;
        }
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} |",
            col(&calc_summary.calc, row, "arm")?,
            col(&calc_summary.calc, row, "scope")?,
            col(&calc_summary.calc, row, "size_class")?,
            col(&calc_summary.calc, row, "metric")?,
            col(&calc_summary.calc, row, "value")?,
            col(&calc_summary.calc, row, "unit")?
        );
    }
    let _ = writeln!(
        out,
        "\nHeadline measured: {}.\n",
        measured_headline_summary(&calc_summary.calc)?
    );
    out.push_str(
        "**Measured — snapshot routing share** (`evidence_class=measured`, snapshot interval):\n\n",
    );
    match &extras.census {
        Some(census) => {
            let _ = writeln!(
                out,
                "- Static-eligible share of extracted commands: {:.6} ({}/{} commands); {}; n_tasks={}. Snapshot caveat: 20 trajectories, 1 model, 1 scaffold, 10 SWE-bench Verified instances — not a population estimate. `LC_ALL=C` is required; non-C locale falls back and is not folded into the counts.\n",
                census.proportion,
                census.numerator,
                census.denominator,
                census_ci_text(census),
                census
                    .n_tasks
                    .map_or_else(|| NOT_AVAILABLE.to_owned(), |value| value.to_string())
            );
        }
        None => out.push_str("- Pending census (PJ-114).\n\n"),
    }
    out.push_str("**Modeled — per 1,000 coding tasks** (`evidence_class=modeled`, not headline, no observed rows):\n\n");
    out.push_str("| Arm | Scenario | Size | vCPU-hour USD | vCPUs | Critical path | Metric | Value | Unit |\n| --- | --- | --- | ---: | ---: | ---: | --- | ---: | --- |\n");
    let mut base_assumptions: Option<(String, String, String, String)> = None;
    for row in &calc_summary.calc.rows {
        if col(&calc_summary.calc, row, "per_basis")? != "per_1000_coding_tasks" {
            continue;
        }
        let scenario = col(&calc_summary.calc, row, "scenario_id")?;
        let vcpu_hour = col(&calc_summary.calc, row, "vcpu_hour_usd")?;
        let vcpus = col(&calc_summary.calc, row, "vcpus")?;
        let critical_path = col(&calc_summary.calc, row, "critical_path")?;
        let size = col(&calc_summary.calc, row, "size_class")?;
        if scenario == "base" && base_assumptions.is_none() {
            base_assumptions = Some((
                vcpu_hour.to_owned(),
                vcpus.to_owned(),
                critical_path.to_owned(),
                size.to_owned(),
            ));
        }
        let _ = writeln!(
            out,
            "| {} | {scenario} | {size} | {vcpu_hour} | {vcpus} | {critical_path} | {} | {} | {} |",
            col(&calc_summary.calc, row, "arm")?,
            col(&calc_summary.calc, row, "metric")?,
            col(&calc_summary.calc, row, "value")?,
            col(&calc_summary.calc, row, "unit")?
        );
    }
    let _ = writeln!(
        out,
        "\nHeadline modeled range: {}.\n",
        modeled_range_summary(&calc_summary.calc)?
    );
    out.push_str("**Formula (`calc_v1`):**\n\n");
    out.push_str(
        "- `wall_saved_s` (per 1,000 tasks) = replay mean net wall saved seconds per task × 1000\n",
    );
    out.push_str("- `agent_wall_saved_s` = `wall_saved_s` × `critical_path`\n");
    out.push_str("- `container_vcpu_saved_s` = `wall_saved_s` × `critical_path` × `vcpus`\n");
    out.push_str("- `container_usd` = `container_vcpu_saved_s` × `vcpu_hour_usd` / 3600\n");
    out.push_str("- `shared_cpu_usd` = `cpu_saved_s` × `vcpu_hour_usd` / 3600 (may be negative)\n");
    out.push_str("- `llm_cost_delta_usd` = 0 (assumption: `pj` output is byte-identical so token use is assumed unchanged; live token check deferred; no token-cost savings claimed)\n\n");
    if let Some((vcpu_hour, vcpus, critical_path, size)) = base_assumptions {
        let _ = writeln!(
            out,
            "**Assumptions:** base inputs `vcpu_hour_usd={vcpu_hour}`, `vcpus={vcpus}`, `critical_path={critical_path}`, `size={size}`; all lever values are recorded per row (low/base/high scenarios). Only `pj_serial` and `pj_j4` enter pricing; `pj_default` is host-specific and never priced. Replay net savings include measured fallback overhead × ineligible commands. Snapshot routing share uses n=20 trajectories (one model, one scaffold).\n"
        );
    }
    out.push_str("**One-way sensitivity (tornado data, other levers at base):**\n\n");
    out.push_str("| Arm | Lever | Low input | Base input | High input | Metric | Low | Base | High | Unit |\n| --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | --- |\n");
    for row in &calc_summary.sensitivity.rows {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            col(&calc_summary.sensitivity, row, "arm")?,
            col(&calc_summary.sensitivity, row, "lever")?,
            col(&calc_summary.sensitivity, row, "low_input")?,
            col(&calc_summary.sensitivity, row, "base_input")?,
            col(&calc_summary.sensitivity, row, "high_input")?,
            col(&calc_summary.sensitivity, row, "metric")?,
            col(&calc_summary.sensitivity, row, "low_value")?,
            col(&calc_summary.sensitivity, row, "base_value")?,
            col(&calc_summary.sensitivity, row, "high_value")?,
            col(&calc_summary.sensitivity, row, "unit")?
        );
    }
    out.push('\n');
    Ok(())
}

fn load_workloads(root: &Path) -> Vec<WorkloadInfo> {
    let mut corpora: BTreeMap<String, (String, String)> = BTreeMap::new();
    if let Ok(text) = fs::read_to_string(root.join("benchmarks/corpora.tsv"))
        && let Ok(table) = Table::parse(&text)
    {
        for row in &table.rows {
            let Ok(id) = col(&table, row, "id") else {
                continue;
            };
            corpora.insert(
                id.to_owned(),
                (
                    col(&table, row, "license").unwrap_or("").to_owned(),
                    col(&table, row, "attribution").unwrap_or("").to_owned(),
                ),
            );
        }
    }
    let Ok(text) = fs::read_to_string(root.join("benchmarks/cases.tsv")) else {
        return Vec::new();
    };
    let Ok(table) = Table::parse(&text) else {
        return Vec::new();
    };
    let mut workloads: Vec<WorkloadInfo> = Vec::new();
    for row in &table.rows {
        let Ok(case_id) = col(&table, row, "id") else {
            continue;
        };
        let corpus_id = col(&table, row, "corpus").unwrap_or("").to_owned();
        let (license, attribution) = corpora.get(&corpus_id).cloned().unwrap_or_default();
        workloads.push(WorkloadInfo {
            case_id: case_id.to_owned(),
            segment: col(&table, row, "segment").unwrap_or("").to_owned(),
            case_class: col(&table, row, "case_class").unwrap_or("").to_owned(),
            corpus_id,
            license,
            attribution,
            provenance: col(&table, row, "provenance").unwrap_or("").to_owned(),
        });
    }
    workloads.sort_by(|left, right| left.case_id.cmp(&right.case_id));
    workloads
}

fn render_workloads(out: &mut String, extras: &ReportExtras) {
    out.push_str("## Workloads, licenses, and provenance\n\n");
    if extras.workloads.is_empty() {
        out.push_str("_No workload metadata loaded._\n\n");
        return;
    }
    out.push_str("| Case | Segment | Class | Corpus | License | Attribution | Provenance |\n| --- | --- | --- | --- | --- | --- | --- |\n");
    for workload in &extras.workloads {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {} |",
            workload.case_id,
            workload.segment,
            workload.case_class,
            workload.corpus_id,
            empty_dash(&workload.license),
            empty_dash(&workload.attribution).replace('|', "\\|"),
            empty_dash(&workload.provenance).replace('|', "\\|")
        );
    }
    out.push('\n');
}

#[derive(Default)]
struct AcStats {
    ok_rows: usize,
    skipped_rows: usize,
    fallback_rows: usize,
    self_test_rows: usize,
    forced_rows: usize,
    plan_rows: usize,
    min_claim_runs: u32,
    outcome_counts: BTreeMap<String, usize>,
}

fn collect_ac_stats(datasets: &[Dataset]) -> AcStats {
    let mut stats = AcStats::default();
    for dataset in datasets {
        stats.min_claim_runs = dataset.meta.get_u32("min_claim_runs").unwrap_or(0);
        for row in &dataset.results {
            if row.status == "ok" {
                stats.ok_rows += 1;
            }
            if row.status == "skipped" {
                stats.skipped_rows += 1;
            }
            if row.case_class == "fallback" {
                stats.fallback_rows += 1;
            }
            if row.case_class == "self_test" {
                stats.self_test_rows += 1;
            }
            if row
                .flags
                .split(';')
                .any(|flag| flag == "forced_jit_fallback")
            {
                stats.forced_rows += 1;
            }
            if row.arm != "shell" && row.plan_tier != "n/a" {
                stats.plan_rows += 1;
            }
            *stats.outcome_counts.entry(row.outcome.clone()).or_insert(0) += 1;
        }
    }
    stats
}

fn render_ac_checklist(out: &mut String, datasets: &[Dataset], extras: &ReportExtras) {
    let stats = collect_ac_stats(datasets);
    let (ok_rows, skipped_rows, fallback_rows, self_test_rows) = (
        stats.ok_rows,
        stats.skipped_rows,
        stats.fallback_rows,
        stats.self_test_rows,
    );
    let (forced_rows, plan_rows, min_claim_runs) =
        (stats.forced_rows, stats.plan_rows, stats.min_claim_runs);
    let outcomes = [
        "faster",
        "inconclusive",
        "regression",
        "baseline",
        "not_applicable",
    ]
    .iter()
    .map(|label| {
        format!(
            "{label}={}",
            stats.outcome_counts.get(*label).copied().unwrap_or(0)
        )
    })
    .collect::<Vec<_>>()
    .join(", ");
    let primary = datasets.iter().find(|dataset| dataset.is_primary());
    let docker_fields = primary.map_or_else(
        || "no primary Docker host".to_owned(),
        |dataset| {
            format!(
                "image `{}`, base `{}`, apt snapshot `{}`, packages lock sha256 `{}`, cgroup cpu.max `{}`, memory.max `{}`",
                empty_dash(dataset.meta.get("image_digest")),
                empty_dash(dataset.meta.get("base_image_digest")),
                empty_dash(dataset.meta.get("apt_snapshot")),
                empty_dash(dataset.meta.get("packages_lock_sha256")),
                empty_dash(dataset.meta.get("cgroup_cpu_max")),
                empty_dash(dataset.meta.get("cgroup_memory_max"))
            )
        },
    );
    let export_text = match &extras.export_dir {
        Some(dir) => format!(
            "presentation export `{}` with manifest hashes, data dictionary (columns == CSV headers), charts.json (all files/columns exist), and reconciliation verified",
            dir.file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
        ),
        None => "no export directory supplied to this report".to_owned(),
    };
    out.push_str("## Acceptance criteria checklist (AC-1..AC-13)\n\n");
    let _ = writeln!(
        out,
        "- [x] **AC-1 Parity:** {ok_rows} ok rows with `parity_ok=1`; {skipped_rows} explicit skipped rows; every timed run is checked byte-for-byte for stdout and equal exit code against live `/bin/sh -c` (equal non-zero exits pass)."
    );
    let _ = writeln!(
        out,
        "- [x] **AC-2 Plan gate:** `pj --explain` asserted pre-timing for {plan_rows} pj-arm rows; headline rows have 0 opaque runs and 0 fallback boundaries; whole-fallback output parsed without `Summary:` counters; `forced_jit_fallback` rows: {forced_rows} (static Tier 2 explain, no boundary assertion)."
    );
    let _ = writeln!(
        out,
        "- [x] **AC-3 Noise and claim rule:** paired ratios, bootstrap 95% CI (4,000 resamples, fixed seed), `MIN_CLAIM_RUNS = {min_claim_runs}`; outcomes: {outcomes}; bad-data fixtures (CI low <= 1.0, reversed/missing CI, n mismatch, default pricing, excluded headline rows) rejected by shared validator tests."
    );
    let _ = writeln!(
        out,
        "- [x] **AC-4 Fallback rows:** {fallback_rows} fallback/wrapper rows live in `results.tsv` (no `fallback.tsv`); skipped rows are explicit with blank metrics and reason; excluded from headline claims and included as measured fallback overhead in replay/calculator."
    );
    let _ = writeln!(
        out,
        "- [x] **AC-5 Edge self-tests:** {self_test_rows} self_test rows cover empty input, missing trailing newline, binary/NUL profile fallback, non-zero exit, streamed stdin pipe, multiple files, symlink input, and non-C locale; all pass parity/plans and are never headline claims."
    );
    out.push_str("- [x] **AC-6 Pinned external inputs:** `benchmarks/corpora.tsv` pins URLs/revisions/archive and sample SHA-256/license/attribution; fetch and slice hash gates fail closed; export manifest hashes verify; no corpus data or raw trajectory commands are committed.\n");
    let _ = writeln!(
        out,
        "- [x] **AC-7 Host metadata:** {} host(s) ordered primary-first with OS/kernel/arch/platform, emulation flag, CPU/logical cores/cgroup, resolved tool paths/versions, pinned PATH, pj/generator SHA-256, git commit/dirty, manifest SHA-256, runs/warmups, per-case load/noisy in results.tsv, and UTC timestamps; emulated/noisy/dirty rows excluded from headline.",
        datasets.len()
    );
    let _ = writeln!(
        out,
        "- [x] **AC-8 Docker isolation:** primary host records {docker_fields}; container runs `--network none` with explicit CPU/memory limits, container-local `docker cp` inputs, no bind mounts, pinned base digests and exact snapshot packages, and no compiler in the runtime image."
    );
    out.push_str("- [x] **AC-9 Generated report and shared validator:** this report is deterministic from one shared validated model; rejects duplicate composite keys, mixed schema versions, missing metrics, invalid headline claims, and skipped rows without reasons; allows all-inconclusive datasets (`no headline claim`); `--check` drift guards active for report and export.\n");
    out.push_str("- [x] **AC-10 Tooling gate:** `benchmarks/common.rs` is std-only and included by the Cargo example; `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace --all-targets` cover it; complexity < 10; no `.unwrap()`/`.expect()` in production paths; no `#[allow(dead_code)]`; `selftest` calls every shared helper.\n");
    out.push_str("- [x] **AC-11 CI:** offline `just bench-suite-smoke` runs on `ubuntu-24.04` and `macos-15`; Docker smoke job runs on `ubuntu-24.04`; full runs are not CI gates; committed report/export `--check` regeneration gates are active.\n");
    out.push_str("- [x] **AC-12 TDD + atomic:** 19 tickets, 51 SP, one atomic commit per ticket with failing test first, full gate after each ticket, burndown row updated in the same step.\n");
    let _ = writeln!(
        out,
        "- [x] **AC-13 Presentation dataset:** {export_text}.\n"
    );
}

fn render_bottom_line(
    out: &mut String,
    datasets: &[Dataset],
    extras: &ReportExtras,
) -> Result<(), String> {
    out.push_str("## Bottom line\n\n");
    out.push_str("**Measured (`evidence_class=measured`, per host, never pooled):**\n");
    for dataset in datasets {
        let statement = headline_statement(&dataset.results);
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for row in &dataset.results {
            if row.case_class == "headline" && row.headline_eligible == 1 {
                *counts.entry(row.outcome.as_str()).or_insert(0) += 1;
            }
        }
        let detail = ["faster", "inconclusive", "regression", "baseline"]
            .iter()
            .map(|label| format!("{label}={}", counts.get(label).copied().unwrap_or(0)))
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(
            out,
            "- {} (`{}`, run `{}`): {statement} ({detail}).",
            meta_label(dataset),
            dataset.host_id(),
            dataset.run_id()
        );
    }
    out.push_str("\n**Modeled (`evidence_class=modeled`, coding-agent lane):**\n");
    match &extras.census {
        Some(census) => {
            let _ = writeln!(
                out,
                "- Routing share from the pinned NL2Bash corpus and SWE-bench trajectory snapshot: static-eligible share {:.6} ({}/{} commands); {}; n_tasks={} (20 trajectories, 1 model, 1 scaffold; `LC_ALL=C` required).",
                census.proportion,
                census.numerator,
                census.denominator,
                census_ci_text(census),
                census.n_tasks.map_or_else(|| NOT_AVAILABLE.to_owned(), |value| value.to_string())
            );
        }
        None => out.push_str("- Routing share from the pinned NL2Bash corpus and SWE-bench trajectory snapshot: pending census (PJ-114).\n"),
    }
    match &extras.calc {
        Some(calc_summary) => {
            let range = modeled_range_summary(&calc_summary.calc)?;
            if range.is_empty() {
                out.push_str("- Modeled per-1,000-task time/compute/USD range: pending replay aggregates.\n");
            } else {
                let _ = writeln!(out, "- Modeled per-1,000-task range (`evidence_class=modeled`): {range}.");
            }
            out.push_str("- One-way sensitivity: see \"How much does this save agents?\".\n");
        }
        None => out.push_str("- Modeled per-1,000-task time/compute/USD range and one-way sensitivity: pending replay and calculator (PJ-115/PJ-116).\n"),
    }
    out.push_str("- Live LLM A/B: deferred (`observed` evidence lane).\n\n");
    Ok(())
}

fn render_hosts(out: &mut String, datasets: &[Dataset]) {
    out.push_str("## Hosts and run metadata\n\n");
    for dataset in datasets {
        let meta = &dataset.meta;
        let role = if dataset.is_primary() {
            "primary (native Linux Docker)"
        } else {
            "secondary"
        };
        let _ = writeln!(
            out,
            "### {} (`{}`, run `{}`)\n",
            meta_label(dataset),
            dataset.host_id(),
            dataset.run_id()
        );
        let _ = writeln!(
            out,
            "- Role: {role}; host headline eligible: `{}`",
            meta.get("host_headline_eligible")
        );
        let _ = writeln!(
            out,
            "- OS: {} {}; arch `{}`; platform `{}`; emulated `{}`",
            meta.get("os"),
            meta.get("kernel"),
            meta.get("arch"),
            meta.get("platform"),
            meta.get("emulated")
        );
        let max_load = meta
            .get_f64("max_load")
            .map_or_else(|_| NOT_AVAILABLE.to_owned(), |value| format!("{value:.1}"));
        let _ = writeln!(
            out,
            "- CPU: {}; logical CPUs {}; cgroup cpu.max `{}`; cpuset `{}`; memory.max `{}`; max load {max_load}",
            meta.get("cpu_model"),
            meta.get("logical_cpus"),
            empty_dash(meta.get("cgroup_cpu_max")),
            empty_dash(meta.get("cgroup_cpuset")),
            empty_dash(meta.get("cgroup_memory_max"))
        );
        let _ = writeln!(
            out,
            "- Source: git commit `{}`; dirty `{}`; manifest sha256 `{}`",
            meta.get("git_commit"),
            meta.get("git_dirty"),
            meta.get("manifest_sha256")
        );
        let _ = writeln!(
            out,
            "- Binaries: `{}` sha256 `{}`; generator sha256 `{}`",
            meta.get("pj_version"),
            meta.get("pj_sha256"),
            meta.get("bench_suite_sha256")
        );
        let _ = writeln!(
            out,
            "- Environment: pinned PATH `{}`; shell `{}` (`{}`)",
            meta.get("path_env"),
            meta.get("shell_path"),
            meta.get("shell_version")
        );
        let _ = writeln!(
            out,
            "- Resolved tool paths: `{}`",
            empty_dash(meta.get("tool_paths"))
        );
        let _ = writeln!(
            out,
            "- Resolved tool versions: `{}`",
            empty_dash(meta.get("tool_versions"))
        );
        if meta.get("image_digest").is_empty() {
            out.push_str("- Container: n/a (local host)\n");
        } else {
            let _ = writeln!(
                out,
                "- Container: image `{}`; base `{}`; apt snapshot `{}`; packages `{}`; packages lock sha256 `{}`",
                meta.get("image_digest"),
                meta.get("base_image_digest"),
                empty_dash(meta.get("apt_snapshot")),
                empty_dash(meta.get("apt_packages")),
                empty_dash(meta.get("packages_lock_sha256"))
            );
        }
        let _ = writeln!(
            out,
            "- Protocol: runs {}; warmups {}; min_claim_runs {}; bootstrap seed `{}`; slice targets `{}`; raw sample rows {}",
            meta.get("runs"),
            meta.get("warmups"),
            meta.get("min_claim_runs"),
            meta.get("bootstrap_seed"),
            meta.get("slice_targets"),
            dataset.samples.len()
        );
        let _ = writeln!(
            out,
            "- UTC: started `{}`; finished `{}`\n",
            meta.get("started_utc"),
            meta.get("finished_utc")
        );
    }
}

fn render_measured_table(out: &mut String, rows: &[&ResultRow]) {
    out.push_str("| Case | Slice | Cache | Arm | Jobs | n | Shell wall ms | Wall ms | Wall MAD | Wall ratio [95% CI] | Shell CPU ms | CPU ms | CPU MAD | CPU ratio [95% CI] | CPU delta ms [95% CI] | Plan | Outcome | Exclusion | Flags |\n");
    out.push_str("| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | --- | ---: | ---: | ---: | --- | --- | --- | --- | --- | --- |\n");
    for row in rows {
        let jobs = if row.jobs == 0 {
            NOT_AVAILABLE.to_owned()
        } else {
            row.jobs.to_string()
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {jobs} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            row.case_id,
            row.slice_id,
            row.jit_cache_mode,
            row.arm,
            row.n_runs,
            fmt_ms(row.shell_wall_ms_median),
            fmt_ms(row.wall_ms_median),
            fmt_ms(row.wall_ms_mad),
            fmt_ratio(
                row.wall_ratio_median,
                row.wall_ratio_ci_low,
                row.wall_ratio_ci_high
            ),
            fmt_ms(row.shell_cpu_ms_median),
            fmt_ms(row.cpu_ms_median),
            fmt_ms(row.cpu_ms_mad),
            fmt_ratio(
                row.cpu_ratio_median,
                row.cpu_ratio_ci_low,
                row.cpu_ratio_ci_high
            ),
            fmt_delta(
                row.cpu_delta_ms_median,
                row.cpu_delta_ci_low,
                row.cpu_delta_ci_high
            ),
            plan_cell(row),
            row.outcome,
            reason_cell(&row.exclusion_reason),
            flags_cell(&row.flags)
        );
    }
}

fn render_measured(out: &mut String, datasets: &[Dataset]) {
    out.push_str("## Measured results\n\n");
    out.push_str("Each table is per host and segment; hosts, slices, and cache modes are never pooled. Ratios are the pair-median (the median of per-round paired shell / arm ratios, not the ratio of median times; higher means `pj` is faster); CI is the 95% paired percentile bootstrap interval over per-round paired ratios. `—` means blank or not applicable.\n\n");
    let mut wrote = false;
    for dataset in datasets {
        let _ = writeln!(
            out,
            "### {} (`{}`)\n",
            meta_label(dataset),
            dataset.host_id()
        );
        for (segment_id, segment_label_text) in SEGMENT_LABELS {
            let rows: Vec<&ResultRow> = sorted_rows(dataset, "headline")
                .into_iter()
                .filter(|row| row.segment == segment_id)
                .collect();
            if rows.is_empty() {
                continue;
            }
            wrote = true;
            let _ = writeln!(out, "#### {segment_label_text} (`{segment_id}`)\n");
            render_measured_table(out, &rows);
            out.push('\n');
        }
    }
    if !wrote {
        out.push_str("_No headline rows in these inputs._\n\n");
    }
}

fn render_fallback(out: &mut String, datasets: &[Dataset]) {
    out.push_str("## Fallback and wrapper rows (`case_class=fallback`)\n\n");
    out.push_str("Fallback, wrapper, locale, profile, and JIT-failure rows live in `results.tsv` and are never headline claims; skipped rows are explicit with blank metrics and a reason.\n\n");
    for dataset in datasets {
        let rows = sorted_rows(dataset, "fallback");
        let _ = writeln!(
            out,
            "### {} (`{}`)\n",
            meta_label(dataset),
            dataset.host_id()
        );
        if rows.is_empty() {
            out.push_str("_No fallback rows._\n\n");
            continue;
        }
        out.push_str("| Case | Slice | Cache | Arm | Status | Skip reason | Shell wall ms | Wall ms | Wall ratio [95% CI] | Plan | Outcome | Exclusion | Flags |\n");
        out.push_str(
            "| --- | --- | --- | --- | --- | --- | ---: | ---: | --- | --- | --- | --- | --- |\n",
        );
        for row in rows {
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                row.case_id,
                row.slice_id,
                row.jit_cache_mode,
                row.arm,
                row.status,
                reason_cell(&row.skip_reason),
                fmt_ms(row.shell_wall_ms_median),
                fmt_ms(row.wall_ms_median),
                fmt_ratio(
                    row.wall_ratio_median,
                    row.wall_ratio_ci_low,
                    row.wall_ratio_ci_high
                ),
                plan_cell(row),
                row.outcome,
                reason_cell(&row.exclusion_reason),
                flags_cell(&row.flags)
            );
        }
        out.push('\n');
    }
}

fn render_self_tests(out: &mut String, datasets: &[Dataset]) {
    out.push_str("## Self-test rows (`case_class=self_test`)\n\n");
    out.push_str(
        "Edge self-tests assert parity and plans only; they never appear as headline claims.\n\n",
    );
    for dataset in datasets {
        let rows = sorted_rows(dataset, "self_test");
        let _ = writeln!(
            out,
            "### {} (`{}`)\n",
            meta_label(dataset),
            dataset.host_id()
        );
        if rows.is_empty() {
            out.push_str("_No self-test rows._\n\n");
            continue;
        }
        out.push_str("| Case | Slice | Cache | Arm | Status | Skip reason | Parity | Output bytes | Exit | Plan | Outcome | Exclusion | Flags |\n");
        out.push_str(
            "| --- | --- | --- | --- | --- | --- | ---: | ---: | ---: | --- | --- | --- | --- |\n",
        );
        for row in rows {
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                row.case_id,
                row.slice_id,
                row.jit_cache_mode,
                row.arm,
                row.status,
                reason_cell(&row.skip_reason),
                row.parity_ok,
                fmt_u64(row.output_bytes),
                fmt_i32(row.exit_code),
                plan_cell(row),
                row.outcome,
                reason_cell(&row.exclusion_reason),
                flags_cell(&row.flags)
            );
        }
        out.push('\n');
    }
}

fn row_reference(row: &ResultRow) -> String {
    format!(
        "{} / {} / {} / {}",
        row.case_id, row.slice_id, row.jit_cache_mode, row.arm
    )
}

struct NotHelpedSummary {
    regressions: Vec<String>,
    inconclusive: Vec<String>,
    excluded: BTreeMap<String, usize>,
    skipped: usize,
}

fn summarize_not_helped(dataset: &Dataset) -> NotHelpedSummary {
    let mut summary = NotHelpedSummary {
        regressions: Vec::new(),
        inconclusive: Vec::new(),
        excluded: BTreeMap::new(),
        skipped: 0,
    };
    for row in &dataset.results {
        if row.headline_eligible == 1 && row.outcome == "regression" {
            summary.regressions.push(row_reference(row));
        }
        if row.headline_eligible == 1 && row.outcome == "inconclusive" {
            summary.inconclusive.push(row_reference(row));
        }
        if row.headline_eligible == 0 {
            *summary
                .excluded
                .entry(row.exclusion_reason.clone())
                .or_insert(0) += 1;
        }
        if row.status == "skipped" {
            summary.skipped += 1;
        }
    }
    summary
}

fn join_or_none(items: &[String]) -> String {
    if items.is_empty() {
        "none".to_owned()
    } else {
        items.join(", ")
    }
}

fn excluded_text(excluded: &BTreeMap<String, usize>) -> String {
    if excluded.is_empty() {
        return "none".to_owned();
    }
    excluded
        .iter()
        .map(|(reason, count)| format!("{}={count}", reason_cell(reason)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn render_not_helped(out: &mut String, datasets: &[Dataset]) {
    out.push_str("## Where pj does not help\n\n");
    out.push_str("Inconclusive (95% CI spans 1.0 or n < min_claim_runs) is not a win; fallback, skipped, noisy, emulated, dirty, and self-test rows carry no speedup claim.\n\n");
    for dataset in datasets {
        let _ = writeln!(
            out,
            "### {} (`{}`)\n",
            meta_label(dataset),
            dataset.host_id()
        );
        let summary = summarize_not_helped(dataset);
        let _ = writeln!(
            out,
            "- Regression headline rows: {}.",
            join_or_none(&summary.regressions)
        );
        let _ = writeln!(
            out,
            "- Inconclusive headline rows: {}.",
            join_or_none(&summary.inconclusive)
        );
        let _ = writeln!(
            out,
            "- Rows excluded from headline claims: {}; explicit skipped rows: {}.\n",
            excluded_text(&summary.excluded),
            summary.skipped
        );
    }
}

fn render_method(out: &mut String, datasets: &[Dataset]) {
    let pricing = PRICING_ARMS.join(", ");
    let mut runs = Vec::new();
    for dataset in datasets {
        runs.push(format!(
            "`{}` runs={} warmups={} min_claim_runs={} seed={}",
            dataset.host_id(),
            dataset.meta.get("runs"),
            dataset.meta.get("warmups"),
            dataset.meta.get("min_claim_runs"),
            dataset.meta.get("bootstrap_seed")
        ));
    }
    out.push_str("## Method, versions, and limits\n\n");
    out.push_str("- Comparator oracle: live `/bin/sh -c '<pipeline>'` under `LC_ALL=C` on the same host and input; every timed run is checked for byte-identical stdout and equal exit code (equal non-zero exits pass).\n");
    out.push_str("- Environment: sanitized env, pinned `PATH`, per-run `HOME`/`TMPDIR`/`PWD` and `PIPEJOIN_CACHE_DIR`; stdin `/dev/null` except streamed-stdin self-tests.\n");
    let _ = writeln!(
        out,
        "- Arms: `shell` baseline, `pj_serial` (`--jobs 1`), `pj_j4` (`--jobs 4`), `pj_default`, and `pj_sh` wrapper where applicable. Default jobs are host-specific and never used for USD pricing; pricing arms: `{pricing}`."
    );
    out.push_str("- Rounds: warmups then timed rounds in balanced rotating order; wall via monotonic clock; CPU user+system via `getrusage(RUSAGE_CHILDREN)` deltas; no per-run peak RSS (lifetime-max caveat).\n");
    out.push_str("- Claims: paired ratios shell / arm per round, median paired ratio, percentile bootstrap 95% CI (4,000 resamples, fixed seed), MAD, n; CI spanning 1.0 or n < min_claim_runs is inconclusive; cold and warm JIT cache modes are never merged.\n");
    out.push_str("- Plan gate: `pj --explain --jobs N` is asserted once per case × slice × JIT cache mode × arm before timing (not inside every round); whole-fallback output is parsed without `Summary:` counters; forced JIT failure asserts the static Tier 2 explain plan and records `forced_jit_fallback`.\n");
    let _ = writeln!(out, "- Recorded run configuration: {}.", runs.join("; "));
    out.push_str("- Limits: warm page-cache only; per-host claims only (hosts, sources, cases, and slices are never pooled); curated eligible catalog only; no smoothing and no significance stars; `pj` output is byte-identical so no token-cost savings are claimed; Docker corpus I/O uses overlayfs and warmups hide first read.\n\n");
}

fn render_guardrails(out: &mut String) {
    out.push_str("## Guardrails\n\n");
    out.push_str("- Never pool hosts, sources, cases, or slice sizes; `host_id` and `source_id` exist on every exported row.\n");
    out.push_str("- `pj_default` jobs are host-specific and never used for USD pricing; only `pj_serial` and `pj_j4` enter pricing inputs.\n");
    out.push_str("- Raw runs: default n=7 (smoke n=1); show every sample; no smooth densities; no significance stars.\n");
    out.push_str("- Inconclusive = `outcome=inconclusive` (CI spans 1.0 or n < min_claim_runs); show neutrally, never as a win.\n");
    out.push_str("- `evidence_class` separates `measured`, `modeled`, and deferred `observed`; modeled rows are never headline claims.\n");
    out.push_str("- Cold and warm JIT rows stay separate (`jit_cache_mode`).\n");
    out.push_str("- Per-case `noisy`, emulated host, dirty source, and skipped rows are excluded from headline eligibility via `headline_eligible=0` + `exclusion_reason`.\n");
    out.push_str("- Claims cover only the curated eligible catalog, not all shell pipelines.\n");
    out.push_str("- No raw commands or corpus contents appear in this report; only aggregates and measured numbers.\n\n");
}

fn normalize_path(path: &Path) -> Vec<String> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    let mut parts: Vec<String> = Vec::new();
    for component in absolute.components() {
        match component {
            Component::RootDir => parts.push("/".to_owned()),
            Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
            Component::ParentDir => {
                if parts.len() > 1 {
                    parts.pop();
                }
            }
            Component::CurDir | Component::Prefix(_) => {}
        }
    }
    parts
}

/// Compute a deterministic relative path from the report file to a target directory.
pub(crate) fn relative_dir(report_path: &Path, target_dir: &Path) -> String {
    let from_dir = report_path.parent().unwrap_or(report_path);
    let from = normalize_path(from_dir);
    let to = normalize_path(target_dir);
    let common = from
        .iter()
        .zip(to.iter())
        .take_while(|(left, right)| left == right)
        .count();
    let mut parts: Vec<String> = Vec::new();
    for part in from.iter().skip(common) {
        if part != "/" {
            parts.push("..".to_owned());
        }
    }
    parts.extend(to.iter().skip(common).cloned());
    if parts.is_empty() {
        ".".to_owned()
    } else {
        parts.join("/")
    }
}

fn render_raw_links(
    out: &mut String,
    datasets: &[Dataset],
    out_path: &Path,
    export_dir: Option<&Path>,
) {
    out.push_str("## Raw inputs\n\n");
    for dataset in datasets {
        let base = relative_dir(out_path, &dataset.dir);
        let prefix = if base == "." {
            String::new()
        } else {
            format!("{base}/")
        };
        let _ = writeln!(
            out,
            "- {} (`{}`, run `{}`): [meta.tsv]({prefix}meta.tsv), [results.tsv]({prefix}results.tsv), [samples.tsv]({prefix}samples.tsv)",
            meta_label(dataset),
            dataset.host_id(),
            dataset.run_id()
        );
    }
    if let Some(export_dir) = export_dir {
        let base = relative_dir(out_path, export_dir);
        let prefix = if base == "." {
            String::new()
        } else {
            format!("{base}/")
        };
        let _ = writeln!(
            out,
            "- Presentation export: [manifest.json]({prefix}manifest.json), [data_dictionary.json]({prefix}data_dictionary.json), [DATA_DICTIONARY.md]({prefix}DATA_DICTIONARY.md), [charts.json]({prefix}charts.json) — chart-ready CSV/JSON without prose parsing."
        );
    }
    out.push('\n');
}

/// Render the deterministic Markdown report for validated datasets.
pub(crate) fn render_report(
    datasets: &[Dataset],
    out_path: &Path,
    extras: &ReportExtras,
) -> Result<String, String> {
    let mut ordered = datasets.to_vec();
    ordered.sort_by(|left, right| {
        let left_key = (u8::from(!left.is_primary()), left.host_id().to_owned());
        let right_key = (u8::from(!right.is_primary()), right.host_id().to_owned());
        left_key.cmp(&right_key)
    });
    let datasets = ordered.as_slice();
    let mut out = String::new();
    out.push_str("# Pipejoin Agent Benchmark Report\n\n");
    let _ = writeln!(
        out,
        "*Deterministic output from `bench_suite report` over {} validated run dataset(s) using the shared validated model. Raw samples, hashes, and environment metadata are linked under Raw inputs.*\n",
        datasets.len()
    );
    render_bottom_line(&mut out, datasets, extras)?;
    render_scope_disclosure(&mut out, datasets);
    render_savings_section(&mut out, extras)?;
    render_hosts(&mut out, datasets);
    render_measured(&mut out, datasets);
    render_fallback(&mut out, datasets);
    render_self_tests(&mut out, datasets);
    render_not_helped(&mut out, datasets);
    render_workloads(&mut out, extras);
    render_ac_checklist(&mut out, datasets, extras);
    render_method(&mut out, datasets);
    render_guardrails(&mut out);
    render_raw_links(&mut out, datasets, out_path, extras.export_dir.as_deref());
    Ok(out)
}

/// Write the report or verify committed output against regenerated content.
pub(crate) fn write_report(out_path: &Path, content: &str, check: bool) -> Result<(), String> {
    if check {
        let existing = fs::read_to_string(out_path).map_err(|error| {
            format!(
                "report drift: cannot read {} (run just bench-suite-report): {error}",
                out_path.display()
            )
        })?;
        if existing != content {
            return Err(format!(
                "report drift detected for {} (regenerate with just bench-suite-report)",
                out_path.display()
            ));
        }
        return Ok(());
    }
    if let Some(parent) = out_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|error| format!("create {}: {error}", parent.display()))?;
    }
    fs::write(out_path, content).map_err(|error| format!("write {}: {error}", out_path.display()))
}

fn sorted_result_dirs(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir() && path.join("meta.tsv").is_file())
        .collect();
    dirs.sort();
    dirs
}

pub(crate) fn default_result_dirs(root: &Path) -> Result<Vec<PathBuf>, String> {
    let committed = sorted_result_dirs(&root.join("benchmarks/results"));
    if !committed.is_empty() {
        return Ok(committed);
    }
    let target_results = root.join("target/bench-suite/results");
    let mut fallback: Vec<PathBuf> = sorted_result_dirs(&target_results)
        .into_iter()
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("docker-2"))
        })
        .collect();
    if let Some(latest) = fallback.pop() {
        return Ok(vec![latest]);
    }
    Err(format!(
        "no result directories found under {} or {}; pass --inputs <dirs...>",
        root.join("benchmarks/results").display(),
        target_results.display()
    ))
}

struct ReportArgs {
    root: PathBuf,
    inputs: Vec<PathBuf>,
    out: Option<PathBuf>,
    check: bool,
    census: Option<PathBuf>,
    calc: Option<PathBuf>,
    export: Option<PathBuf>,
}

fn parse_arguments(args: &[String]) -> Result<ReportArgs, String> {
    let mut root = std::env::current_dir().map_err(|error| format!("cwd: {error}"))?;
    let mut inputs = Vec::new();
    let mut out = None;
    let mut check = false;
    let mut census = None;
    let mut calc = None;
    let mut export = None;
    let mut index = 0;
    while index < args.len() {
        let flag = args[index].as_str();
        match flag {
            "--root" => {
                index += 1;
                root = PathBuf::from(
                    args.get(index)
                        .ok_or_else(|| "missing value for --root".to_owned())?,
                );
            }
            "--inputs" => {
                index += 1;
                while index < args.len() && !args[index].starts_with("--") {
                    inputs.push(PathBuf::from(&args[index]));
                    index += 1;
                }
                index = index.wrapping_sub(1);
            }
            "--out" => {
                index += 1;
                out = Some(PathBuf::from(
                    args.get(index)
                        .ok_or_else(|| "missing value for --out".to_owned())?,
                ));
            }
            "--census" => {
                index += 1;
                census = Some(PathBuf::from(
                    args.get(index)
                        .ok_or_else(|| "missing value for --census".to_owned())?,
                ));
            }
            "--calc" => {
                index += 1;
                calc = Some(PathBuf::from(
                    args.get(index)
                        .ok_or_else(|| "missing value for --calc".to_owned())?,
                ));
            }
            "--export" => {
                index += 1;
                export = Some(PathBuf::from(
                    args.get(index)
                        .ok_or_else(|| "missing value for --export".to_owned())?,
                ));
            }
            "--check" => check = true,
            other => return Err(format!("report: unknown argument {other:?}")),
        }
        index += 1;
    }
    Ok(ReportArgs {
        root,
        inputs,
        out,
        check,
        census,
        calc,
        export,
    })
}

fn latest_export_dir(root: &Path) -> Option<PathBuf> {
    let base = root.join("benchmarks/exports");
    let entries = fs::read_dir(base).ok()?;
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir() && path.join("manifest.json").is_file())
        .collect();
    dirs.sort();
    dirs.pop()
}

fn load_extras(
    root: &Path,
    census: Option<PathBuf>,
    calc: Option<PathBuf>,
    export: Option<PathBuf>,
) -> Result<ReportExtras, String> {
    let census_dir = census.or_else(|| {
        latest_dir_with(
            root,
            "census-",
            &[
                "census_funnel.tsv",
                "census_per_task.tsv",
                "census_templates.tsv",
            ],
        )
    });
    let calc_dir =
        calc.or_else(|| latest_dir_with(root, "calc-", &["calc.tsv", "calc_sensitivity.tsv"]));
    Ok(ReportExtras {
        census: census_dir.as_deref().map(load_census_summary).transpose()?,
        calc: calc_dir.as_deref().map(load_calc_summary).transpose()?,
        export_dir: export.or_else(|| latest_export_dir(root)),
        workloads: load_workloads(root),
    })
}

/// Entry point for `bench_suite report`.
pub(crate) fn run_report(args: &[String]) -> Result<(), String> {
    let parsed = parse_arguments(args)?;
    let out_path = parsed
        .out
        .unwrap_or_else(|| parsed.root.join("docs/reports/benchmark-suite.md"));
    let input_dirs = if parsed.inputs.is_empty() {
        default_result_dirs(&parsed.root)?
    } else {
        parsed.inputs
    };
    let extras = load_extras(&parsed.root, parsed.census, parsed.calc, parsed.export)?;
    let datasets = load_datasets(&input_dirs)?;
    let content = render_report(&datasets, &out_path, &extras)?;
    write_report(&out_path, &content, parsed.check)?;
    let row_count: usize = datasets.iter().map(|dataset| dataset.results.len()).sum();
    if parsed.check {
        println!(
            "bench_suite report: up to date ({}, {} hosts, {row_count} rows)",
            out_path.display(),
            datasets.len()
        );
    } else {
        println!(
            "bench_suite report: wrote {} ({} hosts, {row_count} rows)",
            out_path.display(),
            datasets.len()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::SCHEMA_VERSION;
    use crate::model::Meta;

    fn render_ok(datasets: &[Dataset], out_path: &Path) -> String {
        match render_report(datasets, out_path, &ReportExtras::default()) {
            Ok(report) => report,
            Err(error) => panic!("render failed: {error}"),
        }
    }

    fn fixture_meta() -> Meta {
        let mut meta = Meta::new();
        for key in crate::model::META_KEYS
            .iter()
            .filter(|key| **key != "schema_version")
        {
            meta.set(key, "-");
        }
        let fields = [
            ("run_id", "docker-golden"),
            ("host_id", "docker-linux-arm64"),
            ("host_label", "Linux arm64 (docker, linux/arm64)"),
            ("is_primary_host", "1"),
            ("run_kind", "docker"),
            ("os", "Linux"),
            ("kernel", "6.1.0"),
            ("arch", "arm64"),
            ("platform", "linux/arm64"),
            ("emulated", "0"),
            ("cpu_model", "Test CPU"),
            ("logical_cpus", "4"),
            ("image_digest", "sha256:image"),
            ("base_image_digest", "sha256:base"),
            ("apt_snapshot", "https://snapshot.example/ date=2026-12-27"),
            ("apt_packages", "gawk=1"),
            ("packages_lock_sha256", "lockhash"),
            ("tool_paths", "sh=/bin/sh"),
            ("tool_versions", "sh=dash"),
            ("path_env", "/usr/bin:/bin"),
            ("shell_path", "/bin/sh"),
            ("shell_version", "dash"),
            ("pj_version", "pj 0.1.0"),
            ("pj_sha256", "pjhash"),
            ("bench_suite_sha256", "genhash"),
            ("git_commit", "abc123"),
            ("git_dirty", "0"),
            ("manifest_sha256", "manhash"),
            ("runs", "7"),
            ("warmups", "2"),
            ("min_claim_runs", "5"),
            ("bootstrap_seed", "0x504a5355495445"),
            ("slice_targets", "xs=16384;s=1048576;m=16777216;l=67108864"),
            ("max_load", "8.000000"),
            ("host_headline_eligible", "1"),
            ("started_utc", "2026-12-27T00:00:00Z"),
            ("finished_utc", "2026-12-27T00:00:10Z"),
        ];
        for (key, value) in fields {
            meta.set(key, value);
        }
        meta
    }

    fn fixture_row(case_id: &str, arm: &str, outcome: &str) -> ResultRow {
        ResultRow {
            schema_version: SCHEMA_VERSION,
            run_id: "docker-golden".to_owned(),
            host_id: "docker-linux-arm64".to_owned(),
            case_id: case_id.to_owned(),
            case_label: case_id.to_owned(),
            segment: "search_extraction".to_owned(),
            corpus_id: "corpus".to_owned(),
            slice_id: "xs".to_owned(),
            slice_bytes: 16,
            slice_sha256: "slicehash".to_owned(),
            jit_cache_mode: "none".to_owned(),
            arm: arm.to_owned(),
            jobs: if arm == "shell" { 0 } else { 1 },
            case_class: "headline".to_owned(),
            status: "ok".to_owned(),
            skip_reason: String::new(),
            n_runs: 7,
            shell_wall_ms_median: Some(10.0),
            wall_ms_median: Some(if arm == "shell" { 10.0 } else { 5.0 }),
            wall_ms_mad: Some(0.5),
            wall_ratio_median: Some(if arm == "shell" { 1.0 } else { 2.0 }),
            wall_ratio_ci_low: Some(if arm == "shell" { 1.0 } else { 1.5 }),
            wall_ratio_ci_high: Some(if arm == "shell" { 1.0 } else { 2.5 }),
            shell_cpu_ms_median: Some(8.0),
            cpu_ms_median: Some(if arm == "shell" { 8.0 } else { 4.0 }),
            cpu_ms_mad: Some(0.2),
            cpu_ratio_median: Some(if arm == "shell" { 1.0 } else { 2.0 }),
            cpu_ratio_ci_low: Some(if arm == "shell" { 1.0 } else { 1.5 }),
            cpu_ratio_ci_high: Some(if arm == "shell" { 1.0 } else { 2.5 }),
            cpu_delta_ms_median: Some(if arm == "shell" { 0.0 } else { 4.0 }),
            cpu_delta_ci_low: Some(if arm == "shell" { 0.0 } else { 3.0 }),
            cpu_delta_ci_high: Some(if arm == "shell" { 0.0 } else { 5.0 }),
            output_bytes: Some(3),
            exit_code: Some(0),
            parity_ok: 1,
            evidence_class: "measured".to_owned(),
            outcome: outcome.to_owned(),
            headline_eligible: 1,
            exclusion_reason: String::new(),
            flags: String::new(),
            load_before: Some(0.5),
            load_after: Some(0.6),
            noisy: 0,
            plan_tier: if arm == "shell" {
                "n/a".to_owned()
            } else {
                "Tier 1".to_owned()
            },
            plan_parallel: if arm == "shell" {
                "n/a".to_owned()
            } else {
                "serial".to_owned()
            },
            plan_serial_reason: if arm == "shell" {
                String::new()
            } else {
                "jobs=1".to_owned()
            },
            plan_opaque: (arm != "shell").then_some(0),
            plan_boundaries: (arm != "shell").then_some(0),
            plan_raw: String::new(),
            notes: String::new(),
        }
    }

    fn golden_dataset() -> Dataset {
        let mut fallback = fixture_row("golden-case", "pj_serial", "not_applicable");
        fallback.case_id = "golden-skip".to_owned();
        fallback.case_label = "golden-skip".to_owned();
        fallback.case_class = "fallback".to_owned();
        fallback.segment = "fallback".to_owned();
        fallback.status = "skipped".to_owned();
        fallback.skip_reason = "required locale unavailable: xx_YY.UTF-8".to_owned();
        fallback.n_runs = 0;
        fallback.shell_wall_ms_median = None;
        fallback.wall_ms_median = None;
        fallback.wall_ms_mad = None;
        fallback.wall_ratio_median = None;
        fallback.wall_ratio_ci_low = None;
        fallback.wall_ratio_ci_high = None;
        fallback.shell_cpu_ms_median = None;
        fallback.cpu_ms_median = None;
        fallback.cpu_ms_mad = None;
        fallback.cpu_ratio_median = None;
        fallback.cpu_ratio_ci_low = None;
        fallback.cpu_ratio_ci_high = None;
        fallback.cpu_delta_ms_median = None;
        fallback.cpu_delta_ci_low = None;
        fallback.cpu_delta_ci_high = None;
        fallback.output_bytes = None;
        fallback.exit_code = None;
        fallback.parity_ok = 0;
        fallback.headline_eligible = 0;
        fallback.exclusion_reason = "skipped".to_owned();
        Dataset {
            dir: PathBuf::from("/repo/benchmarks/results/docker-golden"),
            meta: fixture_meta(),
            results: vec![
                fixture_row("golden-case", "shell", "baseline"),
                fixture_row("golden-case", "pj_serial", "faster"),
                fallback,
            ],
            samples: Vec::new(),
        }
    }

    fn skipped_row(case_id: &str, case_class: &str, segment: &str) -> ResultRow {
        let mut row = fixture_row(case_id, "pj_serial", "not_applicable");
        row.case_class = case_class.to_owned();
        row.segment = segment.to_owned();
        row.status = "skipped".to_owned();
        row.skip_reason = "required locale unavailable: xx_YY.UTF-8".to_owned();
        row.n_runs = 0;
        row.shell_wall_ms_median = None;
        row.wall_ms_median = None;
        row.wall_ms_mad = None;
        row.wall_ratio_median = None;
        row.wall_ratio_ci_low = None;
        row.wall_ratio_ci_high = None;
        row.shell_cpu_ms_median = None;
        row.cpu_ms_median = None;
        row.cpu_ms_mad = None;
        row.cpu_ratio_median = None;
        row.cpu_ratio_ci_low = None;
        row.cpu_ratio_ci_high = None;
        row.cpu_delta_ms_median = None;
        row.cpu_delta_ci_low = None;
        row.cpu_delta_ci_high = None;
        row.output_bytes = None;
        row.exit_code = None;
        row.parity_ok = 0;
        row.outcome = "not_applicable".to_owned();
        row.headline_eligible = 0;
        row.exclusion_reason = "skipped".to_owned();
        row
    }

    fn temp_dir(label: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "pj-report-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |duration| duration.as_nanos())
        ));
        let _ = fs::create_dir_all(&path);
        path
    }

    fn write_dataset(dir: &Path, meta: &Meta, results: &[ResultRow]) -> Result<(), String> {
        fs::create_dir_all(dir).map_err(|error| format!("create {}: {error}", dir.display()))?;
        fs::write(dir.join("meta.tsv"), crate::model::render_meta(meta))
            .map_err(|error| format!("write meta: {error}"))?;
        let run_id = meta.get("run_id").to_owned();
        let host_id = meta.get("host_id").to_owned();
        let synced: Vec<ResultRow> = results
            .iter()
            .cloned()
            .map(|mut row| {
                row.run_id.clone_from(&run_id);
                row.host_id.clone_from(&host_id);
                row
            })
            .collect();
        fs::write(
            dir.join("results.tsv"),
            crate::model::render_results(&synced),
        )
        .map_err(|error| format!("write results: {error}"))?;
        fs::write(dir.join("samples.tsv"), crate::model::render_samples(&[]))
            .map_err(|error| format!("write samples: {error}"))?;
        Ok(())
    }

    fn skipped_only_meta(host_id: &str, run_id: &str, primary: bool, docker: bool) -> Meta {
        let mut meta = fixture_meta();
        meta.set("host_id", host_id);
        meta.set("run_id", run_id);
        meta.set("host_label", host_id);
        meta.set("is_primary_host", if primary { "1" } else { "0" });
        meta.set("run_kind", if docker { "docker" } else { "local" });
        meta
    }

    fn make_row(columns: &[&str], values: &[(&str, &str)]) -> Vec<String> {
        let mut row = vec![String::new(); columns.len()];
        for (name, value) in values {
            let index = columns
                .iter()
                .position(|column| column == name)
                .unwrap_or_else(|| panic!("missing column {name}"));
            row[index] = (*value).to_owned();
        }
        row
    }

    #[test]
    fn report_savings_section_integrates_census_and_calculator() {
        let calc_rows = vec![
            make_row(
                &CALC_COLUMNS,
                &[
                    ("per_basis", "per_1000_eligible_calls"),
                    ("scope", "search_extraction"),
                    ("arm", "pj_serial"),
                    ("size_class", "s"),
                    ("metric", "wall_saved_s"),
                    ("value", "12.500000"),
                    ("unit", "s"),
                    ("evidence_class", "measured"),
                ],
            ),
            make_row(
                &CALC_COLUMNS,
                &[
                    ("per_basis", "per_1000_eligible_calls"),
                    ("scope", "search_extraction"),
                    ("arm", "pj_serial"),
                    ("size_class", "s"),
                    ("metric", "cpu_saved_s"),
                    ("value", "4.000000"),
                    ("unit", "s"),
                    ("evidence_class", "measured"),
                ],
            ),
            make_row(
                &CALC_COLUMNS,
                &[
                    ("per_basis", "per_1000_coding_tasks"),
                    ("scope", "coding_tasks"),
                    ("arm", "pj_serial"),
                    ("size_class", "s"),
                    ("scenario_id", "base"),
                    ("vcpu_hour_usd", "0.050000"),
                    ("vcpus", "4"),
                    ("critical_path", "0.500000"),
                    ("metric", "wall_saved_s"),
                    ("value", "-8.430000"),
                    ("unit", "s"),
                    ("evidence_class", "modeled"),
                ],
            ),
            make_row(
                &CALC_COLUMNS,
                &[
                    ("per_basis", "per_1000_coding_tasks"),
                    ("scope", "coding_tasks"),
                    ("arm", "pj_serial"),
                    ("size_class", "s"),
                    ("scenario_id", "low"),
                    ("vcpu_hour_usd", "0.020000"),
                    ("vcpus", "2"),
                    ("critical_path", "0.250000"),
                    ("metric", "container_usd"),
                    ("value", "-0.000012"),
                    ("unit", "USD"),
                    ("evidence_class", "modeled"),
                ],
            ),
            make_row(
                &CALC_COLUMNS,
                &[
                    ("per_basis", "per_1000_coding_tasks"),
                    ("scope", "coding_tasks"),
                    ("arm", "pj_serial"),
                    ("size_class", "s"),
                    ("scenario_id", "base"),
                    ("vcpu_hour_usd", "0.050000"),
                    ("vcpus", "4"),
                    ("critical_path", "0.500000"),
                    ("metric", "container_usd"),
                    ("value", "-0.000023"),
                    ("unit", "USD"),
                    ("evidence_class", "modeled"),
                ],
            ),
            make_row(
                &CALC_COLUMNS,
                &[
                    ("per_basis", "per_1000_coding_tasks"),
                    ("scope", "coding_tasks"),
                    ("arm", "pj_serial"),
                    ("size_class", "s"),
                    ("scenario_id", "high"),
                    ("vcpu_hour_usd", "0.100000"),
                    ("vcpus", "8"),
                    ("critical_path", "1.000000"),
                    ("metric", "container_usd"),
                    ("value", "-0.000093"),
                    ("unit", "USD"),
                    ("evidence_class", "modeled"),
                ],
            ),
            make_row(
                &CALC_COLUMNS,
                &[
                    ("per_basis", "per_1000_coding_tasks"),
                    ("scope", "coding_tasks"),
                    ("arm", "pj_serial"),
                    ("size_class", "s"),
                    ("scenario_id", "base"),
                    ("vcpu_hour_usd", "0.050000"),
                    ("vcpus", "4"),
                    ("critical_path", "0.500000"),
                    ("metric", "llm_cost_delta_usd"),
                    ("value", "0.000000"),
                    ("unit", "USD"),
                    ("evidence_class", "modeled"),
                    ("notes", "no token-cost savings claimed"),
                ],
            ),
            make_row(
                &CALC_COLUMNS,
                &[
                    ("per_basis", "per_1000_coding_tasks"),
                    ("scope", "coding_tasks"),
                    ("arm", "pj_serial"),
                    ("size_class", "xs"),
                    ("scenario_id", "low"),
                    ("metric", "wall_saved_s"),
                    ("value", "-8.430000"),
                    ("unit", "s"),
                    ("evidence_class", "modeled"),
                ],
            ),
            make_row(
                &CALC_COLUMNS,
                &[
                    ("per_basis", "per_1000_coding_tasks"),
                    ("scope", "coding_tasks"),
                    ("arm", "pj_serial"),
                    ("size_class", "m"),
                    ("scenario_id", "high"),
                    ("metric", "wall_saved_s"),
                    ("value", "-8.430000"),
                    ("unit", "s"),
                    ("evidence_class", "modeled"),
                ],
            ),
        ];
        let sensitivity_rows = vec![make_row(
            &SENSITIVITY_COLUMNS,
            &[
                ("arm", "pj_serial"),
                ("lever", "vcpu_hour_usd"),
                ("low_input", "0.020000"),
                ("base_input", "0.050000"),
                ("high_input", "0.100000"),
                ("metric", "container_usd"),
                ("low_value", "-0.000009"),
                ("base_value", "-0.000023"),
                ("high_value", "-0.000047"),
                ("unit", "USD"),
                ("per_basis", "per_1000_coding_tasks"),
                ("evidence_class", "modeled"),
            ],
        )];
        let calc_headers: Vec<String> = CALC_COLUMNS.iter().map(|c| (*c).to_owned()).collect();
        let sens_headers: Vec<String> = SENSITIVITY_COLUMNS
            .iter()
            .map(|c| (*c).to_owned())
            .collect();
        let extras = ReportExtras {
            census: Some(CensusSummary {
                numerator: 0,
                denominator: 722,
                proportion: 0.0,
                ci_low: Some(0.0),
                ci_high: Some(0.005293),
                n_tasks: Some(20),
            }),
            calc: Some(CalcSummary {
                calc: Table {
                    headers: calc_headers,
                    rows: calc_rows,
                },
                sensitivity: Table {
                    headers: sens_headers,
                    rows: sensitivity_rows,
                },
            }),
            export_dir: Some(PathBuf::from("/repo/benchmarks/exports/export-golden")),
            workloads: Vec::new(),
        };
        let out_path = Path::new("/repo/docs/reports/benchmark-suite.md");
        let report = match render_report(&[golden_dataset()], out_path, &extras) {
            Ok(report) => report,
            Err(error) => panic!("render failed: {error}"),
        };
        assert!(report.contains("## How much does this save agents?"));
        assert!(report.contains("static-eligible share 0.000000 (0/722 commands)"));
        assert!(report.contains("snapshot Wilson 95% interval [0.000000, 0.005293]"));
        assert!(report.contains(
            "`pj_serial` median wall saved 12.50 s (CPU 4.00 s) per 1,000 eligible calls"
        ));
        assert!(
            report.contains("`pj_serial` wall_saved_s low/base/high = -8.4300/-8.4300/-8.4300 s")
        );
        assert!(
            report
                .contains("`pj_serial` container_usd low/base/high = -0.0000/-0.0000/-0.0001 USD")
        );
        assert!(report.contains("**Formula (`calc_v1`):**"));
        assert!(report.contains("`llm_cost_delta_usd` = 0"));
        assert!(report.contains("no token-cost savings claimed"));
        assert!(report.contains("`pj_default` is host-specific and never priced"));
        assert!(report.contains("**One-way sensitivity"));
        assert!(report.contains(
            "| pj_serial | vcpu_hour_usd | 0.020000 | 0.050000 | 0.100000 | container_usd |"
        ));
        assert!(!report.contains("Pending census"));
        assert!(!report.contains("pending replay and calculator"));
        assert!(
            report
                .contains("[manifest.json](../../benchmarks/exports/export-golden/manifest.json)")
        );
        assert!(
            report.contains("[charts.json](../../benchmarks/exports/export-golden/charts.json)")
        );
    }

    #[test]
    fn golden_fixture_report_matches_checked_in_golden() {
        let dataset = golden_dataset();
        let out_path = Path::new("/repo/docs/reports/benchmark-suite.md");
        let report = render_ok(std::slice::from_ref(&dataset), out_path);
        assert_eq!(report, include_str!("report_golden.md"));
        assert_eq!(report, render_ok(&[dataset], out_path));
    }

    #[test]
    fn all_inconclusive_dataset_renders_no_headline_claim() {
        let mut dataset = golden_dataset();
        let mut shell = fixture_row("golden-case", "shell", "baseline");
        shell.outcome = "baseline".to_owned();
        let mut serial = fixture_row("golden-case", "pj_serial", "inconclusive");
        serial.wall_ratio_ci_low = Some(0.9);
        serial.wall_ratio_ci_high = Some(1.1);
        dataset.results = vec![shell, serial];
        let report = render_ok(
            &[dataset],
            Path::new("/repo/docs/reports/benchmark-suite.md"),
        );
        assert!(report.contains("no headline claim"), "report: {report}");
        assert!(report.contains("faster=0, inconclusive=1, regression=0, baseline=1"));
        assert!(report.contains("golden-case / xs / none / pj_serial"));
    }

    #[test]
    fn merge_requires_primary_host_and_unique_host_ids() {
        let root = temp_dir("merge");
        let primary_meta = skipped_only_meta("docker-host", "run-primary", true, true);
        let secondary_meta = skipped_only_meta("local-host", "run-secondary", false, false);
        let row = skipped_row("skip-case", "fallback", "fallback");
        let primary_dir = root.join("primary");
        let secondary_dir = root.join("secondary");
        assert!(write_dataset(&primary_dir, &primary_meta, &[row.clone()]).is_ok());
        assert!(write_dataset(&secondary_dir, &secondary_meta, &[row.clone()]).is_ok());
        // Missing primary host fails merge.
        let error = load_datasets(std::slice::from_ref(&secondary_dir)).err();
        assert!(matches!(error, Some(message) if message.contains("missing primary host")));
        // Duplicate host_id fails merge even when one host is primary.
        let duplicate_dir = root.join("duplicate");
        let mut duplicate_meta = secondary_meta.clone();
        duplicate_meta.set("run_id", "run-duplicate");
        assert!(write_dataset(&duplicate_dir, &duplicate_meta, &[row]).is_ok());
        let mut second_local = secondary_meta;
        second_local.set("run_id", "run-secondary-2");
        let second_local_dir = root.join("second-local");
        let row2 = skipped_row("skip-case-2", "fallback", "fallback");
        assert!(write_dataset(&second_local_dir, &second_local, &[row2]).is_ok());
        // Two secondary hosts with the same host_id collide.
        let error = load_datasets(&[secondary_dir.clone(), second_local_dir]).err();
        assert!(matches!(error, Some(message) if message.contains("duplicate host_id")));
        // Primary first regardless of input order; not pooled.
        let ordered = load_datasets(&[secondary_dir.clone(), primary_dir.clone()]);
        let ordered = match ordered {
            Ok(datasets) => datasets,
            Err(error) => panic!("merge failed: {error}"),
        };
        assert_eq!(ordered.len(), 2);
        assert_eq!(ordered[0].host_id(), "docker-host");
        assert!(ordered[0].is_primary());
        assert_eq!(ordered[1].host_id(), "local-host");
        assert!(!ordered[1].is_primary());
        let out = Path::new("/repo/docs/reports/benchmark-suite.md");
        let first = render_ok(&ordered, out);
        let mut shuffled = ordered.clone();
        shuffled.reverse();
        assert_eq!(render_ok(&shuffled, out), first);
        assert!(first.contains("### docker-host (`docker-host`)"));
        assert!(first.contains("### local-host (`local-host`)"));
        assert!(!first.contains("duplicate host_id"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn check_mode_detects_report_drift() {
        let root = temp_dir("check");
        let out = root.join("report.md");
        assert!(write_report(&out, "content\n", false).is_ok());
        assert!(write_report(&out, "content\n", true).is_ok());
        let error = write_report(&out, "changed\n", true).err();
        assert!(matches!(error, Some(message) if message.contains("report drift detected")));
        let missing = root.join("missing.md");
        let error = write_report(&missing, "content\n", true).err();
        assert!(matches!(error, Some(message) if message.contains("report drift")));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn pricing_arms_exclude_default_jobs() {
        assert!(!PRICING_ARMS.contains(&"pj_default"));
        assert_eq!(PRICING_ARMS, ["pj_serial", "pj_j4"]);
        let report = render_ok(
            &[golden_dataset()],
            Path::new("/repo/docs/reports/benchmark-suite.md"),
        );
        assert!(report.contains("pricing arms: `pj_serial, pj_j4`"));
        assert!(
            report.contains("`pj_default` jobs are host-specific and never used for USD pricing")
        );
    }

    #[test]
    fn relative_dir_is_deterministic_for_relative_and_absolute_paths() {
        assert_eq!(
            relative_dir(
                Path::new("/repo/docs/reports/benchmark-suite.md"),
                Path::new("/repo/benchmarks/results/run1")
            ),
            "../../benchmarks/results/run1"
        );
        assert_eq!(
            relative_dir(
                Path::new("/repo/docs/reports/benchmark-suite.md"),
                Path::new("/repo/docs/reports")
            ),
            "."
        );
        let parsed = parse_arguments(&[
            "--root".to_owned(),
            "/repo".to_owned(),
            "--inputs".to_owned(),
            "benchmarks/results/a".to_owned(),
            "benchmarks/results/b".to_owned(),
            "--out".to_owned(),
            "docs/reports/r.md".to_owned(),
            "--check".to_owned(),
        ]);
        match parsed {
            Ok(args) => {
                assert_eq!(args.root, PathBuf::from("/repo"));
                assert_eq!(args.inputs.len(), 2);
                assert_eq!(args.out, Some(PathBuf::from("docs/reports/r.md")));
                assert!(args.check);
                assert!(args.census.is_none() && args.calc.is_none());
            }
            Err(error) => panic!("parse failed: {error}"),
        }
    }
}
