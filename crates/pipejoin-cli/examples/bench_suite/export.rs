//! Presentation dataset export: tidy CSV tables, manifest, data dictionary,
//! and chart specifications derived from the shared validated model.
//!
//! Every file is deterministic for the same inputs regardless of input order;
//! output contains no dynamic timestamps. CSV is UTF-8 with RFC 4180 quoting.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use crate::calc::{CALC_COLUMNS, SENSITIVITY_COLUMNS, latest_dir_with};
use crate::census::{FUNNEL_COLUMNS, PER_TASK_COLUMNS, SNAPSHOT_SOURCE, TEMPLATE_COLUMNS};
use crate::common;
use crate::constants::PRICING_ARMS;
use crate::model::{META_KEYS, ResultRow, SampleRow, col};
use crate::replay::REPLAY_PER_TASK_COLUMNS as RAW_REPLAY_PER_TASK_COLUMNS;
use crate::report::default_result_dirs;
use crate::timing::bootstrap_median_ci;
use crate::tsv::Table;
use crate::validate::{Dataset, load_datasets};

/// Export schema version recorded on every CSV table and JSON file.
pub(crate) const EXPORT_SCHEMA_VERSION: u32 = 1;
const CLAIM_POLICY_VERSION: &str = "claim_policy_v1";
const DATA_DICTIONARY_VERSION: &str = "dictionary_v1";
const CHARTS_VERSION: &str = "charts_v1";
const SLICE_ORDER: [&str; 4] = ["xs", "s", "m", "l"];

/// `observations.csv` columns.
pub(crate) const OBSERVATIONS_COLUMNS: [&str; 45] = [
    "schema_version",
    "run_id",
    "host_id",
    "host_label",
    "is_primary_host",
    "host_headline_eligible",
    "segment",
    "case_id",
    "case_label",
    "pipeline_display",
    "corpus_id",
    "license",
    "attribution",
    "provenance",
    "slice_id",
    "slice_label",
    "slice_order",
    "slice_bytes",
    "jit_cache_mode",
    "arm",
    "arm_label",
    "jobs",
    "metric",
    "statistic",
    "value",
    "unit",
    "mad",
    "n",
    "ci_low",
    "ci_high",
    "baseline_value",
    "evidence_class",
    "outcome",
    "case_class",
    "headline_eligible",
    "exclusion_reason",
    "flags",
    "plan_tier",
    "plan_parallel",
    "plan_serial_reason",
    "plan_opaque",
    "plan_boundaries",
    "status",
    "skip_reason",
    "notes",
];

/// `samples.csv` columns.
pub(crate) const SAMPLES_EXPORT_COLUMNS: [&str; 23] = [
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
    "evidence_class",
    "flags",
];

/// `coverage.csv` columns.
pub(crate) const COVERAGE_COLUMNS: [&str; 11] = [
    "schema_version",
    "run_id",
    "host_id",
    "case_id",
    "slice_id",
    "jit_cache_mode",
    "arm",
    "expected",
    "status",
    "skip_reason",
    "source_file",
];

/// `cases.csv` columns.
pub(crate) const CASES_EXPORT_COLUMNS: [&str; 14] = [
    "schema_version",
    "case_id",
    "case_label",
    "segment",
    "case_class",
    "corpus_id",
    "corpus_label",
    "license",
    "attribution",
    "provenance",
    "pipeline_display",
    "sizes",
    "jit_cache_modes",
    "notes",
];

/// `assumptions.csv` columns.
pub(crate) const ASSUMPTIONS_COLUMNS: [&str; 8] = [
    "schema_version",
    "assumption_id",
    "scope",
    "name",
    "value",
    "unit",
    "editable",
    "notes",
];

/// `funnel.csv` columns.
pub(crate) const FUNNEL_EXPORT_COLUMNS: [&str; 19] = [
    "schema_version",
    "run_id",
    "host_id",
    "source_id",
    "source_label",
    "source_kind",
    "lane",
    "stage_order",
    "stage_id",
    "stage_label",
    "numerator",
    "denominator",
    "proportion",
    "ci_low",
    "ci_high",
    "ci_method",
    "n_tasks",
    "evidence_class",
    "notes",
];

/// `templates.csv` columns.
pub(crate) const TEMPLATES_EXPORT_COLUMNS: [&str; 9] = [
    "schema_version",
    "source_id",
    "rank",
    "template_id",
    "template_label",
    "category",
    "count",
    "share_of_commands",
    "share_of_pipelines",
];

/// `per_task.csv` columns.
pub(crate) const PER_TASK_EXPORT_COLUMNS: [&str; 11] = [
    "schema_version",
    "source_id",
    "task_id",
    "mode",
    "instance_id",
    "command_count",
    "single_pipeline_count",
    "static_eligible_count",
    "eligible_share",
    "replay_fused_count",
    "replay_parallel_count",
];

/// `replay_per_task.csv` columns.
pub(crate) const REPLAY_PER_TASK_EXPORT_COLUMNS: [&str; 18] = [
    "schema_version",
    "run_id",
    "host_id",
    "source_id",
    "task_id",
    "mode",
    "instance_id",
    "eligible_commands",
    "mapped_commands",
    "mapped_coverage",
    "size_class",
    "arm",
    "wall_saved_s",
    "cpu_saved_s",
    "fallback_overhead_s",
    "modeled_net_wall_s",
    "modeled_net_cpu_s",
    "evidence_class",
];

/// `scenarios.csv` columns.
pub(crate) const SCENARIOS_COLUMNS: [&str; 19] = [
    "schema_version",
    "run_id",
    "host_id",
    "source_id",
    "scope",
    "per_basis",
    "arm",
    "size_class",
    "scenario_id",
    "vcpu_hour_usd",
    "vcpus",
    "critical_path",
    "metric",
    "value",
    "unit",
    "evidence_class",
    "coverage",
    "formula_version",
    "notes",
];

/// `sensitivity.csv` columns.
pub(crate) const SENSITIVITY_EXPORT_COLUMNS: [&str; 18] = [
    "schema_version",
    "run_id",
    "host_id",
    "source_id",
    "lever",
    "arm",
    "low_input",
    "base_input",
    "high_input",
    "metric",
    "low_value",
    "base_value",
    "high_value",
    "unit",
    "per_basis",
    "evidence_class",
    "formula_version",
    "notes",
];

fn escape_csv(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_owned()
    }
}

fn render_csv(headers: &[&str], rows: &[Vec<String>]) -> String {
    let mut out = headers
        .iter()
        .map(|field| escape_csv(field))
        .collect::<Vec<_>>()
        .join(",");
    out.push('\n');
    for row in rows {
        let line = row
            .iter()
            .map(|field| escape_csv(field))
            .collect::<Vec<_>>()
            .join(",");
        out.push_str(&line);
        out.push('\n');
    }
    out
}

fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other if u32::from(other) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(other));
            }
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

fn json_array(items: &[String]) -> String {
    let inner: Vec<String> = items.iter().map(|item| json_string(item)).collect();
    format!("[{}]", inner.join(", "))
}

fn json_object(pairs: &[(String, String)]) -> String {
    let inner: Vec<String> = pairs
        .iter()
        .map(|(key, value)| format!("{}: {}", json_string(key), value))
        .collect();
    format!("{{{}}}", inner.join(", "))
}

fn slice_label(slice_id: &str) -> &'static str {
    match slice_id {
        "xs" => "xs (16 KiB)",
        "s" => "s (1 MiB)",
        "m" => "m (16 MiB)",
        "l" => "l (64 MiB)",
        _ => "unknown",
    }
}

fn slice_order(slice_id: &str) -> String {
    SLICE_ORDER
        .iter()
        .position(|candidate| *candidate == slice_id)
        .map_or("99".to_owned(), |index| (index + 1).to_string())
}

fn arm_label(arm: &str) -> &'static str {
    match arm {
        "shell" => "shell baseline",
        "pj_serial" => "pj --jobs 1",
        "pj_j4" => "pj --jobs 4",
        "pj_default" => "pj default jobs",
        "pj_sh" => "pj-sh wrapper",
        _ => "unknown",
    }
}

fn fmt_opt(value: Option<f64>) -> String {
    value.map_or_else(String::new, |inner| format!("{inner:.6}"))
}

fn fmt_val(value: f64) -> String {
    format!("{value:.6}")
}

#[derive(Debug, Clone, Default)]
struct CaseMeta {
    pipeline: String,
    provenance: String,
    license: String,
    attribution: String,
    corpus_label: String,
}

fn load_case_metadata(root: &Path) -> Result<BTreeMap<String, CaseMeta>, String> {
    let mut corpora: BTreeMap<String, (String, String, String)> = BTreeMap::new();
    if let Ok(text) = fs::read_to_string(root.join("benchmarks/corpora.tsv"))
        && let Ok(table) = Table::parse(&text)
    {
        for row in &table.rows {
            let id = col(&table, row, "id")?.to_owned();
            let payload = col(&table, row, "payload")?.to_owned();
            let license = col(&table, row, "license")?.to_owned();
            let attribution = col(&table, row, "attribution")?.to_owned();
            corpora.insert(id, (payload, license, attribution));
        }
    }
    let mut cases = BTreeMap::new();
    if let Ok(text) = fs::read_to_string(root.join("benchmarks/cases.tsv"))
        && let Ok(table) = Table::parse(&text)
    {
        for row in &table.rows {
            let id = col(&table, row, "id")?.to_owned();
            let corpus = col(&table, row, "corpus")?;
            let (corpus_label, license, attribution) = corpora
                .get(corpus)
                .cloned()
                .unwrap_or_else(|| (corpus.to_owned(), String::new(), String::new()));
            cases.insert(
                id,
                CaseMeta {
                    pipeline: col(&table, row, "pipeline")?.to_owned(),
                    provenance: col(&table, row, "provenance")?.to_owned(),
                    license,
                    attribution,
                    corpus_label,
                },
            );
        }
    }
    Ok(cases)
}

struct MetricRowContext<'a> {
    dataset: &'a Dataset,
    row: &'a ResultRow,
    case_meta: &'a CaseMeta,
}

#[allow(clippy::too_many_arguments)]
fn observation_row(
    ctx: &MetricRowContext<'_>,
    metric: &str,
    statistic: &str,
    value: String,
    unit: &str,
    mad: String,
    ci_low: String,
    ci_high: String,
    baseline: String,
    flags: &str,
) -> Vec<String> {
    let meta = &ctx.dataset.meta;
    let row = ctx.row;
    vec![
        EXPORT_SCHEMA_VERSION.to_string(),
        row.run_id.clone(),
        row.host_id.clone(),
        meta.get("host_label").to_owned(),
        meta.get("is_primary_host").to_owned(),
        meta.get("host_headline_eligible").to_owned(),
        row.segment.clone(),
        row.case_id.clone(),
        row.case_label.clone(),
        ctx.case_meta.pipeline.clone(),
        row.corpus_id.clone(),
        ctx.case_meta.license.clone(),
        ctx.case_meta.attribution.clone(),
        ctx.case_meta.provenance.clone(),
        row.slice_id.clone(),
        slice_label(&row.slice_id).to_owned(),
        slice_order(&row.slice_id),
        row.slice_bytes.to_string(),
        row.jit_cache_mode.clone(),
        row.arm.clone(),
        arm_label(&row.arm).to_owned(),
        row.jobs.to_string(),
        metric.to_owned(),
        statistic.to_owned(),
        value,
        unit.to_owned(),
        mad,
        ctx.row.n_runs.to_string(),
        ci_low,
        ci_high,
        baseline,
        row.evidence_class.clone(),
        row.outcome.clone(),
        row.case_class.clone(),
        row.headline_eligible.to_string(),
        row.exclusion_reason.clone(),
        flags.to_owned(),
        row.plan_tier.clone(),
        row.plan_parallel.clone(),
        row.plan_serial_reason.clone(),
        row.plan_opaque.map_or_else(String::new, |v| v.to_string()),
        row.plan_boundaries
            .map_or_else(String::new, |v| v.to_string()),
        row.status.clone(),
        row.skip_reason.clone(),
        row.notes.clone(),
    ]
}

fn sample_key(sample: &SampleRow) -> (String, String, String, String, String, String) {
    (
        sample.run_id.clone(),
        sample.host_id.clone(),
        sample.case_id.clone(),
        sample.slice_id.clone(),
        sample.jit_cache_mode.clone(),
        sample.arm.clone(),
    )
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

fn paired_metric(samples: &[&SampleRow], metric: &str) -> (String, String, String, String, String) {
    // Returns (value, mad, ci_low, ci_high, flags) for paired overhead metrics.
    let wall = metric.starts_with("fallback_overhead_wall") || metric == "wrapper_overhead_wall";
    let mut deltas: Vec<f64> = Vec::new();
    for sample in samples {
        let delta = if wall {
            sample.arm_wall_ms - sample.shell_wall_ms
        } else {
            sample.arm_cpu_ms - sample.shell_cpu_ms
        };
        deltas.push(delta);
    }
    if deltas.is_empty() {
        return (
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            "zero_denominator".to_owned(),
        );
    }
    if metric.ends_with("_pct") {
        let mut pcts = Vec::new();
        for sample in samples {
            if sample.shell_wall_ms <= 0.0 {
                return (
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    "zero_denominator".to_owned(),
                );
            }
            pcts.push((sample.arm_wall_ms - sample.shell_wall_ms) / sample.shell_wall_ms * 100.0);
        }
        let ci = bootstrap_median_ci(&pcts);
        return (
            fmt_val(common::median(&pcts)),
            fmt_val(common::mad(&pcts)),
            ci.map_or_else(String::new, |(lo, _)| fmt_val(lo)),
            ci.map_or_else(String::new, |(_, hi)| fmt_val(hi)),
            String::new(),
        );
    }
    let ci = bootstrap_median_ci(&deltas);
    (
        fmt_val(common::median(&deltas)),
        fmt_val(common::mad(&deltas)),
        ci.map_or_else(String::new, |(lo, _)| fmt_val(lo)),
        ci.map_or_else(String::new, |(_, hi)| fmt_val(hi)),
        String::new(),
    )
}

fn ratio_mad(samples: &[&SampleRow], cpu: bool) -> String {
    let values: Vec<f64> = samples
        .iter()
        .filter_map(|sample| {
            if cpu {
                sample.cpu_ratio
            } else {
                sample.wall_ratio
            }
        })
        .collect();
    if values.is_empty() {
        String::new()
    } else {
        fmt_val(common::mad(&values))
    }
}

type SampleKey = (String, String, String, String, String, String);
type SampleGroups<'a> = BTreeMap<SampleKey, Vec<&'a SampleRow>>;
type ExpectedMap = BTreeMap<String, Vec<(String, String, String)>>;

fn group_samples(dataset: &Dataset) -> SampleGroups<'_> {
    let mut groups: SampleGroups<'_> = BTreeMap::new();
    for sample in &dataset.samples {
        groups.entry(sample_key(sample)).or_default().push(sample);
    }
    groups
}

fn case_meta_or_default(case_metadata: &BTreeMap<String, CaseMeta>, case_id: &str) -> CaseMeta {
    let mut meta = case_metadata.get(case_id).cloned().unwrap_or_default();
    if meta.pipeline.is_empty() {
        meta.pipeline.push_str("n/a");
    }
    meta
}

fn push_basic_metrics(
    rows: &mut Vec<Vec<String>>,
    ctx: &MetricRowContext<'_>,
    samples: &[&SampleRow],
) {
    let row = ctx.row;
    let item = |metric: &str,
                value: String,
                unit: &str,
                mad: String,
                ci_low: String,
                ci_high: String,
                baseline: String| {
        observation_row(
            ctx, metric, "median", value, unit, mad, ci_low, ci_high, baseline, &row.flags,
        )
    };
    rows.push(item(
        "wall_time",
        fmt_opt(row.wall_ms_median),
        "ms",
        fmt_opt(row.wall_ms_mad),
        String::new(),
        String::new(),
        String::new(),
    ));
    rows.push(item(
        "cpu_time",
        fmt_opt(row.cpu_ms_median),
        "ms",
        fmt_opt(row.cpu_ms_mad),
        String::new(),
        String::new(),
        String::new(),
    ));
    let wall_ratio_mad = if row.wall_ratio_median.is_some() {
        ratio_mad(samples, false)
    } else {
        String::new()
    };
    rows.push(item(
        "wall_ratio",
        fmt_opt(row.wall_ratio_median),
        "ratio",
        wall_ratio_mad,
        fmt_opt(row.wall_ratio_ci_low),
        fmt_opt(row.wall_ratio_ci_high),
        fmt_opt(row.shell_wall_ms_median),
    ));
    let cpu_ratio_mad = if row.cpu_ratio_median.is_some() {
        ratio_mad(samples, true)
    } else {
        String::new()
    };
    rows.push(item(
        "cpu_ratio",
        fmt_opt(row.cpu_ratio_median),
        "ratio",
        cpu_ratio_mad,
        fmt_opt(row.cpu_ratio_ci_low),
        fmt_opt(row.cpu_ratio_ci_high),
        fmt_opt(row.shell_cpu_ms_median),
    ));
    let delta_vals: Vec<f64> = samples
        .iter()
        .map(|sample| sample.shell_cpu_ms - sample.arm_cpu_ms)
        .collect();
    let delta_mad = if delta_vals.is_empty() || row.cpu_delta_ms_median.is_none() {
        String::new()
    } else {
        fmt_val(common::mad(&delta_vals))
    };
    rows.push(item(
        "cpu_delta",
        fmt_opt(row.cpu_delta_ms_median),
        "ms",
        delta_mad,
        fmt_opt(row.cpu_delta_ci_low),
        fmt_opt(row.cpu_delta_ci_high),
        String::new(),
    ));
    rows.push(item(
        "output_bytes",
        row.output_bytes
            .map_or_else(String::new, |value| value.to_string()),
        "bytes",
        String::new(),
        String::new(),
        String::new(),
        String::new(),
    ));
}

fn push_overhead_metric(
    rows: &mut Vec<Vec<String>>,
    ctx: &MetricRowContext<'_>,
    samples: &[&SampleRow],
    metric: &str,
    unit: &str,
) {
    let row = ctx.row;
    let (value, mad, low, high, extra_flags) = paired_metric(samples, metric);
    let flags = if extra_flags.is_empty() {
        row.flags.clone()
    } else if row.flags.is_empty() {
        extra_flags
    } else {
        format!("{};{extra_flags}", row.flags)
    };
    let baseline = if metric.ends_with("_pct") {
        String::new()
    } else if metric.ends_with("_cpu") {
        fmt_opt(row.shell_cpu_ms_median)
    } else {
        fmt_opt(row.shell_wall_ms_median)
    };
    rows.push(observation_row(
        ctx, metric, "median", value, unit, mad, low, high, baseline, &flags,
    ));
}

fn push_overhead_metrics(
    rows: &mut Vec<Vec<String>>,
    ctx: &MetricRowContext<'_>,
    samples: &[&SampleRow],
) {
    let row = ctx.row;
    if row.case_class == "fallback" && row.arm != "shell" {
        for (metric, unit) in [
            ("fallback_overhead_wall", "ms"),
            ("fallback_overhead_cpu", "ms"),
            ("fallback_overhead_wall_pct", "pct"),
        ] {
            push_overhead_metric(rows, ctx, samples, metric, unit);
        }
    }
    if row.case_id.starts_with("wrapper") && row.arm != "shell" {
        push_overhead_metric(rows, ctx, samples, "wrapper_overhead_wall", "ms");
    }
}

fn build_observations(
    datasets: &[Dataset],
    case_metadata: &BTreeMap<String, CaseMeta>,
) -> (Vec<&'static str>, Vec<Vec<String>>) {
    let mut rows = Vec::new();
    for dataset in datasets {
        let samples_by_key = group_samples(dataset);
        let mut results: Vec<&ResultRow> = dataset.results.iter().collect();
        results.sort_by_key(|row| {
            (
                row.run_id.clone(),
                row.host_id.clone(),
                row.segment.clone(),
                row.case_id.clone(),
                slice_order(&row.slice_id),
                row.jit_cache_mode.clone(),
                row.arm.clone(),
            )
        });
        for row in results {
            let ctx_meta = case_meta_or_default(case_metadata, &row.case_id);
            let ctx = MetricRowContext {
                dataset,
                row,
                case_meta: &ctx_meta,
            };
            let samples = samples_by_key
                .get(&result_key(row))
                .map_or(&[][..], Vec::as_slice);
            if row.status != "ok" {
                rows.push(observation_row(
                    &ctx,
                    "",
                    "",
                    String::new(),
                    "",
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    &row.flags,
                ));
                continue;
            }
            push_basic_metrics(&mut rows, &ctx, samples);
            push_overhead_metrics(&mut rows, &ctx, samples);
        }
    }
    (OBSERVATIONS_COLUMNS.to_vec(), rows)
}

fn build_samples(datasets: &[Dataset]) -> (Vec<&'static str>, Vec<Vec<String>>) {
    let mut samples: Vec<&SampleRow> = Vec::new();
    for dataset in datasets {
        samples.extend(dataset.samples.iter());
    }
    samples.sort_by_key(|sample| {
        (
            sample.run_id.clone(),
            sample.host_id.clone(),
            sample.case_id.clone(),
            slice_order(&sample.slice_id),
            sample.jit_cache_mode.clone(),
            sample.arm.clone(),
            sample.round,
        )
    });
    let mut rows = Vec::new();
    for sample in samples {
        let mut flags = Vec::new();
        if sample.wall_ratio.is_none() || sample.cpu_ratio.is_none() {
            flags.push("zero_denominator");
        }
        rows.push(vec![
            EXPORT_SCHEMA_VERSION.to_string(),
            sample.run_id.clone(),
            sample.host_id.clone(),
            sample.case_id.clone(),
            sample.segment.clone(),
            sample.slice_id.clone(),
            sample.slice_bytes.to_string(),
            sample.jit_cache_mode.clone(),
            sample.arm.clone(),
            sample.round.to_string(),
            sample.round_order.to_string(),
            fmt_val(sample.shell_wall_ms),
            fmt_val(sample.arm_wall_ms),
            fmt_opt(sample.wall_ratio),
            fmt_val(sample.shell_cpu_ms),
            fmt_val(sample.arm_cpu_ms),
            fmt_opt(sample.cpu_ratio),
            sample.parity_ok.to_string(),
            sample.output_bytes.to_string(),
            sample.exit_code.to_string(),
            sample.case_class.clone(),
            "measured".to_owned(),
            flags.join(";"),
        ]);
    }
    (SAMPLES_EXPORT_COLUMNS.to_vec(), rows)
}

fn expected_combos(root: &Path) -> Result<ExpectedMap, String> {
    let mut expected: ExpectedMap = BTreeMap::new();
    let Ok(text) = fs::read_to_string(root.join("benchmarks/cases.tsv")) else {
        return Ok(expected);
    };
    let table = Table::parse(&text)?;
    for row in &table.rows {
        let id = col(&table, row, "id")?;
        let sizes: Vec<&str> = col(&table, row, "sizes")?
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .collect();
        let modes: Vec<&str> = col(&table, row, "jit_cache_modes")?
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .collect();
        let mut arms = vec!["shell", "pj_serial", "pj_j4", "pj_default"];
        if id.starts_with("wrapper") {
            arms.push("pj_sh");
        }
        for size in &sizes {
            for mode in &modes {
                for arm in &arms {
                    expected.entry(id.to_owned()).or_default().push((
                        (*size).to_owned(),
                        (*mode).to_owned(),
                        (*arm).to_owned(),
                    ));
                }
            }
        }
    }
    Ok(expected)
}

fn coverage_expected_set(
    dataset: &Dataset,
    expected: &ExpectedMap,
) -> BTreeSet<(String, String, String, String)> {
    let mut expected_set: BTreeSet<(String, String, String, String)> = BTreeSet::new();
    for row in &dataset.results {
        if let Some(combos) = expected.get(&row.case_id) {
            for (size, mode, arm) in combos {
                expected_set.insert((row.case_id.clone(), size.clone(), mode.clone(), arm.clone()));
            }
        } else {
            expected_set.insert((
                row.case_id.clone(),
                row.slice_id.clone(),
                row.jit_cache_mode.clone(),
                row.arm.clone(),
            ));
        }
    }
    if dataset.meta.get("run_kind") != "smoke" {
        for (case_id, combos) in expected {
            for (size, mode, arm) in combos {
                expected_set.insert((case_id.clone(), size.clone(), mode.clone(), arm.clone()));
            }
        }
    }
    expected_set
}

fn coverage_row(
    dataset: &Dataset,
    key: &(String, String, String, String),
    expected: &str,
    found: Option<&ResultRow>,
) -> Vec<String> {
    let (status, skip_reason, source_file) = match found {
        Some(row) if row.status == "ok" => ("present".to_owned(), String::new(), "results.tsv"),
        Some(row) => (row.status.clone(), row.skip_reason.clone(), "results.tsv"),
        None => ("missing".to_owned(), String::new(), "manifest"),
    };
    vec![
        EXPORT_SCHEMA_VERSION.to_string(),
        dataset.run_id().to_owned(),
        dataset.host_id().to_owned(),
        key.0.clone(),
        key.1.clone(),
        key.2.clone(),
        key.3.clone(),
        expected.to_owned(),
        status,
        skip_reason,
        source_file.to_owned(),
    ]
}

fn build_coverage(
    root: &Path,
    datasets: &[Dataset],
) -> Result<(Vec<&'static str>, Vec<Vec<String>>), String> {
    let expected = expected_combos(root)?;
    let mut rows = Vec::new();
    for dataset in datasets {
        let mut result_map: BTreeMap<(String, String, String, String), &ResultRow> =
            BTreeMap::new();
        for row in &dataset.results {
            result_map.insert(
                (
                    row.case_id.clone(),
                    row.slice_id.clone(),
                    row.jit_cache_mode.clone(),
                    row.arm.clone(),
                ),
                row,
            );
        }
        let expected_set = coverage_expected_set(dataset, &expected);
        for key in &expected_set {
            let found = result_map.get(key).copied();
            rows.push(coverage_row(dataset, key, "1", found));
        }
        for (key, row) in &result_map {
            if !expected_set.contains(key) {
                rows.push(coverage_row(dataset, key, "0", Some(row)));
            }
        }
    }
    rows.sort();
    Ok((COVERAGE_COLUMNS.to_vec(), rows))
}

fn build_hosts(datasets: &[Dataset]) -> (Vec<String>, Vec<Vec<String>>) {
    let mut headers: Vec<String> = vec!["schema_version".to_owned()];
    for key in META_KEYS.iter().filter(|key| **key != "schema_version") {
        headers.push((*key).to_owned());
    }
    let mut rows = Vec::new();
    for dataset in datasets {
        let mut row = vec![EXPORT_SCHEMA_VERSION.to_string()];
        for key in META_KEYS.iter().filter(|key| **key != "schema_version") {
            row.push(dataset.meta.get(key).to_owned());
        }
        rows.push(row);
    }
    (headers, rows)
}

fn build_cases(
    root: &Path,
    datasets: &[Dataset],
    case_metadata: &BTreeMap<String, CaseMeta>,
) -> Result<(Vec<&'static str>, Vec<Vec<String>>), String> {
    let mut rows = Vec::new();
    if let Ok(text) = fs::read_to_string(root.join("benchmarks/cases.tsv"))
        && let Ok(table) = Table::parse(&text)
    {
        let mut case_rows: Vec<&Vec<String>> = table.rows.iter().collect();
        case_rows.sort_by_key(|row| row.first().cloned().unwrap_or_default());
        for row in case_rows {
            let id = col(&table, row, "id")?;
            let corpus = col(&table, row, "corpus")?;
            let meta = case_metadata.get(id).cloned().unwrap_or_default();
            rows.push(vec![
                EXPORT_SCHEMA_VERSION.to_string(),
                id.to_owned(),
                id.to_owned(),
                col(&table, row, "segment")?.to_owned(),
                col(&table, row, "case_class")?.to_owned(),
                corpus.to_owned(),
                meta.corpus_label,
                meta.license,
                meta.attribution,
                col(&table, row, "provenance")?.to_owned(),
                col(&table, row, "pipeline")?.to_owned(),
                col(&table, row, "sizes")?.to_owned(),
                col(&table, row, "jit_cache_modes")?.to_owned(),
                col(&table, row, "notes")?.to_owned(),
            ]);
        }
        return Ok((CASES_EXPORT_COLUMNS.to_vec(), rows));
    }
    let mut seen: BTreeMap<String, &ResultRow> = BTreeMap::new();
    for dataset in datasets {
        for row in &dataset.results {
            seen.entry(row.case_id.clone()).or_insert(row);
        }
    }
    for (id, row) in seen {
        let meta = case_metadata.get(&id).cloned().unwrap_or_default();
        rows.push(vec![
            EXPORT_SCHEMA_VERSION.to_string(),
            id.clone(),
            row.case_label.clone(),
            row.segment.clone(),
            row.case_class.clone(),
            row.corpus_id.clone(),
            meta.corpus_label,
            meta.license,
            meta.attribution,
            meta.provenance,
            meta.pipeline,
            row.slice_id.clone(),
            row.jit_cache_mode.clone(),
            String::new(),
        ]);
    }
    Ok((CASES_EXPORT_COLUMNS.to_vec(), rows))
}

fn build_assumptions(calc: &Table) -> Result<(Vec<&'static str>, Vec<Vec<String>>), String> {
    let mut base: Option<(String, String, String, String)> = None;
    let per_basis = calc.column("per_basis")?;
    let scenario = calc.column("scenario_id")?;
    let arm = calc.column("arm")?;
    if !calc.rows.is_empty() {
        for row in &calc.rows {
            if row.get(per_basis).map(String::as_str) == Some("per_1000_coding_tasks")
                && row.get(scenario).map(String::as_str) == Some("base")
                && row.get(arm).map(String::as_str) == Some("pj_serial")
            {
                base = Some((
                    col(calc, row, "vcpu_hour_usd")?.to_owned(),
                    col(calc, row, "vcpus")?.to_owned(),
                    col(calc, row, "critical_path")?.to_owned(),
                    col(calc, row, "size_class")?.to_owned(),
                ));
                break;
            }
        }
    }
    let (vh, vc, cp, sz) = base.unwrap_or_else(|| {
        (
            "0.020000/0.050000/0.100000".to_owned(),
            "2/4/8".to_owned(),
            "0.250000/0.500000/1.000000".to_owned(),
            "s".to_owned(),
        )
    });
    let rows_data = [
        (
            "A01",
            "global",
            "locale_envelope",
            "LC_ALL=C",
            "locale",
            "no",
            "Non-C locale falls back for the whole pipeline; locale is an assumption, not a count stage",
        ),
        (
            "A02",
            "global",
            "input_profile",
            "single regular NUL-free file >= 8 MiB for parallel",
            "rule",
            "no",
            "Streamed, multi-file, and NUL inputs may fall back; self-tests cover these paths",
        ),
        (
            "A03",
            "global",
            "wrapper_routing",
            "SHELL=pj-sh routes exact pj-sh -c '<pipeline>' (3 args) only",
            "rule",
            "no",
            "Interactive pj init hooks are separate; pj-sh wrapper overhead is measured",
        ),
        (
            "A04",
            "snapshot",
            "trajectory_snapshot_caveat",
            "n=20 trajectories, 1 model, 1 scaffold, 10 SWE-bench Verified instances",
            "snapshot",
            "no",
            "Snapshot interval, not a population confidence interval; never pooled with NL2Bash",
        ),
        (
            "A05",
            "global",
            "size_classes",
            "xs=16 KiB, s=1 MiB, m=16 MiB, l=64 MiB",
            "bytes",
            "no",
            "Slices cut at last newline at or before target; actual bytes and SHA-256 recorded",
        ),
        (
            "A06",
            "coding_tasks",
            "vcpu_hour_usd",
            &vh,
            "USD per vCPU-hour",
            "yes",
            "Illustrative low/base/high price levers; override with bench_suite calc --vcpu-hour",
        ),
        (
            "A07",
            "coding_tasks",
            "vcpus",
            &vc,
            "vCPUs",
            "yes",
            "Container vCPU levers; override with --vcpus",
        ),
        (
            "A08",
            "coding_tasks",
            "critical_path",
            &cp,
            "fraction",
            "yes",
            "Agent wall critical-path factor; override with --critical-path",
        ),
        (
            "A09",
            "coding_tasks",
            "base_size_class",
            &sz,
            "size class",
            "yes",
            "Base size class; low/high scenarios use xs and m; override with --size",
        ),
        (
            "A10",
            "coding_tasks",
            "token_cost_invariance",
            "llm_cost_delta_usd=0 (byte-identical output; token use assumed unchanged)",
            "USD",
            "no",
            "No token-cost savings claimed; live token check deferred",
        ),
        (
            "A11",
            "pricing",
            "pricing_arms",
            "pj_serial, pj_j4 only",
            "rule",
            "no",
            "pj_default jobs are host-specific and never used for USD pricing",
        ),
        (
            "A12",
            "coding_tasks",
            "fallback_overhead_term",
            "measured fallback overhead x ineligible command count",
            "formula",
            "no",
            "Negative term in replay modeled net savings; CI-includes-zero flag recorded",
        ),
        (
            "A13",
            "coding_tasks",
            "live_ab_stop_rule",
            "stop if static-eligible share < 2.0% or median eligible commands per task = 0",
            "rule",
            "no",
            "Exactly 2.0% clears when median > 0; live A/B deferred",
        ),
    ];
    let mut rows: Vec<Vec<String>> = rows_data
        .iter()
        .map(|(id, scope, name, value, unit, editable, notes)| {
            vec![
                EXPORT_SCHEMA_VERSION.to_string(),
                (*id).to_owned(),
                (*scope).to_owned(),
                (*name).to_owned(),
                (*value).to_owned(),
                (*unit).to_owned(),
                (*editable).to_owned(),
                (*notes).to_owned(),
            ]
        })
        .collect();
    rows.sort_by(|left, right| left[1].cmp(&right[1]));
    Ok((ASSUMPTIONS_COLUMNS.to_vec(), rows))
}

fn build_funnel(census_dir: &Path) -> Result<(Vec<&'static str>, Vec<Vec<String>>), String> {
    let text = fs::read_to_string(census_dir.join("census_funnel.tsv"))
        .map_err(|error| format!("read census_funnel.tsv: {error}"))?;
    let table = Table::parse(&text)?;
    table.require_headers(&FUNNEL_COLUMNS)?;
    let mut rows = Vec::new();
    for row in &table.rows {
        let source_id = col(&table, row, "source_id")?;
        let (source_label, source_kind) = match source_id {
            "nl2bash" => ("NL2Bash all.cm one-liners", "corpus"),
            SNAPSHOT_SOURCE => (
                "DeepSeek V4 Flash SWE-bench trajectories (snapshot)",
                "snapshot",
            ),
            other => (other, "corpus"),
        };
        rows.push(vec![
            EXPORT_SCHEMA_VERSION.to_string(),
            String::new(),
            String::new(),
            source_id.to_owned(),
            source_label.to_owned(),
            source_kind.to_owned(),
            col(&table, row, "lane")?.to_owned(),
            col(&table, row, "stage_order")?.to_owned(),
            col(&table, row, "stage_id")?.to_owned(),
            col(&table, row, "stage_label")?.to_owned(),
            col(&table, row, "numerator")?.to_owned(),
            col(&table, row, "denominator")?.to_owned(),
            col(&table, row, "proportion")?.to_owned(),
            col(&table, row, "ci_low")?.to_owned(),
            col(&table, row, "ci_high")?.to_owned(),
            col(&table, row, "ci_method")?.to_owned(),
            col(&table, row, "n_tasks")?.to_owned(),
            col(&table, row, "evidence_class")?.to_owned(),
            col(&table, row, "notes")?.to_owned(),
        ]);
    }
    Ok((FUNNEL_EXPORT_COLUMNS.to_vec(), rows))
}

fn build_templates(census_dir: &Path) -> Result<(Vec<&'static str>, Vec<Vec<String>>), String> {
    let text = fs::read_to_string(census_dir.join("census_templates.tsv"))
        .map_err(|error| format!("read census_templates.tsv: {error}"))?;
    let table = Table::parse(&text)?;
    table.require_headers(&TEMPLATE_COLUMNS)?;
    let rows = table
        .rows
        .iter()
        .map(|row| {
            Ok(vec![
                EXPORT_SCHEMA_VERSION.to_string(),
                col(&table, row, "source_id")?.to_owned(),
                col(&table, row, "rank")?.to_owned(),
                col(&table, row, "template_id")?.to_owned(),
                col(&table, row, "template_label")?.to_owned(),
                col(&table, row, "category")?.to_owned(),
                col(&table, row, "count")?.to_owned(),
                col(&table, row, "share_of_commands")?.to_owned(),
                col(&table, row, "share_of_pipelines")?.to_owned(),
            ])
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok((TEMPLATES_EXPORT_COLUMNS.to_vec(), rows))
}

fn build_per_task(census_dir: &Path) -> Result<(Vec<&'static str>, Vec<Vec<String>>), String> {
    let text = fs::read_to_string(census_dir.join("census_per_task.tsv"))
        .map_err(|error| format!("read census_per_task.tsv: {error}"))?;
    let table = Table::parse(&text)?;
    table.require_headers(&PER_TASK_COLUMNS)?;
    let mut rows = Vec::new();
    for row in &table.rows {
        let commands = col(&table, row, "command_count")?
            .parse::<u64>()
            .map_err(|error| format!("invalid command_count: {error}"))?;
        let eligible = col(&table, row, "static_eligible_count")?
            .parse::<u64>()
            .map_err(|error| format!("invalid static_eligible_count: {error}"))?;
        let share = if commands == 0 {
            0.0
        } else {
            f64::from(u32::try_from(eligible).unwrap_or(u32::MAX))
                / f64::from(u32::try_from(commands).unwrap_or(u32::MAX))
        };
        rows.push(vec![
            EXPORT_SCHEMA_VERSION.to_string(),
            col(&table, row, "source_id")?.to_owned(),
            col(&table, row, "task_id")?.to_owned(),
            col(&table, row, "mode")?.to_owned(),
            col(&table, row, "instance_id")?.to_owned(),
            commands.to_string(),
            col(&table, row, "single_pipeline_count")?.to_owned(),
            eligible.to_string(),
            fmt_val(share),
            String::new(),
            String::new(),
        ]);
    }
    rows.sort_by(|left, right| left[2].cmp(&right[2]));
    Ok((PER_TASK_EXPORT_COLUMNS.to_vec(), rows))
}

fn build_replay_per_task(
    replay_dir: &Path,
) -> Result<(Vec<&'static str>, Vec<Vec<String>>), String> {
    let text = fs::read_to_string(replay_dir.join("replay_per_task.tsv"))
        .map_err(|error| format!("read replay_per_task.tsv: {error}"))?;
    let table = Table::parse(&text)?;
    table.require_headers(&RAW_REPLAY_PER_TASK_COLUMNS)?;
    let mut rows = Vec::new();
    for row in &table.rows {
        if col(&table, row, "evidence_class")? != "modeled"
            || col(&table, row, "outcome")? != "not_applicable"
        {
            return Err("replay_per_task.tsv contains non-modeled or claimable rows".to_owned());
        }
        let ms = |field: &str| -> Result<f64, String> {
            let value = col(&table, row, field)?
                .parse::<f64>()
                .map_err(|error| format!("invalid {field}: {error}"))?;
            if !value.is_finite() {
                return Err(format!("non-finite {field}"));
            }
            Ok(value / 1000.0)
        };
        let seconds = |field: &str| -> Result<f64, String> {
            let value = col(&table, row, field)?
                .parse::<f64>()
                .map_err(|error| format!("invalid {field}: {error}"))?;
            if !value.is_finite() {
                return Err(format!("non-finite {field}"));
            }
            Ok(value)
        };
        rows.push(vec![
            EXPORT_SCHEMA_VERSION.to_string(),
            col(&table, row, "run_id")?.to_owned(),
            col(&table, row, "host_id")?.to_owned(),
            col(&table, row, "source_id")?.to_owned(),
            col(&table, row, "task_id")?.to_owned(),
            col(&table, row, "mode")?.to_owned(),
            col(&table, row, "instance_id")?.to_owned(),
            col(&table, row, "eligible_commands")?.to_owned(),
            col(&table, row, "mapped_commands")?.to_owned(),
            col(&table, row, "mapped_coverage")?.to_owned(),
            col(&table, row, "size_class")?.to_owned(),
            col(&table, row, "arm")?.to_owned(),
            fmt_val(ms("eligible_wall_saved_ms")?),
            fmt_val(ms("eligible_cpu_saved_ms")?),
            fmt_val(ms("fallback_wall_overhead_ms")?),
            fmt_val(seconds("modeled_net_wall_saved_s")?),
            fmt_val(seconds("modeled_net_cpu_saved_s")?),
            "modeled".to_owned(),
        ]);
    }
    Ok((REPLAY_PER_TASK_EXPORT_COLUMNS.to_vec(), rows))
}

fn build_scenarios(calc_dir: &Path) -> Result<(Vec<&'static str>, Vec<Vec<String>>), String> {
    let text = fs::read_to_string(calc_dir.join("calc.tsv"))
        .map_err(|error| format!("read calc.tsv: {error}"))?;
    let table = Table::parse(&text)?;
    table.require_headers(&CALC_COLUMNS)?;
    let mut rows = Vec::new();
    for row in &table.rows {
        let arm = col(&table, row, "arm")?;
        if !PRICING_ARMS.contains(&arm) {
            return Err(format!("calc.tsv contains non-pricing arm {arm:?}"));
        }
        let evidence = col(&table, row, "evidence_class")?;
        if !matches!(evidence, "measured" | "modeled") {
            return Err(format!(
                "calc.tsv contains invalid evidence_class {evidence:?}"
            ));
        }
        rows.push(vec![
            EXPORT_SCHEMA_VERSION.to_string(),
            col(&table, row, "run_id")?.to_owned(),
            col(&table, row, "host_id")?.to_owned(),
            col(&table, row, "source_id")?.to_owned(),
            col(&table, row, "scope")?.to_owned(),
            col(&table, row, "per_basis")?.to_owned(),
            arm.to_owned(),
            col(&table, row, "size_class")?.to_owned(),
            col(&table, row, "scenario_id")?.to_owned(),
            col(&table, row, "vcpu_hour_usd")?.to_owned(),
            col(&table, row, "vcpus")?.to_owned(),
            col(&table, row, "critical_path")?.to_owned(),
            col(&table, row, "metric")?.to_owned(),
            col(&table, row, "value")?.to_owned(),
            col(&table, row, "unit")?.to_owned(),
            evidence.to_owned(),
            col(&table, row, "coverage")?.to_owned(),
            col(&table, row, "formula_version")?.to_owned(),
            col(&table, row, "notes")?.to_owned(),
        ]);
    }
    Ok((SCENARIOS_COLUMNS.to_vec(), rows))
}

fn build_sensitivity(calc_dir: &Path) -> Result<(Vec<&'static str>, Vec<Vec<String>>), String> {
    let text = fs::read_to_string(calc_dir.join("calc_sensitivity.tsv"))
        .map_err(|error| format!("read calc_sensitivity.tsv: {error}"))?;
    let table = Table::parse(&text)?;
    table.require_headers(&SENSITIVITY_COLUMNS)?;
    let mut rows = Vec::new();
    for row in &table.rows {
        if col(&table, row, "evidence_class")? != "modeled" {
            return Err("calc_sensitivity.tsv must contain only modeled rows".to_owned());
        }
        let arm = col(&table, row, "arm")?;
        if !PRICING_ARMS.contains(&arm) {
            return Err(format!(
                "calc_sensitivity.tsv contains non-pricing arm {arm:?}"
            ));
        }
        rows.push(vec![
            EXPORT_SCHEMA_VERSION.to_string(),
            col(&table, row, "run_id")?.to_owned(),
            col(&table, row, "host_id")?.to_owned(),
            col(&table, row, "source_id")?.to_owned(),
            col(&table, row, "lever")?.to_owned(),
            arm.to_owned(),
            col(&table, row, "low_input")?.to_owned(),
            col(&table, row, "base_input")?.to_owned(),
            col(&table, row, "high_input")?.to_owned(),
            col(&table, row, "metric")?.to_owned(),
            col(&table, row, "low_value")?.to_owned(),
            col(&table, row, "base_value")?.to_owned(),
            col(&table, row, "high_value")?.to_owned(),
            col(&table, row, "unit")?.to_owned(),
            col(&table, row, "per_basis")?.to_owned(),
            col(&table, row, "evidence_class")?.to_owned(),
            col(&table, row, "formula_version")?.to_owned(),
            col(&table, row, "notes")?.to_owned(),
        ]);
    }
    Ok((SENSITIVITY_EXPORT_COLUMNS.to_vec(), rows))
}

struct ChartDef {
    id: &'static str,
    title: &'static str,
    question: &'static str,
    files: &'static [&'static str],
    columns: &'static [&'static str],
    filters: &'static [&'static str],
    encoding: &'static [(&'static str, &'static str)],
    notes: &'static str,
    guardrails: &'static str,
}

const CHARTS: [ChartDef; 10] = [
    ChartDef {
        id: "speedup_by_size",
        title: "Speedup by input size",
        question: "How does speedup scale with input size per segment?",
        files: &["observations.csv"],
        columns: &[
            "segment",
            "case_class",
            "evidence_class",
            "metric",
            "arm",
            "slice_bytes",
            "value",
            "ci_low",
            "ci_high",
            "host_label",
            "outcome",
        ],
        filters: &[
            "case_class=headline",
            "evidence_class=measured",
            "metric=wall_ratio",
            "arm in pj_serial,pj_j4,pj_default",
        ],
        encoding: &[
            ("x", "slice_bytes (log scale)"),
            ("y", "value"),
            ("color", "arm"),
            ("facet", "host_label"),
            ("error_bars", "ci_low, ci_high"),
            ("reference_lines", "y=1"),
        ],
        notes: "Inconclusive rows (CI spans 1.0) must be shown neutrally without a win claim.",
        guardrails: "Never pool hosts or sizes; no significance stars; no smoothing.",
    },
    ChartDef {
        id: "arm_comparison",
        title: "Serial vs 4-job vs default arm",
        question: "How do serial fusion, 4-job, and default jobs compare per case?",
        files: &["observations.csv"],
        columns: &[
            "case_id",
            "arm",
            "arm_label",
            "value",
            "ci_low",
            "ci_high",
            "segment",
            "host_label",
            "metric",
            "case_class",
            "evidence_class",
        ],
        filters: &[
            "case_class=headline",
            "evidence_class=measured",
            "metric=wall_ratio",
        ],
        encoding: &[
            ("x", "arm_label"),
            ("y", "value"),
            ("facet", "case_id x host_label"),
            ("color", "segment"),
            ("error_bars", "ci_low, ci_high"),
        ],
        notes: "pj_default is host-specific and is never used for USD pricing.",
        guardrails: "Show raw n and CI; never pool hosts.",
    },
    ChartDef {
        id: "wall_vs_cpu_tradeoff",
        title: "Wall vs CPU tradeoff",
        question: "When does a wall-time win cost more CPU?",
        files: &["observations.csv"],
        columns: &[
            "case_id",
            "slice_id",
            "arm",
            "segment",
            "host_label",
            "metric",
            "value",
            "ci_low",
            "ci_high",
            "case_class",
            "evidence_class",
        ],
        filters: &[
            "metric in wall_ratio,cpu_ratio",
            "case_class=headline",
            "evidence_class=measured",
        ],
        encoding: &[
            ("x", "wall_ratio"),
            ("y", "cpu_ratio"),
            ("color", "arm"),
            ("shape", "segment"),
            ("reference_lines", "x=1, y=1"),
            ("error_bars", "ci_low, ci_high"),
        ],
        notes: "Points below x=1 or y=1 are slower than the shell baseline; parallel arms can spend more CPU.",
        guardrails: "Do not hide points with CI crossing 1; never pool hosts.",
    },
    ChartDef {
        id: "cold_vs_warm_tier2",
        title: "Cold vs warm Tier 2 JIT",
        question: "What does first-call JIT compile cost?",
        files: &["observations.csv"],
        columns: &[
            "case_id",
            "jit_cache_mode",
            "metric",
            "value",
            "ci_low",
            "ci_high",
            "host_label",
            "case_class",
            "evidence_class",
        ],
        filters: &[
            "case_id=analysis-sum",
            "metric=wall_ratio",
            "jit_cache_mode in cold,warm",
        ],
        encoding: &[
            ("x", "jit_cache_mode"),
            ("y", "value"),
            ("facet", "host_label"),
            ("error_bars", "ci_low, ci_high"),
        ],
        notes: "Cold and warm JIT rows must stay separate and are never merged.",
        guardrails: "Show raw samples; no smoothing.",
    },
    ChartDef {
        id: "fallback_overhead",
        title: "Fallback and wrapper overhead",
        question: "What happens when pj falls back or uses a wrapper?",
        files: &["observations.csv", "coverage.csv"],
        columns: &[
            "case_id",
            "arm",
            "metric",
            "value",
            "ci_low",
            "ci_high",
            "flags",
            "outcome",
            "exclusion_reason",
            "case_class",
            "status",
            "skip_reason",
        ],
        filters: &[
            "case_class=fallback",
            "metric in fallback_overhead_wall_pct,fallback_overhead_wall,fallback_overhead_cpu,wrapper_overhead_wall",
        ],
        encoding: &[
            ("x", "case_id"),
            ("y", "value"),
            ("color", "flags"),
            ("error_bars", "ci_low, ci_high"),
            ("reference_lines", "y=0"),
        ],
        notes: "Skipped rows are explicit in coverage.csv with blank metrics and skip_reason.",
        guardrails: "Fallback and wrapper rows are never headline claims.",
    },
    ChartDef {
        id: "routing_funnel",
        title: "Coding-agent routing funnel",
        question: "Which commands can pj fuse?",
        files: &["funnel.csv", "assumptions.csv"],
        columns: &[
            "source_id",
            "source_label",
            "source_kind",
            "lane",
            "stage_order",
            "stage_id",
            "stage_label",
            "numerator",
            "denominator",
            "proportion",
            "ci_low",
            "ci_high",
            "ci_method",
            "n_tasks",
            "evidence_class",
            "notes",
            "assumption_id",
        ],
        filters: &["lane=census"],
        encoding: &[
            ("x", "stage_order"),
            ("y", "proportion"),
            ("facet", "source_id"),
            ("error_bars", "ci_low, ci_high for wilson_binomial"),
        ],
        notes: "One facet per source, never pooled; LC_ALL=C requirement is an assumption, not a count stage.",
        guardrails: "NL2Bash is descriptive; snapshot interval is not a population CI; n=20 caveat.",
    },
    ChartDef {
        id: "template_frequency",
        title: "Command template frequency",
        question: "Which pipeline shapes dominate?",
        files: &["templates.csv"],
        columns: &[
            "source_id",
            "rank",
            "template_id",
            "template_label",
            "category",
            "count",
            "share_of_commands",
            "share_of_pipelines",
        ],
        filters: &["top N per source_id per category"],
        encoding: &[
            ("x", "count"),
            ("y", "template_label"),
            ("color", "category"),
            ("facet", "source_id"),
        ],
        notes: "Normalized templates replace arguments with <arg>; raw commands are never exported.",
        guardrails: "Never pool NL2Bash and trajectory sources.",
    },
    ChartDef {
        id: "per_task_views",
        title: "Per-task eligibility and modeled savings",
        question: "How many eligible commands per task and what is modeled savings?",
        files: &["per_task.csv", "replay_per_task.csv"],
        columns: &[
            "source_id",
            "task_id",
            "instance_id",
            "command_count",
            "static_eligible_count",
            "eligible_share",
            "size_class",
            "arm",
            "modeled_net_wall_s",
            "modeled_net_cpu_s",
            "evidence_class",
        ],
        filters: &["source_id=swe-deepseek-v4-flash", "size_class=base"],
        encoding: &[
            ("x", "size_class or instance_id"),
            ("y", "modeled_net_wall_s or eligible_share"),
            ("facet", "arm"),
            ("points", "every instance shown"),
        ],
        notes: "Snapshot n=20 trajectories, 1 model, 1 scaffold; modeled rows are not observed.",
        guardrails: "Show every point; no smooth density; never headline claims.",
    },
    ChartDef {
        id: "savings_tornado",
        title: "Modeled savings sensitivity",
        question: "Which assumption drives modeled USD/wall savings?",
        files: &["sensitivity.csv"],
        columns: &[
            "lever",
            "arm",
            "low_input",
            "base_input",
            "high_input",
            "metric",
            "low_value",
            "base_value",
            "high_value",
            "unit",
            "per_basis",
            "evidence_class",
            "formula_version",
        ],
        filters: &[
            "metric in container_usd,wall_saved_s",
            "per_basis=per_1000_coding_tasks",
        ],
        encoding: &[
            ("y", "lever"),
            ("x", "low/high delta from base"),
            ("labels", "input values and base value"),
            ("color", "metric"),
        ],
        notes: "One-way sensitivity with other levers at base; defaults are editable calculator inputs.",
        guardrails: "Modeled evidence only; default jobs never priced; no token savings claimed.",
    },
    ChartDef {
        id: "where_not_helped",
        title: "Where pj does not help",
        question: "What is slower, inconclusive, or skipped?",
        files: &["observations.csv", "coverage.csv", "assumptions.csv"],
        columns: &[
            "outcome",
            "exclusion_reason",
            "status",
            "skip_reason",
            "case_id",
            "arm",
            "metric",
            "flags",
            "assumption_id",
        ],
        filters: &[
            "outcome in inconclusive,regression",
            "coverage status in skipped,failed,missing",
        ],
        encoding: &[
            ("layout", "table or annotation strip"),
            ("annotations", "exclusion_reason, skip_reason, assumptions"),
        ],
        notes: "CI spanning 1.0 is inconclusive, never a win; skipped rows stay visible.",
        guardrails: "Never hide skipped rows or inconclusive CI crossing 1.",
    },
];

fn build_charts_json() -> String {
    let mut entries = Vec::new();
    for chart in &CHARTS {
        let files = json_array(
            &chart
                .files
                .iter()
                .map(|s| (*s).to_owned())
                .collect::<Vec<_>>(),
        );
        let columns = json_array(
            &chart
                .columns
                .iter()
                .map(|s| (*s).to_owned())
                .collect::<Vec<_>>(),
        );
        let filters = json_array(
            &chart
                .filters
                .iter()
                .map(|s| (*s).to_owned())
                .collect::<Vec<_>>(),
        );
        let encoding_pairs: Vec<(String, String)> = chart
            .encoding
            .iter()
            .map(|(key, value)| ((*key).to_owned(), json_string(value)))
            .collect();
        entries.push(json_object(&[
            ("chart_id".to_owned(), json_string(chart.id)),
            ("title".to_owned(), json_string(chart.title)),
            ("question".to_owned(), json_string(chart.question)),
            ("files".to_owned(), files),
            ("columns".to_owned(), columns),
            ("filters".to_owned(), filters),
            ("encoding".to_owned(), json_object(&encoding_pairs)),
            ("notes".to_owned(), json_string(chart.notes)),
            ("guardrails".to_owned(), json_string(chart.guardrails)),
        ]));
    }
    format!(
        "{{\n  \"charts_version\": {},\n  \"charts\": [\n    {}\n  ]\n}}\n",
        json_string(CHARTS_VERSION),
        entries.join(",\n    ")
    )
}

const INTEGER_COLUMNS: [&str; 24] = [
    "schema_version",
    "n",
    "jobs",
    "slice_bytes",
    "round",
    "round_order",
    "output_bytes",
    "exit_code",
    "parity_ok",
    "headline_eligible",
    "is_primary_host",
    "host_headline_eligible",
    "emulated",
    "stage_order",
    "numerator",
    "denominator",
    "n_tasks",
    "rank",
    "count",
    "command_count",
    "single_pipeline_count",
    "static_eligible_count",
    "eligible_commands",
    "mapped_commands",
];
const RATIO_COLUMNS: [&str; 8] = [
    "proportion",
    "share_of_commands",
    "share_of_pipelines",
    "eligible_share",
    "mapped_coverage",
    "wall_ratio",
    "cpu_ratio",
    "critical_path",
];
const NUMERIC_COLUMNS: [&str; 13] = [
    "value",
    "mad",
    "ci_low",
    "ci_high",
    "baseline_value",
    "low_value",
    "base_value",
    "high_value",
    "wall_saved_s",
    "cpu_saved_s",
    "modeled_net_wall_s",
    "modeled_net_cpu_s",
    "fallback_overhead_s",
];

fn column_unit(column: &str) -> &'static str {
    if column.contains("usd") {
        return "USD";
    }
    if column == "vcpus" {
        return "vCPUs";
    }
    if RATIO_COLUMNS.contains(&column) {
        return "ratio";
    }
    for (suffix, unit) in [
        ("_pct", "pct"),
        ("_ms", "ms"),
        ("_s", "s"),
        ("_utc", "UTC timestamp"),
    ] {
        if column.ends_with(suffix) {
            return unit;
        }
    }
    if column == "wrapper_overhead_wall" {
        return "ms";
    }
    if column.ends_with("_id") || column.contains("sha256") {
        return "identifier";
    }
    if INTEGER_COLUMNS.contains(&column) {
        "count"
    } else {
        ""
    }
}

fn column_data_type(column: &str, unit: &str) -> &'static str {
    if INTEGER_COLUMNS.contains(&column) {
        "integer"
    } else if !unit.is_empty() || NUMERIC_COLUMNS.contains(&column) {
        "number"
    } else {
        "string"
    }
}

fn column_allowed(column: &str) -> &'static str {
    match column {
        "evidence_class" => "measured|modeled|observed",
        "outcome" => "faster|inconclusive|regression|baseline|not_applicable",
        "case_class" => "headline|fallback|self_test",
        "segment" => "search_extraction|analysis_aggregation|coding_tasks|fallback|self_test",
        "jit_cache_mode" => "none|warm|cold",
        "arm" => "shell|pj_serial|pj_j4|pj_default|pj_sh",
        "status" => "ok|skipped|failed|present|missing",
        "category" => "eligible|ineligible",
        _ => "",
    }
}

fn column_meta(file: &str, column: &str) -> (&'static str, &'static str, &'static str) {
    let _ = file;
    let unit = column_unit(column);
    (column_data_type(column, unit), unit, column_allowed(column))
}

fn column_description(file: &str, column: &str) -> String {
    match (file, column) {
        (_, "schema_version") => "Schema version of this table (1).".to_owned(),
        (_, "run_id") => "Measured run identifier (empty for pure census lanes).".to_owned(),
        (_, "host_id") => "Host identifier (empty for pure census lanes).".to_owned(),
        ("observations.csv", "metric") => "Observation metric name; blank only for skipped/failed coverage rows.".to_owned(),
        ("observations.csv", "value") => "Median estimate; blank for skipped/failed or zero-denominator ratios.".to_owned(),
        ("observations.csv", "flags") => "Semicolon-separated flags (for example zero_denominator, zero_cpu_baseline, forced_jit_fallback); blank value/CI means no claim.".to_owned(),
        ("observations.csv", "baseline_value") => "Shell baseline median for paired rows; blank for absolute times.".to_owned(),
        ("observations.csv", "ci_low" | "ci_high") => "95% paired percentile bootstrap interval bound when defined; blank for absolute times or zero denominator.".to_owned(),
        ("coverage.csv", "status") => "present, skipped, failed, or missing; skipped rows carry skip_reason.".to_owned(),
        ("scenarios.csv", "per_basis") => "per_1000_eligible_calls (measured) or per_1000_coding_tasks (modeled).".to_owned(),
        ("scenarios.csv", "metric") => "Wall/CPU/agent/container/USD metric; llm_cost_delta_usd is always 0 (no token savings claimed).".to_owned(),
        ("sensitivity.csv", "lever") => "One-way lever: vcpu_hour_usd, vcpus, critical_path, or size_class.".to_owned(),
        ("funnel.csv", "notes") => "Locale envelope (LC_ALL=C) is recorded here as an assumption, not a count stage.".to_owned(),
        ("assumptions.csv", "editable") => "Whether the assumption is an editable calculator input (yes/no).".to_owned(),
        _ => format!("{file} column {column}; see DATA_DICTIONARY.md for types, units, ordering, and guardrails."),
    }
}

fn build_dictionary_files(
    tables: &BTreeMap<String, (Vec<String>, Vec<Vec<String>>)>,
) -> (String, String) {
    let file_order = [
        "observations.csv",
        "samples.csv",
        "coverage.csv",
        "hosts.csv",
        "cases.csv",
        "assumptions.csv",
        "funnel.csv",
        "templates.csv",
        "per_task.csv",
        "replay_per_task.csv",
        "scenarios.csv",
        "sensitivity.csv",
    ];
    let mut json_files = Vec::new();
    let mut md = String::new();
    md.push_str("# Benchmark Suite Export Data Dictionary\n\n");
    let _ = writeln!(
        md,
        "Data dictionary version `{DATA_DICTIONARY_VERSION}`. Generated from the same schema constants as the export CSV headers. Units, allowed values, null/skip semantics, ranking, precision, guardrails, and the chart map are listed below.\n"
    );
    md.push_str("## Files and columns\n\n");
    for file in file_order {
        let Some((headers, rows)) = tables.get(file) else {
            continue;
        };
        let mut column_entries = Vec::new();
        let _ = writeln!(md, "### `{file}`\n");
        let _ = writeln!(md, "Rows: {} (excluding header).\n", rows.len());
        md.push_str("| Column | Type | Unit | Allowed values | Description |\n| --- | --- | --- | --- | --- |\n");
        for column in headers {
            let (data_type, unit, allowed) = column_meta(file, column);
            let description = column_description(file, column);
            let allowed_json = if allowed.is_empty() {
                "[]".to_owned()
            } else {
                json_array(&allowed.split('|').map(str::to_owned).collect::<Vec<_>>())
            };
            column_entries.push(json_object(&[
                ("name".to_owned(), json_string(column)),
                ("type".to_owned(), json_string(data_type)),
                ("unit".to_owned(), json_string(unit)),
                ("allowed_values".to_owned(), allowed_json),
                ("description".to_owned(), json_string(&description)),
            ]));
            let _ = writeln!(
                md,
                "| `{column}` | {data_type} | {} | {} | {} |",
                if unit.is_empty() { "—" } else { unit },
                if allowed.is_empty() { "—" } else { allowed },
                description.replace('|', "\\|")
            );
        }
        md.push('\n');
        json_files.push(format!(
            "    {}",
            json_object(&[
                ("file".to_owned(), json_string(file)),
                ("rows".to_owned(), rows.len().to_string()),
                (
                    "columns".to_owned(),
                    format!("[{}]", column_entries.join(", "))
                ),
            ])
        ));
    }
    let labels = json_object(&[
        ("evidence_class".to_owned(), json_array(&["measured".to_owned(), "modeled".to_owned(), "observed (deferred)".to_owned()])),
        ("outcome".to_owned(), json_array(&["faster".to_owned(), "inconclusive".to_owned(), "regression".to_owned(), "baseline".to_owned(), "not_applicable".to_owned()])),
        ("rules".to_owned(), json_array(&[
            "faster requires headline_eligible=1, n>=5, ci_low>1.0 and ci_low<=ci_high".to_owned(),
            "regression requires headline_eligible=1 and ci_high<1.0".to_owned(),
            "inconclusive when CI spans 1.0 or n<5; all-inconclusive data is valid (no headline claim)".to_owned(),
            "baseline is the shell arm; not_applicable for fallback, self-test, skipped, modeled, zero_baseline".to_owned(),
        ])),
    ]);
    let guardrails = [
        "Never pool hosts, sources, cases, or slice sizes; host_id and source_id exist on every row.",
        "pj_default jobs are host-specific and never used for USD pricing; only pj_serial and pj_j4 enter pricing inputs.",
        "Raw runs default n=7 (smoke n=1); every raw sample is in samples.csv; no smoothing; no significance stars.",
        "Inconclusive = outcome=inconclusive (CI spans 1.0 or n<min_claim_runs); never show as a win.",
        "evidence_class separates measured, modeled, and deferred observed; modeled rows are never headline claims.",
        "Cold and warm JIT rows stay separate (jit_cache_mode).",
        "Per-case noisy, emulated host, dirty source, and skipped rows are excluded from headline via headline_eligible=0 + exclusion_reason.",
        "Claims cover only the curated eligible catalog, not all shell pipelines.",
        "No raw commands or corpus contents appear in exports; only aggregates, normalized templates, and measured/modeled numbers.",
        "Skipped rows are explicit (coverage.csv and blank-metric observations.csv rows with skip_reason); failed rows stay failed.",
    ];
    let mut json_guardrails = Vec::new();
    md.push_str("## Labels, ordering, precision, and nulls\n\n");
    md.push_str("- `evidence_class`: `measured`, `modeled`, or deferred `observed`. Labels are separate from `outcome`.\n");
    md.push_str("- `outcome`: `faster` requires `headline_eligible=1`, `n >= 5`, `ci_low > 1.0`, and `ci_low <= ci_high`; `regression` requires `headline_eligible=1` and `ci_high < 1.0`; CI spanning 1.0 or `n < 5` is `inconclusive`; the shell arm is `baseline`; fallback, self-test, skipped, modeled, and zero-baseline rows are `not_applicable`.\n");
    md.push_str("- Canonical ordering: hosts primary-first then `host_id`; rows within tables sort by run, host, case, slice order (`xs`,`s`,`m`,`l`), cache mode (`none`,`warm`,`cold`), arm, metric, statistic (or documented table key). Same inputs produce byte-identical files; shuffled input order produces the same canonical ordering.\n");
    md.push_str("- Precision: raw measured values keep microsecond/ratio precision in CSV (6 decimal places for ms/ratios/percent); round only at display. Decimal dot, UTF-8, RFC 4180 quoting, LF line endings. No thousands separators.\n");
    md.push_str("- Nulls/skips: blank `value`/`ci_low`/`ci_high` mean skipped/failed (`status` + `skip_reason`) or zero-denominator ratios flagged `zero_denominator` (or `zero_cpu_baseline`); non-finite numbers never appear. Failed rows stay `status=failed` and are never relabeled skipped.\n\n");
    md.push_str("## Guardrails\n\n");
    for guardrail in guardrails {
        let _ = writeln!(md, "- {guardrail}");
        json_guardrails.push(json_string(guardrail));
    }
    md.push_str(
        "\n## Chart map (`charts.json`)\n\n| chart_id | Question | Files |\n| --- | --- | --- |\n",
    );
    for chart in &CHARTS {
        let _ = writeln!(
            md,
            "| `{}` | {} | {} |",
            chart.id,
            chart.question.replace('|', "\\|"),
            chart.files.join(", ")
        );
    }
    md.push_str("\nEvery chart specification in `charts.json` lists real files and columns included in this export; see `manifest.json` for input/output SHA-256 hashes and row counts.\n");
    let json = format!(
        "{{\n  \"data_dictionary_version\": {},\n  \"files\": [\n{}\n  ],\n  \"labels\": {},\n  \"order\": \"hosts primary-first then host_id; rows by run, host, case, slice xs<s<m<l, cache none<warm<cold, arm shell<pj_serial<pj_j4<pj_default<pj_sh, metric, statistic\",\n  \"precision\": \"raw CSV precision (6 decimal places); round only at display; decimal dot; RFC 4180 quoting; UTF-8\",\n  \"nulls\": \"blank value/CI for skipped/failed rows (with skip_reason) or zero-denominator ratios with zero_denominator/zero_cpu_baseline flags; no non-finite numbers\",\n  \"guardrails\": [{}],\n  \"chart_map\": {},\n  \"charts_version\": {}\n}}\n",
        json_string(DATA_DICTIONARY_VERSION),
        json_files.join(",\n"),
        labels,
        json_guardrails.join(", "),
        json_array(
            &CHARTS
                .iter()
                .map(|chart| chart.id.to_owned())
                .collect::<Vec<_>>()
        ),
        json_string(CHARTS_VERSION)
    );
    (json, md)
}

fn sha256_text(text: &str) -> String {
    common::sha256_hex(text.as_bytes())
}

fn relative_to_root(root: &Path, path: &Path) -> String {
    let root_abs = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let path_abs = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    match path_abs.strip_prefix(&root_abs) {
        Ok(relative) => relative.to_string_lossy().replace('\\', "/"),
        Err(_) => path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        ),
    }
}

fn file_rows(content: &str) -> usize {
    content.lines().count().saturating_sub(1)
}

fn input_entries(
    root: &Path,
    datasets: &[Dataset],
    census_dir: &Path,
    replay_dir: &Path,
    calc_dir: &Path,
) -> Result<Vec<(String, String, usize)>, String> {
    let mut paths: Vec<PathBuf> = Vec::new();
    for dataset in datasets {
        for name in ["meta.tsv", "results.tsv", "samples.tsv"] {
            paths.push(dataset.dir.join(name));
        }
    }
    for dir in [census_dir, replay_dir, calc_dir] {
        let entries =
            fs::read_dir(dir).map_err(|error| format!("read {}: {error}", dir.display()))?;
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_file() {
                paths.push(path);
            }
        }
    }
    let mut named: Vec<(String, PathBuf)> = paths
        .into_iter()
        .map(|path| (relative_to_root(root, &path), path))
        .collect();
    named.sort_by(|left, right| left.0.cmp(&right.0));
    let mut entries = Vec::new();
    for (relative, path) in named {
        let bytes = fs::read(&path).map_err(|error| format!("read {}: {error}", path.display()))?;
        let sha = common::sha256_hex(&bytes);
        let text = String::from_utf8_lossy(&bytes);
        entries.push((relative, sha, file_rows(&text)));
    }
    Ok(entries)
}

fn build_manifest(
    root: &Path,
    datasets: &[Dataset],
    census_dir: &Path,
    replay_dir: &Path,
    calc_dir: &Path,
    outputs: &BTreeMap<String, (String, usize, Vec<String>)>,
) -> Result<String, String> {
    let inputs = input_entries(root, datasets, census_dir, replay_dir, calc_dir)?;
    let mut fingerprint = common::Sha256::new();
    for (path, sha, _) in &inputs {
        fingerprint.update(path.as_bytes());
        fingerprint.update(sha.as_bytes());
    }
    let export_id = format!(
        "export-{}",
        &common::hex_bytes(&fingerprint.finalize())[..12]
    );
    let run_ids: Vec<String> = datasets
        .iter()
        .map(|dataset| dataset.run_id().to_owned())
        .collect();
    let generator_commit = datasets
        .first()
        .map(|dataset| dataset.meta.get("git_commit").to_owned())
        .unwrap_or_default();
    let input_entries_json: Vec<String> = inputs
        .iter()
        .map(|(path, sha, rows)| {
            json_object(&[
                ("path".to_owned(), json_string(path)),
                ("sha256".to_owned(), json_string(sha)),
                ("rows".to_owned(), rows.to_string()),
            ])
        })
        .collect();
    let output_entries_json: Vec<String> = outputs
        .iter()
        .map(|(file, (sha, rows, columns))| {
            json_object(&[
                ("file".to_owned(), json_string(file)),
                ("sha256".to_owned(), json_string(sha)),
                ("rows".to_owned(), rows.to_string()),
                ("columns".to_owned(), json_array(columns)),
            ])
        })
        .collect();
    Ok(format!(
        "{{\n  \"export_schema_version\": {EXPORT_SCHEMA_VERSION},\n  \"export_id\": {},\n  \"run_ids\": {},\n  \"generator_commit\": {},\n  \"claim_policy_version\": {},\n  \"schema_versions\": {{\"raw\": 1, \"export\": {EXPORT_SCHEMA_VERSION}}},\n  \"inputs\": [\n    {}\n  ],\n  \"outputs\": [\n    {}\n  ],\n  \"data_dictionary_version\": {},\n  \"charts_version\": {}\n}}\n",
        json_string(&export_id),
        json_array(&run_ids),
        json_string(&generator_commit),
        json_string(CLAIM_POLICY_VERSION),
        input_entries_json.join(",\n    "),
        output_entries_json.join(",\n    "),
        json_string(DATA_DICTIONARY_VERSION),
        json_string(CHARTS_VERSION)
    ))
}

struct ExportArgs {
    root: PathBuf,
    inputs: Vec<PathBuf>,
    census: Option<PathBuf>,
    replay: Option<PathBuf>,
    calc: Option<PathBuf>,
    out: Option<PathBuf>,
    check: bool,
}

fn parse_export_args(args: &[String]) -> Result<ExportArgs, String> {
    let mut root = std::env::current_dir().map_err(|error| format!("cwd: {error}"))?;
    let mut inputs = Vec::new();
    let mut census = None;
    let mut replay = None;
    let mut calc = None;
    let mut out = None;
    let mut check = false;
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
            "--out" => {
                index += 1;
                out = Some(PathBuf::from(
                    args.get(index)
                        .ok_or_else(|| "missing value for --out".to_owned())?,
                ));
            }
            "--census" | "--replay" | "--calc" => {
                index += 1;
                let value = PathBuf::from(
                    args.get(index)
                        .ok_or_else(|| format!("missing value for {flag}"))?,
                );
                match flag {
                    "--census" => census = Some(value),
                    "--replay" => replay = Some(value),
                    _ => calc = Some(value),
                }
            }
            "--inputs" => {
                index += 1;
                while index < args.len() && !args[index].starts_with("--") {
                    inputs.push(PathBuf::from(&args[index]));
                    index += 1;
                }
                index = index.wrapping_sub(1);
            }
            "--check" => check = true,
            other => return Err(format!("export: unknown argument {other:?}")),
        }
        index += 1;
    }
    Ok(ExportArgs {
        root,
        inputs,
        census,
        replay,
        calc,
        out,
        check,
    })
}

fn render_export_files(
    root: &Path,
    datasets: &[Dataset],
    census_dir: &Path,
    replay_dir: &Path,
    calc_dir: &Path,
) -> Result<BTreeMap<String, String>, String> {
    let case_metadata = load_case_metadata(root)?;
    let calc_text = fs::read_to_string(calc_dir.join("calc.tsv"))
        .map_err(|error| format!("read calc.tsv: {error}"))?;
    let calc_table = Table::parse(&calc_text)?;
    calc_table.require_headers(&CALC_COLUMNS)?;
    let mut tables: BTreeMap<String, (Vec<String>, Vec<Vec<String>>)> = BTreeMap::new();
    let mut insert = |file: &str, headers: Vec<String>, rows: Vec<Vec<String>>| {
        tables.insert(file.to_owned(), (headers, rows));
    };
    let (obs_headers, obs_rows) = build_observations(datasets, &case_metadata);
    insert(
        "observations.csv",
        obs_headers.iter().map(|s| (*s).to_owned()).collect(),
        obs_rows,
    );
    let (sample_headers, sample_rows) = build_samples(datasets);
    insert(
        "samples.csv",
        sample_headers.iter().map(|s| (*s).to_owned()).collect(),
        sample_rows,
    );
    let (cov_headers, cov_rows) = build_coverage(root, datasets)?;
    insert(
        "coverage.csv",
        cov_headers.iter().map(|s| (*s).to_owned()).collect(),
        cov_rows,
    );
    let (host_headers, host_rows) = build_hosts(datasets);
    insert("hosts.csv", host_headers, host_rows);
    let (case_headers, case_rows) = build_cases(root, datasets, &case_metadata)?;
    insert(
        "cases.csv",
        case_headers.iter().map(|s| (*s).to_owned()).collect(),
        case_rows,
    );
    let (assumption_headers, assumption_rows) = build_assumptions(&calc_table)?;
    insert(
        "assumptions.csv",
        assumption_headers.iter().map(|s| (*s).to_owned()).collect(),
        assumption_rows,
    );
    let (funnel_headers, funnel_rows) = build_funnel(census_dir)?;
    insert(
        "funnel.csv",
        funnel_headers.iter().map(|s| (*s).to_owned()).collect(),
        funnel_rows,
    );
    let (template_headers, template_rows) = build_templates(census_dir)?;
    insert(
        "templates.csv",
        template_headers.iter().map(|s| (*s).to_owned()).collect(),
        template_rows,
    );
    let (per_task_headers, per_task_rows) = build_per_task(census_dir)?;
    insert(
        "per_task.csv",
        per_task_headers.iter().map(|s| (*s).to_owned()).collect(),
        per_task_rows,
    );
    let (replay_headers, replay_rows) = build_replay_per_task(replay_dir)?;
    insert(
        "replay_per_task.csv",
        replay_headers.iter().map(|s| (*s).to_owned()).collect(),
        replay_rows,
    );
    let (scenario_headers, scenario_rows) = build_scenarios(calc_dir)?;
    insert(
        "scenarios.csv",
        scenario_headers.iter().map(|s| (*s).to_owned()).collect(),
        scenario_rows,
    );
    let (sens_headers, sens_rows) = build_sensitivity(calc_dir)?;
    insert(
        "sensitivity.csv",
        sens_headers.iter().map(|s| (*s).to_owned()).collect(),
        sens_rows,
    );
    let (dict_json, dict_md) = build_dictionary_files(&tables);
    let charts_json = build_charts_json();
    let mut files = BTreeMap::new();
    let mut outputs_for_manifest: BTreeMap<String, (String, usize, Vec<String>)> = BTreeMap::new();
    for (file, (headers, rows)) in &tables {
        let content = render_csv(
            &headers.iter().map(String::as_str).collect::<Vec<_>>(),
            rows,
        );
        let sha = sha256_text(&content);
        outputs_for_manifest.insert(file.clone(), (sha, rows.len(), headers.clone()));
        files.insert(file.clone(), content);
    }
    for (file, content) in [
        ("DATA_DICTIONARY.md", dict_md),
        ("data_dictionary.json", dict_json),
        ("charts.json", charts_json),
    ] {
        let sha = sha256_text(&content);
        outputs_for_manifest.insert(file.to_owned(), (sha, 0, Vec::new()));
        files.insert(file.to_owned(), content);
    }
    let manifest = build_manifest(
        root,
        datasets,
        census_dir,
        replay_dir,
        calc_dir,
        &outputs_for_manifest,
    )?;
    files.insert("manifest.json".to_owned(), manifest);
    Ok(files)
}

/// Entry point for `bench_suite export`.
pub(crate) fn run_export(args: &[String]) -> Result<(), String> {
    let parsed = parse_export_args(args)?;
    let census_dir = parsed
        .census
        .or_else(|| {
            latest_dir_with(
                &parsed.root,
                "census-",
                &[
                    "census_funnel.tsv",
                    "census_templates.tsv",
                    "census_per_task.tsv",
                ],
            )
        })
        .ok_or_else(|| {
            "export requires a census directory (run just bench-suite-census or pass --census)"
                .to_owned()
        })?;
    let replay_dir = parsed
        .replay
        .or_else(|| {
            latest_dir_with(
                &parsed.root,
                "replay-",
                &["replay.tsv", "replay_per_task.tsv"],
            )
        })
        .ok_or_else(|| {
            "export requires a replay directory (run just bench-suite-replay or pass --replay)"
                .to_owned()
        })?;
    let calc_dir = parsed
        .calc
        .or_else(|| latest_dir_with(&parsed.root, "calc-", &["calc.tsv", "calc_sensitivity.tsv"]))
        .ok_or_else(|| {
            "export requires a calc directory (run just bench-suite-calc or pass --calc)".to_owned()
        })?;
    let input_dirs = if parsed.inputs.is_empty() {
        default_result_dirs(&parsed.root)?
    } else {
        parsed.inputs
    };
    let datasets = load_datasets(&input_dirs)?;
    let files = render_export_files(&parsed.root, &datasets, &census_dir, &replay_dir, &calc_dir)?;
    let manifest_export_id = files
        .get("manifest.json")
        .and_then(|text| text.lines().find(|line| line.contains("\"export_id\"")))
        .and_then(|line| line.split('"').nth(3))
        .unwrap_or("export")
        .to_owned();
    let out_dir = parsed.out.unwrap_or_else(|| {
        parsed
            .root
            .join("benchmarks/exports")
            .join(&manifest_export_id)
    });
    if parsed.check {
        for (file, expected) in &files {
            let path = out_dir.join(file);
            let actual = fs::read_to_string(&path).map_err(|error| {
                format!(
                    "export drift: cannot read {} (regenerate with just bench-suite-export): {error}",
                    path.display()
                )
            })?;
            if actual != *expected {
                return Err(format!(
                    "export drift detected for {} (regenerate with just bench-suite-export)",
                    path.display()
                ));
            }
        }
        println!(
            "bench_suite export: up to date ({}, {} files, {})",
            out_dir.display(),
            files.len(),
            manifest_export_id
        );
        return Ok(());
    }
    fs::create_dir_all(&out_dir)
        .map_err(|error| format!("create {}: {error}", out_dir.display()))?;
    for (file, content) in &files {
        let path = out_dir.join(file);
        fs::write(&path, content).map_err(|error| format!("write {}: {error}", path.display()))?;
    }
    println!(
        "bench_suite export: wrote {} ({} files, {}, {} hosts, {} rows)",
        out_dir.display(),
        files.len(),
        manifest_export_id,
        datasets.len(),
        datasets
            .iter()
            .map(|dataset| dataset.results.len())
            .sum::<usize>()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_quoting_handles_rfc4180_special_fields() {
        assert_eq!(escape_csv("plain"), "plain");
        assert_eq!(escape_csv("a,b"), "\"a,b\"");
        assert_eq!(escape_csv("a\"b"), "\"a\"\"b\"");
        assert_eq!(escape_csv("a\nb"), "\"a\nb\"");
        let text = render_csv(&["a", "b"], &[vec!["x,y".to_owned(), "q\"z".to_owned()]]);
        assert_eq!(text, "a,b\n\"x,y\",\"q\"\"z\"\n");
    }

    #[test]
    fn json_strings_escape_control_characters() {
        assert_eq!(json_string("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
        assert_eq!(json_string("tab\there"), "\"tab\\there\"");
        assert_eq!(json_string("\u{1}"), "\"\\u0001\"");
    }

    #[test]
    fn chart_specs_reference_export_columns() {
        let columns = |file: &str| -> Vec<&'static str> {
            match file {
                "observations.csv" => OBSERVATIONS_COLUMNS.to_vec(),
                "samples.csv" => SAMPLES_EXPORT_COLUMNS.to_vec(),
                "coverage.csv" => COVERAGE_COLUMNS.to_vec(),
                "cases.csv" => CASES_EXPORT_COLUMNS.to_vec(),
                "assumptions.csv" => ASSUMPTIONS_COLUMNS.to_vec(),
                "funnel.csv" => FUNNEL_EXPORT_COLUMNS.to_vec(),
                "templates.csv" => TEMPLATES_EXPORT_COLUMNS.to_vec(),
                "per_task.csv" => PER_TASK_EXPORT_COLUMNS.to_vec(),
                "replay_per_task.csv" => REPLAY_PER_TASK_EXPORT_COLUMNS.to_vec(),
                "scenarios.csv" => SCENARIOS_COLUMNS.to_vec(),
                "sensitivity.csv" => SENSITIVITY_EXPORT_COLUMNS.to_vec(),
                _ => Vec::new(),
            }
        };
        let export_files: BTreeSet<&str> = [
            "observations.csv",
            "samples.csv",
            "coverage.csv",
            "cases.csv",
            "assumptions.csv",
            "funnel.csv",
            "templates.csv",
            "per_task.csv",
            "replay_per_task.csv",
            "scenarios.csv",
            "sensitivity.csv",
        ]
        .into_iter()
        .collect();
        for chart in &CHARTS {
            for file in chart.files {
                assert!(
                    export_files.contains(file),
                    "chart {} references missing file {file}",
                    chart.id
                );
            }
            for column in chart.columns {
                let found = chart
                    .files
                    .iter()
                    .any(|file| columns(file).contains(column));
                assert!(
                    found,
                    "chart {} references missing column {column}",
                    chart.id
                );
            }
        }
        assert_eq!(CHARTS.len(), 10);
        let charts = build_charts_json();
        assert!(charts.contains("\"charts_version\": \"charts_v1\""));
        assert!(charts.contains("\"chart_id\": \"speedup_by_size\""));
        assert!(charts.contains("\"chart_id\": \"where_not_helped\""));
    }

    #[test]
    fn dictionary_columns_match_headers() {
        let mut tables: BTreeMap<String, (Vec<String>, Vec<Vec<String>>)> = BTreeMap::new();
        for file in [
            "observations.csv",
            "samples.csv",
            "coverage.csv",
            "cases.csv",
            "assumptions.csv",
            "funnel.csv",
            "templates.csv",
            "per_task.csv",
            "replay_per_task.csv",
            "scenarios.csv",
            "sensitivity.csv",
        ] {
            let headers: Vec<String> = chart_header(file);
            tables.insert(file.to_owned(), (headers, Vec::new()));
        }
        let (dict_json, dict_md) = build_dictionary_files(&tables);
        for file in tables.keys() {
            assert!(
                dict_json.contains(&json_string(file)),
                "dictionary missing file {file}"
            );
            assert!(
                dict_md.contains(&format!("`{file}`")),
                "markdown dictionary missing file {file}"
            );
            for column in tables
                .get(file)
                .map(|(headers, _)| headers.clone())
                .unwrap_or_default()
            {
                assert!(
                    dict_json.contains(&json_string(&column)),
                    "dictionary missing column {file}.{column}"
                );
            }
        }
    }

    fn chart_header(file: &str) -> Vec<String> {
        let slice: &[&str] = match file {
            "observations.csv" => &OBSERVATIONS_COLUMNS,
            "samples.csv" => &SAMPLES_EXPORT_COLUMNS,
            "coverage.csv" => &COVERAGE_COLUMNS,
            "cases.csv" => &CASES_EXPORT_COLUMNS,
            "assumptions.csv" => &ASSUMPTIONS_COLUMNS,
            "funnel.csv" => &FUNNEL_EXPORT_COLUMNS,
            "templates.csv" => &TEMPLATES_EXPORT_COLUMNS,
            "per_task.csv" => &PER_TASK_EXPORT_COLUMNS,
            "replay_per_task.csv" => &REPLAY_PER_TASK_EXPORT_COLUMNS,
            "scenarios.csv" => &SCENARIOS_COLUMNS,
            "sensitivity.csv" => &SENSITIVITY_EXPORT_COLUMNS,
            other => panic!("unknown file {other}"),
        };
        slice.iter().map(|name| (*name).to_owned()).collect()
    }

    use crate::calc::{CALC_COLUMNS, SENSITIVITY_COLUMNS};
    use crate::census::{FUNNEL_COLUMNS, PER_TASK_COLUMNS, TEMPLATE_COLUMNS};
    use crate::constants::SCHEMA_VERSION;
    use crate::model::{
        CASES_COLUMNS, Meta, ResultRow, SampleRow, render_meta, render_results, render_samples,
    };
    use crate::replay::REPLAY_COLUMNS;
    use crate::tsv::render_table;

    fn export_temp(label: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "pj-export-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |duration| duration.as_nanos())
        ));
        let _ = fs::create_dir_all(&path);
        path
    }

    fn export_row(headers: &[&str], pairs: &[(&str, &str)]) -> Vec<String> {
        let mut row = vec![String::new(); headers.len()];
        for (name, value) in pairs {
            let idx = headers
                .iter()
                .position(|column| column == name)
                .unwrap_or_else(|| panic!("missing header {name}"));
            row[idx] = (*value).to_owned();
        }
        row
    }

    fn write_export_tsv(path: &Path, headers: &[&str], rows: &[Vec<String>]) {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let hs: Vec<String> = headers.iter().map(|name| (*name).to_owned()).collect();
        assert!(fs::write(path, render_table(&hs, rows)).is_ok());
    }

    fn export_meta(host_id: &str, run_id: &str, primary: bool, docker: bool) -> Meta {
        let mut meta = Meta::new();
        for key in META_KEYS.iter().filter(|key| **key != "schema_version") {
            meta.set(key, "0");
        }
        let fields = [
            ("run_id", run_id),
            ("host_id", host_id),
            ("host_label", host_id),
            ("is_primary_host", if primary { "1" } else { "0" }),
            ("run_kind", if docker { "docker" } else { "local" }),
            ("host_headline_eligible", "1"),
            ("os", "Linux"),
            ("kernel", "6.1.0"),
            ("arch", "arm64"),
            ("platform", "linux/arm64"),
            ("emulated", "0"),
            ("cpu_model", "Test CPU"),
            ("logical_cpus", "4"),
            ("git_commit", "abc123"),
            ("git_dirty", "0"),
            ("runs", "1"),
            ("warmups", "0"),
            ("min_claim_runs", "5"),
            ("bootstrap_seed", "0x504a5355495445"),
            ("slice_targets", "xs=16384;s=1048576;m=16777216;l=67108864"),
            ("max_load", "8.0"),
            ("tool_paths", "sh=/bin/sh"),
            ("tool_versions", "sh=dash"),
            ("path_env", "/usr/bin:/bin"),
            ("shell_path", "/bin/sh"),
            ("shell_version", "dash"),
            ("pj_version", "pj 0.1.0"),
            ("pj_sha256", "pjhash"),
            ("bench_suite_sha256", "genhash"),
            ("manifest_sha256", "manhash"),
            ("started_utc", "2026-12-27T00:00:00Z"),
            ("finished_utc", "2026-12-27T00:00:01Z"),
        ];
        for (key, value) in fields {
            meta.set(key, value);
        }
        meta
    }

    fn export_headline_row(run_id: &str, host_id: &str) -> ResultRow {
        ResultRow {
            schema_version: SCHEMA_VERSION,
            run_id: run_id.to_owned(),
            host_id: host_id.to_owned(),
            case_id: "case-zero".to_owned(),
            case_label: "case-zero".to_owned(),
            segment: "search_extraction".to_owned(),
            corpus_id: "corpus-x".to_owned(),
            slice_id: "xs".to_owned(),
            slice_bytes: 16,
            slice_sha256: "abc".to_owned(),
            jit_cache_mode: "none".to_owned(),
            arm: "pj_serial".to_owned(),
            jobs: 1,
            case_class: "headline".to_owned(),
            status: "ok".to_owned(),
            skip_reason: String::new(),
            n_runs: 1,
            shell_wall_ms_median: Some(0.0),
            wall_ms_median: Some(1.0),
            wall_ms_mad: Some(0.0),
            wall_ratio_median: None,
            wall_ratio_ci_low: None,
            wall_ratio_ci_high: None,
            shell_cpu_ms_median: Some(8.0),
            cpu_ms_median: Some(4.0),
            cpu_ms_mad: Some(0.1),
            cpu_ratio_median: Some(2.0),
            cpu_ratio_ci_low: Some(1.5),
            cpu_ratio_ci_high: Some(2.5),
            cpu_delta_ms_median: Some(4.0),
            cpu_delta_ci_low: Some(3.0),
            cpu_delta_ci_high: Some(5.0),
            output_bytes: Some(1),
            exit_code: Some(0),
            parity_ok: 1,
            evidence_class: "measured".to_owned(),
            outcome: "not_applicable".to_owned(),
            headline_eligible: 0,
            exclusion_reason: "zero_baseline".to_owned(),
            flags: "zero_denominator".to_owned(),
            load_before: Some(0.1),
            load_after: Some(0.1),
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

    fn export_skipped_row(run_id: &str, host_id: &str) -> ResultRow {
        let mut row = export_headline_row(run_id, host_id);
        row.case_id = "case-skip".to_owned();
        row.case_label = "case-skip".to_owned();
        row.case_class = "fallback".to_owned();
        row.segment = "fallback".to_owned();
        row.status = "skipped".to_owned();
        row.skip_reason = "locale absent".to_owned();
        row.n_runs = 0;
        row.shell_wall_ms_median = None;
        row.wall_ms_median = None;
        row.wall_ms_mad = None;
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
        row.flags = String::new();
        row.plan_tier = "n/a".to_owned();
        row.plan_parallel = "n/a".to_owned();
        row.plan_serial_reason = String::new();
        row.plan_opaque = None;
        row.plan_boundaries = None;
        row
    }

    fn export_sample(run_id: &str, host_id: &str) -> SampleRow {
        SampleRow {
            schema_version: SCHEMA_VERSION,
            run_id: run_id.to_owned(),
            host_id: host_id.to_owned(),
            case_id: "case-zero".to_owned(),
            segment: "search_extraction".to_owned(),
            slice_id: "xs".to_owned(),
            slice_bytes: 16,
            jit_cache_mode: "none".to_owned(),
            arm: "pj_serial".to_owned(),
            round: 0,
            round_order: 1,
            shell_wall_ms: 0.0,
            arm_wall_ms: 1.0,
            wall_ratio: None,
            shell_cpu_ms: 8.0,
            arm_cpu_ms: 4.0,
            cpu_ratio: Some(2.0),
            parity_ok: 1,
            output_bytes: 1,
            exit_code: 0,
            case_class: "headline".to_owned(),
        }
    }

    fn write_export_dataset(dir: &Path, meta: &Meta, results: &[ResultRow], samples: &[SampleRow]) {
        let _ = fs::create_dir_all(dir);
        assert!(fs::write(dir.join("meta.tsv"), render_meta(meta)).is_ok());
        assert!(fs::write(dir.join("results.tsv"), render_results(results)).is_ok());
        assert!(fs::write(dir.join("samples.tsv"), render_samples(samples)).is_ok());
    }

    struct ExportFixture {
        root: PathBuf,
        primary: PathBuf,
        secondary: PathBuf,
        census: PathBuf,
        replay: PathBuf,
        calc: PathBuf,
    }

    fn build_export_fixture(label: &str) -> ExportFixture {
        let root = export_temp(label);
        let _ = fs::create_dir_all(root.join("benchmarks"));
        let cases_rows = vec![
            export_row(
                &CASES_COLUMNS,
                &[
                    ("id", "case-zero"),
                    ("segment", "search_extraction"),
                    ("corpus", "corpus-x"),
                    ("provenance", "fixture provenance"),
                    ("pipeline", "cat {file} | wc -l"),
                    ("case_class", "headline"),
                    ("sizes", "xs"),
                    ("jit_cache_modes", "none"),
                    ("env", ""),
                    ("notes", "fixture note"),
                ],
            ),
            export_row(
                &CASES_COLUMNS,
                &[
                    ("id", "case-skip"),
                    ("segment", "fallback"),
                    ("corpus", "corpus-x"),
                    ("provenance", "fixture skip provenance"),
                    ("pipeline", "cat {file} && echo skipped"),
                    ("case_class", "fallback"),
                    ("sizes", "xs"),
                    ("jit_cache_modes", "none"),
                    ("env", ""),
                    ("notes", ""),
                ],
            ),
        ];
        write_export_tsv(
            &root.join("benchmarks/cases.tsv"),
            &CASES_COLUMNS,
            &cases_rows,
        );
        let corpora_headers = [
            "id",
            "url",
            "revision_or_etag",
            "archive_sha256",
            "archive_bytes",
            "payload",
            "member",
            "extract_rule",
            "sample_bytes",
            "sample_sha256",
            "license",
            "attribution",
            "notes",
        ];
        let corpora_rows = vec![export_row(
            &corpora_headers,
            &[
                ("id", "corpus-x"),
                ("url", "file:///fixture"),
                ("revision_or_etag", "rev"),
                ("archive_sha256", "-"),
                ("archive_bytes", "-"),
                ("payload", "Fixture payload"),
                ("member", "-"),
                ("extract_rule", "raw:full"),
                ("sample_bytes", "1"),
                ("sample_sha256", "00"),
                ("license", "MIT"),
                ("attribution", "Fixture Author"),
                ("notes", "fixture"),
            ],
        )];
        write_export_tsv(
            &root.join("benchmarks/corpora.tsv"),
            &corpora_headers,
            &corpora_rows,
        );

        let primary = root.join("inputs/primary");
        let secondary = root.join("inputs/secondary");
        let primary_meta = export_meta("docker-host", "run-primary", true, true);
        let secondary_meta = export_meta("local-host", "run-secondary", false, false);
        write_export_dataset(
            &primary,
            &primary_meta,
            &[
                export_headline_row("run-primary", "docker-host"),
                export_skipped_row("run-primary", "docker-host"),
            ],
            &[export_sample("run-primary", "docker-host")],
        );
        write_export_dataset(
            &secondary,
            &secondary_meta,
            &[export_skipped_row("run-secondary", "local-host")],
            &[],
        );

        let census = root.join("census");
        let funnel_rows = vec![export_row(
            &FUNNEL_COLUMNS,
            &[
                ("source_id", SNAPSHOT_SOURCE),
                ("lane", "census"),
                ("stage_order", "3"),
                ("stage_id", "pipeline_static_eligible"),
                ("stage_label", "Statically eligible"),
                ("numerator", "0"),
                ("denominator", "2"),
                ("proportion", "0.000000"),
                ("ci_low", "0.000000"),
                ("ci_high", "0.500000"),
                ("ci_method", "wilson_binomial"),
                ("n_tasks", "1"),
                ("evidence_class", "measured"),
                ("notes", "LC_ALL=C required; snapshot n=1 fixture"),
            ],
        )];
        write_export_tsv(
            &census.join("census_funnel.tsv"),
            &FUNNEL_COLUMNS,
            &funnel_rows,
        );
        let template_rows = vec![export_row(
            &TEMPLATE_COLUMNS,
            &[
                ("source_id", SNAPSHOT_SOURCE),
                ("category", "ineligible"),
                ("rank", "1"),
                ("template_id", "tpl_000000000000"),
                ("template_label", "unparsed: cd <arg>"),
                ("count", "1"),
                ("share_of_commands", "0.500000"),
                ("share_of_pipelines", ""),
            ],
        )];
        write_export_tsv(
            &census.join("census_templates.tsv"),
            &TEMPLATE_COLUMNS,
            &template_rows,
        );
        let per_task_rows = vec![export_row(
            &PER_TASK_COLUMNS,
            &[
                ("source_id", SNAPSHOT_SOURCE),
                ("task_id", "no_think/inst-1"),
                ("instance_id", "inst-1"),
                ("mode", "no_think"),
                ("command_count", "2"),
                ("single_pipeline_count", "1"),
                ("static_eligible_count", "0"),
                ("compound_or_unparsed_count", "1"),
                ("single_stage_count", "0"),
                ("pipeline_ineligible_count", "1"),
            ],
        )];
        write_export_tsv(
            &census.join("census_per_task.tsv"),
            &PER_TASK_COLUMNS,
            &per_task_rows,
        );

        let replay = root.join("replay");
        let replay_rows = vec![export_row(
            &REPLAY_COLUMNS,
            &[
                ("schema_version", "1"),
                ("run_id", "run-primary"),
                ("host_id", "docker-host"),
                ("source_id", SNAPSHOT_SOURCE),
                ("arm", "pj_serial"),
                ("size_class", "base"),
                ("mean_net_wall_saved_s_per_task", "0.008000"),
                ("mean_net_cpu_saved_s_per_task", "0.004000"),
                ("mapped_coverage", "1.000000"),
                ("evidence_class", "modeled"),
                ("outcome", "not_applicable"),
            ],
        )];
        write_export_tsv(&replay.join("replay.tsv"), &REPLAY_COLUMNS, &replay_rows);
        let raw_replay_headers: Vec<&str> = RAW_REPLAY_PER_TASK_COLUMNS.to_vec();
        let replay_per_task_rows = vec![export_row(
            &raw_replay_headers,
            &[
                ("schema_version", "1"),
                ("run_id", "run-primary"),
                ("host_id", "docker-host"),
                ("source_id", SNAPSHOT_SOURCE),
                ("task_id", "no_think/inst-1"),
                ("instance_id", "inst-1"),
                ("mode", "no_think"),
                ("arm", "pj_serial"),
                ("size_class", "base"),
                ("eligible_commands", "1"),
                ("mapped_commands", "1"),
                ("mapped_coverage", "1.000000"),
                ("eligible_wall_saved_ms", "10.000000"),
                ("fallback_wall_overhead_ms", "2.000000"),
                ("modeled_net_wall_saved_ms", "8.000000"),
                ("modeled_net_wall_saved_s", "0.008000"),
                ("eligible_cpu_saved_ms", "5.000000"),
                ("fallback_cpu_overhead_ms", "1.000000"),
                ("modeled_net_cpu_saved_ms", "4.000000"),
                ("modeled_net_cpu_saved_s", "0.004000"),
                ("evidence_class", "modeled"),
                ("outcome", "not_applicable"),
                ("formula_version", "replay_v1"),
            ],
        )];
        write_export_tsv(
            &replay.join("replay_per_task.tsv"),
            &raw_replay_headers,
            &replay_per_task_rows,
        );

        let calc = root.join("calc");
        let calc_rows = vec![
            export_row(
                &CALC_COLUMNS,
                &[
                    ("schema_version", "1"),
                    ("run_id", "run-primary"),
                    ("host_id", "docker-host"),
                    ("source_id", ""),
                    ("per_basis", "per_1000_eligible_calls"),
                    ("scope", "search_extraction"),
                    ("arm", "pj_serial"),
                    ("size_class", "xs"),
                    ("scenario_id", "base"),
                    ("metric", "wall_saved_s"),
                    ("value", "1.000000"),
                    ("unit", "s"),
                    ("evidence_class", "measured"),
                    ("formula_version", "calc_v1"),
                ],
            ),
            export_row(
                &CALC_COLUMNS,
                &[
                    ("schema_version", "1"),
                    ("run_id", "run-primary"),
                    ("host_id", "docker-host"),
                    ("source_id", SNAPSHOT_SOURCE),
                    ("per_basis", "per_1000_coding_tasks"),
                    ("scope", "coding_tasks"),
                    ("arm", "pj_serial"),
                    ("size_class", "s"),
                    ("scenario_id", "base"),
                    ("vcpu_hour_usd", "0.050000"),
                    ("vcpus", "4"),
                    ("critical_path", "0.500000"),
                    ("metric", "container_usd"),
                    ("value", "0.001000"),
                    ("unit", "USD"),
                    ("evidence_class", "modeled"),
                    ("coverage", "1.000000"),
                    ("formula_version", "calc_v1"),
                ],
            ),
        ];
        write_export_tsv(&calc.join("calc.tsv"), &CALC_COLUMNS, &calc_rows);
        let sens_rows = vec![export_row(
            &SENSITIVITY_COLUMNS,
            &[
                ("schema_version", "1"),
                ("run_id", "run-primary"),
                ("host_id", "docker-host"),
                ("source_id", SNAPSHOT_SOURCE),
                ("arm", "pj_serial"),
                ("lever", "vcpu_hour_usd"),
                ("low_input", "0.020000"),
                ("base_input", "0.050000"),
                ("high_input", "0.100000"),
                ("metric", "container_usd"),
                ("low_value", "0.000400"),
                ("base_value", "0.001000"),
                ("high_value", "0.002000"),
                ("unit", "USD"),
                ("per_basis", "per_1000_coding_tasks"),
                ("evidence_class", "modeled"),
                ("formula_version", "calc_v1"),
            ],
        )];
        write_export_tsv(
            &calc.join("calc_sensitivity.tsv"),
            &SENSITIVITY_COLUMNS,
            &sens_rows,
        );

        ExportFixture {
            root,
            primary,
            secondary,
            census,
            replay,
            calc,
        }
    }

    fn export_args(fixture: &ExportFixture, inputs: &[&Path], out: &Path) -> Vec<String> {
        let mut args = vec![
            "--root".to_owned(),
            fixture.root.display().to_string(),
            "--out".to_owned(),
            out.display().to_string(),
            "--census".to_owned(),
            fixture.census.display().to_string(),
            "--replay".to_owned(),
            fixture.replay.display().to_string(),
            "--calc".to_owned(),
            fixture.calc.display().to_string(),
            "--inputs".to_owned(),
        ];
        args.extend(inputs.iter().map(|path| path.display().to_string()));
        args
    }

    #[test]
    fn export_is_deterministic_valid_and_reconciles() {
        let fixture = build_export_fixture("full");
        let out_a = fixture.root.join("out-a");
        let out_b = fixture.root.join("out-b");
        let args_a = export_args(&fixture, &[&fixture.primary, &fixture.secondary], &out_a);
        if let Err(error) = run_export(&args_a) {
            panic!("export failed: {error}");
        }
        let args_b = export_args(&fixture, &[&fixture.secondary, &fixture.primary], &out_b);
        if let Err(error) = run_export(&args_b) {
            panic!("shuffled export failed: {error}");
        }
        let expected_files = [
            "observations.csv",
            "samples.csv",
            "coverage.csv",
            "hosts.csv",
            "cases.csv",
            "assumptions.csv",
            "funnel.csv",
            "templates.csv",
            "per_task.csv",
            "replay_per_task.csv",
            "scenarios.csv",
            "sensitivity.csv",
            "manifest.json",
            "data_dictionary.json",
            "DATA_DICTIONARY.md",
            "charts.json",
        ];
        for file in expected_files {
            let a = match fs::read(out_a.join(file)) {
                Ok(bytes) => bytes,
                Err(error) => panic!("missing {file} in out-a: {error}"),
            };
            let b = match fs::read(out_b.join(file)) {
                Ok(bytes) => bytes,
                Err(error) => panic!("missing {file} in out-b: {error}"),
            };
            assert_eq!(a, b, "shuffled inputs changed {file}");
        }
        // Manifest output hashes and rows match actual files.
        let manifest = match fs::read_to_string(out_a.join("manifest.json")) {
            Ok(text) => text,
            Err(error) => panic!("read manifest: {error}"),
        };
        assert!(manifest.contains("\"export_schema_version\": 1"));
        assert!(manifest.contains("\"data_dictionary_version\": \"dictionary_v1\""));
        assert!(manifest.contains("\"charts_version\": \"charts_v1\""));
        let mut output_count = 0;
        for line in manifest.lines().filter(|line| {
            line.trim_start().starts_with("{\"file\":")
                || line.trim_start().starts_with("{\"path\":")
        }) {
            let parts: Vec<&str> = line.split('"').collect();
            // Extract "file"/"path" and "sha256" values from the JSON object line.
            let mut file_value = None;
            let mut sha_value = None;
            for window in parts.windows(4) {
                if window[1] == "sha256" {
                    sha_value = Some(window[3].to_owned());
                }
                if window[1] == "file" || window[1] == "path" {
                    file_value = Some(window[3].to_owned());
                }
            }
            if let (Some(path), Some(sha)) = (file_value, sha_value) {
                let actual_path = if line.contains("\"file\"") {
                    out_a.join(&path)
                } else {
                    fixture.root.join(&path)
                };
                let bytes = match fs::read(&actual_path) {
                    Ok(bytes) => bytes,
                    Err(error) => {
                        panic!("manifest path {} missing: {error}", actual_path.display())
                    }
                };
                assert_eq!(common::sha256_hex(&bytes), sha, "sha mismatch for {path}");
                if line.contains("\"file\"") {
                    output_count += 1;
                }
            }
        }
        assert_eq!(
            output_count, 15,
            "expected 15 outputs excluding manifest.json"
        );
        // Observations: zero-denominator blank + flag, skipped row explicit.
        let observations = match fs::read_to_string(out_a.join("observations.csv")) {
            Ok(text) => text,
            Err(error) => panic!("read observations: {error}"),
        };
        assert!(observations.contains("zero_denominator"));
        assert!(observations.contains("case-skip"));
        assert!(observations.contains("locale absent"));
        assert!(observations.contains("status,skip_reason"));
        // Coverage includes expected combos, skipped row, and missing rows.
        let coverage = match fs::read_to_string(out_a.join("coverage.csv")) {
            Ok(text) => text,
            Err(error) => panic!("read coverage: {error}"),
        };
        assert!(coverage.contains(",skipped,locale absent,results.tsv"));
        assert!(coverage.contains(",missing,,manifest"));
        // Hosts ordered primary first and never pooled.
        let hosts = match fs::read_to_string(out_a.join("hosts.csv")) {
            Ok(text) => text,
            Err(error) => panic!("read hosts: {error}"),
        };
        let host_lines: Vec<&str> = hosts.lines().skip(1).collect();
        assert_eq!(host_lines.len(), 2);
        assert!(host_lines[0].contains("docker-host"));
        assert!(host_lines[1].contains("local-host"));
        // Every CSV table header matches the dictionary metadata.
        let dictionary = match fs::read_to_string(out_a.join("data_dictionary.json")) {
            Ok(text) => text,
            Err(error) => panic!("read dictionary: {error}"),
        };
        for file in [
            "observations.csv",
            "samples.csv",
            "coverage.csv",
            "hosts.csv",
            "cases.csv",
            "assumptions.csv",
            "funnel.csv",
            "templates.csv",
            "per_task.csv",
            "replay_per_task.csv",
            "scenarios.csv",
            "sensitivity.csv",
        ] {
            let text = match fs::read_to_string(out_a.join(file)) {
                Ok(text) => text,
                Err(error) => panic!("read {file}: {error}"),
            };
            let header = text.lines().next().unwrap_or("");
            for column in header.split(',') {
                let column = column.trim_matches('"');
                assert!(
                    dictionary.contains(&json_string(column)),
                    "dictionary missing {file} column {column}"
                );
            }
        }
        // --check passes, then fails after drift.
        let check_args = {
            let mut args = args_a.clone();
            args.push("--check".to_owned());
            args
        };
        if let Err(error) = run_export(&check_args) {
            panic!("export check failed: {error}");
        }
        let _ = fs::OpenOptions::new()
            .append(true)
            .open(out_a.join("charts.json"))
            .and_then(|mut file| std::io::Write::write_all(&mut file, b" "));
        let error = run_export(&check_args).err();
        assert!(matches!(error, Some(message) if message.contains("export drift")));
        let _ = fs::remove_dir_all(&fixture.root);
    }

    #[test]
    fn export_rejects_missing_primary_and_duplicate_host() {
        let fixture = build_export_fixture("neg");
        let out = fixture.root.join("out-neg");
        let missing_primary = export_args(&fixture, &[&fixture.secondary], &out);
        let error = run_export(&missing_primary).err();
        assert!(matches!(error, Some(message) if message.contains("missing primary host")));
        let duplicate = export_args(&fixture, &[&fixture.primary, &fixture.primary], &out);
        let error = run_export(&duplicate).err();
        assert!(matches!(error, Some(message) if message.contains("duplicate host_id")));
        let _ = fs::remove_dir_all(&fixture.root);
    }
}
