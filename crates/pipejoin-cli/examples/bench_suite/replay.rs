//! Coding command-mix replay: maps eligible census templates to measured
//! cases and models per-task and per-1,000-task savings from measured deltas.
//!
//! Every output row is `evidence_class=modeled` and `outcome=not_applicable`;
//! no `observed` rows are produced. Raw commands and trajectories stay under
//! `target/`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use pipejoin_ops::CommandRegistry;

use crate::census::{
    self, CommandClass, SNAPSHOT_SOURCE, classify_command, extract_trajectory_commands,
    load_trajectory_files, normalize_template, resolve_jq, template_id, verify_sample_file,
};
use crate::common;
use crate::constants::{DEFAULT_PATH, PRICING_ARMS, SCHEMA_VERSION};
use crate::model::{ResultRow, SampleRow, col};
use crate::report::default_result_dirs;
use crate::slices;
use crate::timing::bootstrap_median_ci;
use crate::tsv::{Table, render_table};
use crate::validate::{Dataset, load_datasets};

/// Formula version recorded on every replay row.
pub(crate) const REPLAY_FORMULA_VERSION: &str = "replay_v1";

const LIVE_AB_STOP_THRESHOLD: f64 = 0.02;
const REQUIRED_MAP_COVERAGE: f64 = 0.95;
const SCENARIOS: [(&str, &str); 3] = [
    ("low", "low_slice"),
    ("base", "base_slice"),
    ("high", "high_slice"),
];

/// Columns of `benchmarks/replay_map.tsv`.
pub(crate) const REPLAY_MAP_COLUMNS: [&str; 9] = [
    "source_id",
    "template_id",
    "template_label",
    "case_id",
    "low_slice",
    "base_slice",
    "high_slice",
    "notes",
    "census_eligible_count",
];

/// Columns of `replay_per_task.tsv`.
pub(crate) const REPLAY_PER_TASK_COLUMNS: [&str; 26] = [
    "schema_version",
    "run_id",
    "host_id",
    "source_id",
    "task_id",
    "instance_id",
    "mode",
    "arm",
    "size_class",
    "eligible_commands",
    "mapped_commands",
    "mapped_coverage",
    "ineligible_commands",
    "eligible_wall_saved_ms",
    "fallback_wall_overhead_ms",
    "modeled_net_wall_saved_ms",
    "modeled_net_wall_saved_s",
    "eligible_cpu_saved_ms",
    "fallback_cpu_overhead_ms",
    "modeled_net_cpu_saved_ms",
    "modeled_net_cpu_saved_s",
    "fallback_overhead_ci_includes_zero",
    "formula_version",
    "evidence_class",
    "outcome",
    "notes",
];

/// Columns of `replay.tsv`.
pub(crate) const REPLAY_COLUMNS: [&str; 25] = [
    "schema_version",
    "run_id",
    "host_id",
    "source_id",
    "arm",
    "size_class",
    "tasks",
    "eligible_commands",
    "mapped_commands",
    "mapped_coverage",
    "ineligible_commands",
    "mean_net_wall_saved_s_per_task",
    "median_net_wall_saved_s_per_task",
    "mean_net_cpu_saved_s_per_task",
    "median_net_cpu_saved_s_per_task",
    "net_wall_saved_s_per_1000_tasks",
    "net_cpu_saved_s_per_1000_tasks",
    "fallback_overhead_wall_ms",
    "fallback_overhead_cpu_ms",
    "fallback_overhead_ci_includes_zero",
    "formula_version",
    "evidence_class",
    "outcome",
    "live_ab_stop_rule",
    "notes",
];

/// One row of the pre-registered replay map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MapRow {
    pub source_id: String,
    pub template_id: String,
    pub template_label: String,
    pub case_id: String,
    pub low_slice: String,
    pub base_slice: String,
    pub high_slice: String,
    pub notes: String,
    pub census_eligible_count: String,
}

impl MapRow {
    fn slice_for(&self, scenario: &str) -> Result<&str, String> {
        match scenario {
            "low" => Ok(&self.low_slice),
            "base" => Ok(&self.base_slice),
            "high" => Ok(&self.high_slice),
            other => Err(format!("unknown replay size scenario: {other}")),
        }
    }
}

/// Commands extracted for one trajectory task.
#[derive(Debug, Clone)]
pub(crate) struct TaskCommands {
    pub task_id: String,
    pub instance_id: String,
    pub mode: String,
    pub commands: Vec<String>,
}

/// Measured paired savings for one `(case_id, slice_id, arm)` row.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CaseDelta {
    pub wall_saved_ms: f64,
    pub cpu_saved_ms: f64,
}

/// Measured fallback overhead per ineligible command for one arm.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FallbackOverhead {
    pub wall_ms: f64,
    pub cpu_ms: f64,
    pub wall_ci_includes_zero: bool,
    pub cpu_ci_includes_zero: bool,
}

impl FallbackOverhead {
    /// True when either wall or CPU overhead CI includes zero.
    pub(crate) fn ci_includes_zero(self) -> bool {
        self.wall_ci_includes_zero || self.cpu_ci_includes_zero
    }
}

/// Traceability columns shared by all replay rows.
#[derive(Debug, Clone)]
#[allow(clippy::struct_field_names)]
pub(crate) struct Traceability {
    pub run_id: String,
    pub host_id: String,
    pub source_id: String,
}

/// Output rows from the pure replay computation.
#[derive(Debug, Clone)]
pub(crate) struct ReplayComputation {
    pub per_task_rows: Vec<Vec<String>>,
    pub aggregate_rows: Vec<Vec<String>>,
    pub stop_rule: String,
    pub eligible_share: f64,
    pub median_eligible_per_task: f64,
}

/// Live A/B stop rule: stop when static-eligible share < 2.0% or median
/// eligible commands per task is 0. Exactly 2.0% clears when median > 0.
pub(crate) fn live_ab_stop_rule(
    eligible_share: f64,
    median_eligible_per_task: f64,
) -> &'static str {
    if !eligible_share.is_finite() || !median_eligible_per_task.is_finite() {
        return "stop";
    }
    if median_eligible_per_task == 0.0 || eligible_share < LIVE_AB_STOP_THRESHOLD {
        "stop"
    } else {
        "clear"
    }
}

fn fmt(value: f64) -> String {
    if value == 0.0 {
        "0.000000".to_owned()
    } else {
        format!("{value:.6}")
    }
}

fn units_to_f64(value: u64) -> f64 {
    f64::from(u32::try_from(value).unwrap_or(u32::MAX))
}

fn build_map_index(map: &[MapRow]) -> Result<BTreeMap<String, &MapRow>, String> {
    let mut index = BTreeMap::new();
    for row in map {
        let expected_id = template_id(&row.template_label);
        if row.template_id != expected_id {
            return Err(format!(
                "replay map template_id {} does not match label {:?} (expected {expected_id})",
                row.template_id, row.template_label
            ));
        }
        if index.insert(row.template_id.clone(), row).is_some() {
            return Err(format!(
                "duplicate replay map template_id: {}",
                row.template_id
            ));
        }
    }
    Ok(index)
}

fn validate_measurements(
    map: &[MapRow],
    measurements: &BTreeMap<(String, String, String), CaseDelta>,
) -> Result<(), String> {
    for row in map {
        for (_, _) in SCENARIOS {
            for scenario in ["low", "base", "high"] {
                let slice = row.slice_for(scenario)?;
                for arm in PRICING_ARMS {
                    let key = (row.case_id.clone(), slice.to_owned(), arm.to_owned());
                    let Some(delta) = measurements.get(&key) else {
                        return Err(format!(
                            "replay map references missing measured case/slice/arm: case={} slice={slice} arm={arm}",
                            row.case_id
                        ));
                    };
                    if !delta.wall_saved_ms.is_finite() || !delta.cpu_saved_ms.is_finite() {
                        return Err(format!(
                            "non-finite measured delta for case={} slice={slice} arm={arm}",
                            row.case_id
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

fn classify_task(
    task: &TaskCommands,
    map_index: &BTreeMap<String, &MapRow>,
    registry: &CommandRegistry,
) -> (u64, u64, u64, Vec<String>) {
    let total = u64::try_from(task.commands.len()).unwrap_or(0);
    let mut eligible = 0_u64;
    let mut mapped = 0_u64;
    let mut mapped_case_ids: Vec<String> = Vec::new();
    for command in &task.commands {
        if classify_command(command, registry) != CommandClass::PipelineStaticEligible {
            continue;
        }
        eligible += 1;
        let label = normalize_template(command);
        let id = template_id(&label);
        if let Some(row) = map_index.get(&id) {
            mapped += 1;
            mapped_case_ids.push(row.case_id.clone());
        }
    }
    (total, eligible, mapped, mapped_case_ids)
}

fn notes_for_task(
    eligible: u64,
    mapped: u64,
    overhead: FallbackOverhead,
    stop_rule: &str,
) -> String {
    let mut parts = Vec::new();
    if eligible == 0 {
        parts.push(
            "no statically eligible commands; fallback overhead applied to ineligible commands"
                .to_owned(),
        );
    }
    if mapped < eligible {
        parts.push(format!(
            "partial mapping: {mapped} of {eligible} eligible commands mapped"
        ));
    }
    if overhead.ci_includes_zero() {
        parts.push("fallback overhead CI includes 0".to_owned());
    }
    parts.push(format!("live_ab_stop_rule={stop_rule}"));
    parts.join("; ")
}

fn normalize_negative_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

type MeasurementMap = BTreeMap<(String, String, String), CaseDelta>;
type OverheadMap = BTreeMap<String, FallbackOverhead>;

struct TaskSummary {
    total: u64,
    eligible: u64,
    mapped: u64,
    mapped_case_ids: Vec<String>,
}

#[allow(clippy::too_many_arguments)]
fn compute_task_arm_rows(
    task: &TaskCommands,
    trace: &Traceability,
    arm: &str,
    overhead: FallbackOverhead,
    map_index: &BTreeMap<String, &MapRow>,
    measurements: &MeasurementMap,
    summary: &TaskSummary,
    stop_rule: &str,
    per_task_rows: &mut Vec<Vec<String>>,
    aggregates: &mut BTreeMap<(String, String), Vec<(f64, f64)>>,
) -> Result<(), String> {
    let (total, eligible, mapped) = (summary.total, summary.eligible, summary.mapped);
    let coverage = if eligible == 0 {
        1.0
    } else {
        units_to_f64(mapped) / units_to_f64(eligible)
    };
    let ineligible = total.saturating_sub(eligible);
    for (scenario, _) in SCENARIOS {
        let mut eligible_wall_saved_ms = 0.0;
        let mut eligible_cpu_saved_ms = 0.0;
        for case_id in &summary.mapped_case_ids {
            let row = map_index
                .values()
                .find(|row| row.case_id == *case_id)
                .ok_or_else(|| format!("missing replay map row for case {case_id}"))?;
            let slice = row.slice_for(scenario)?;
            let key = (case_id.clone(), slice.to_owned(), arm.to_owned());
            let delta = measurements.get(&key).ok_or_else(|| {
                format!("missing measured delta for case={case_id} slice={slice} arm={arm}")
            })?;
            eligible_wall_saved_ms += delta.wall_saved_ms;
            eligible_cpu_saved_ms += delta.cpu_saved_ms;
        }
        let fallback_wall_overhead_ms = overhead.wall_ms * units_to_f64(ineligible);
        let fallback_cpu_overhead_ms = overhead.cpu_ms * units_to_f64(ineligible);
        let net_wall_ms = eligible_wall_saved_ms - fallback_wall_overhead_ms;
        let net_cpu_ms = eligible_cpu_saved_ms - fallback_cpu_overhead_ms;
        let net_wall_seconds = normalize_negative_zero(net_wall_ms / 1000.0);
        let net_cpu_seconds = normalize_negative_zero(net_cpu_ms / 1000.0);
        per_task_rows.push(vec![
            SCHEMA_VERSION.to_string(),
            trace.run_id.clone(),
            trace.host_id.clone(),
            trace.source_id.clone(),
            task.task_id.clone(),
            task.instance_id.clone(),
            task.mode.clone(),
            arm.to_owned(),
            scenario.to_owned(),
            eligible.to_string(),
            mapped.to_string(),
            fmt(coverage),
            ineligible.to_string(),
            fmt(eligible_wall_saved_ms),
            fmt(fallback_wall_overhead_ms),
            fmt(net_wall_ms),
            fmt(net_wall_seconds),
            fmt(eligible_cpu_saved_ms),
            fmt(fallback_cpu_overhead_ms),
            fmt(net_cpu_ms),
            fmt(net_cpu_seconds),
            u8::from(overhead.ci_includes_zero()).to_string(),
            REPLAY_FORMULA_VERSION.to_owned(),
            "modeled".to_owned(),
            "not_applicable".to_owned(),
            notes_for_task(eligible, mapped, overhead, stop_rule),
        ]);
        aggregates
            .entry((arm.to_owned(), scenario.to_owned()))
            .or_default()
            .push((net_wall_seconds, net_cpu_seconds));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn compute_aggregate_row(
    trace: &Traceability,
    arm: &str,
    scenario: &str,
    samples: &[(f64, f64)],
    totals: (u64, u64, u64, u64),
    tasks: u64,
    overhead: FallbackOverhead,
    stop_rule: &str,
) -> Vec<String> {
    let (eligible_total, mapped_total, ineligible_total, command_total) = totals;
    if samples.is_empty() {
        return Vec::new();
    }
    let walls: Vec<f64> = samples.iter().map(|(wall, _)| *wall).collect();
    let cpus: Vec<f64> = samples.iter().map(|(_, cpu)| *cpu).collect();
    let mean_wall = common::mean(&walls);
    let mean_cpu = common::mean(&cpus);
    let median_wall = common::median(&walls);
    let median_cpu = common::median(&cpus);
    let coverage = if eligible_total == 0 {
        1.0
    } else {
        units_to_f64(mapped_total) / units_to_f64(eligible_total)
    };
    let share = if command_total == 0 {
        0.0
    } else {
        units_to_f64(eligible_total) / units_to_f64(command_total)
    };
    let notes = format!(
        "eligible_share={}; mapped_coverage={coverage:.6}; evidence_class=modeled; outcome=not_applicable; no observed rows; live_ab_stop_rule={stop_rule}",
        fmt(share)
    );
    vec![
        SCHEMA_VERSION.to_string(),
        trace.run_id.clone(),
        trace.host_id.clone(),
        trace.source_id.clone(),
        arm.to_owned(),
        scenario.to_owned(),
        tasks.to_string(),
        eligible_total.to_string(),
        mapped_total.to_string(),
        fmt(coverage),
        ineligible_total.to_string(),
        fmt(mean_wall),
        fmt(median_wall),
        fmt(mean_cpu),
        fmt(median_cpu),
        fmt(mean_wall * 1000.0),
        fmt(mean_cpu * 1000.0),
        fmt(overhead.wall_ms),
        fmt(overhead.cpu_ms),
        u8::from(overhead.ci_includes_zero()).to_string(),
        REPLAY_FORMULA_VERSION.to_owned(),
        "modeled".to_owned(),
        "not_applicable".to_owned(),
        stop_rule.to_owned(),
        notes,
    ]
}

struct ClassifiedTasks {
    summaries: Vec<TaskSummary>,
    eligible_total: u64,
    command_total: u64,
}

fn classify_tasks(
    tasks: &[TaskCommands],
    map_index: &BTreeMap<String, &MapRow>,
    registry: &CommandRegistry,
) -> ClassifiedTasks {
    let mut summaries = Vec::with_capacity(tasks.len());
    let mut eligible_total = 0_u64;
    let mut command_total = 0_u64;
    for task in tasks {
        let (total, eligible, mapped, mapped_case_ids) = classify_task(task, map_index, registry);
        eligible_total += eligible;
        command_total += total;
        summaries.push(TaskSummary {
            total,
            eligible,
            mapped,
            mapped_case_ids,
        });
    }
    ClassifiedTasks {
        summaries,
        eligible_total,
        command_total,
    }
}

/// Pure replay computation over validated task command lists, map rows,
/// measured case deltas, and measured fallback overheads.
pub(crate) fn compute_replay(
    tasks: &[TaskCommands],
    map: &[MapRow],
    measurements: &MeasurementMap,
    overheads: &OverheadMap,
    trace: &Traceability,
    registry: &CommandRegistry,
) -> Result<ReplayComputation, String> {
    if tasks.is_empty() {
        return Err("no trajectory tasks available for replay".to_owned());
    }
    let map_index = build_map_index(map)?;
    validate_measurements(map, measurements)?;
    for arm in PRICING_ARMS {
        if !overheads.contains_key(arm) {
            return Err(format!("missing measured fallback overhead for arm {arm}"));
        }
    }
    let classified = classify_tasks(tasks, &map_index, registry);
    let eligible_share = if classified.command_total == 0 {
        0.0
    } else {
        units_to_f64(classified.eligible_total) / units_to_f64(classified.command_total)
    };
    let median_eligible_per_task = common::median(
        &classified
            .summaries
            .iter()
            .map(|summary| units_to_f64(summary.eligible))
            .collect::<Vec<_>>(),
    );
    let stop_rule = live_ab_stop_rule(eligible_share, median_eligible_per_task).to_owned();
    let mut per_task_rows = Vec::new();
    let mut aggregates: BTreeMap<(String, String), Vec<(f64, f64)>> = BTreeMap::new();
    let mut totals_by_key: BTreeMap<(String, String), (u64, u64, u64, u64)> = BTreeMap::new();
    for (task, summary) in tasks.iter().zip(classified.summaries.iter()) {
        for arm in PRICING_ARMS {
            let overhead = *overheads
                .get(arm)
                .ok_or_else(|| format!("missing fallback overhead for arm {arm}"))?;
            compute_task_arm_rows(
                task,
                trace,
                arm,
                overhead,
                &map_index,
                measurements,
                summary,
                &stop_rule,
                &mut per_task_rows,
                &mut aggregates,
            )?;
            let ineligible = summary.total.saturating_sub(summary.eligible);
            for (scenario, _) in SCENARIOS {
                let entry = totals_by_key
                    .entry((arm.to_owned(), scenario.to_owned()))
                    .or_insert((0, 0, 0, 0));
                entry.0 += summary.eligible;
                entry.1 += summary.mapped;
                entry.2 += ineligible;
                entry.3 += summary.total;
            }
        }
    }
    let task_count = u64::try_from(tasks.len()).unwrap_or(0);
    let mut aggregate_rows = Vec::new();
    for arm in PRICING_ARMS {
        let overhead = *overheads
            .get(arm)
            .ok_or_else(|| format!("missing fallback overhead for arm {arm}"))?;
        for (scenario, _) in SCENARIOS {
            let samples = aggregates
                .get(&(arm.to_owned(), scenario.to_owned()))
                .map_or(&[][..], Vec::as_slice);
            let totals = totals_by_key
                .get(&(arm.to_owned(), scenario.to_owned()))
                .copied()
                .unwrap_or((0, 0, 0, 0));
            let row = compute_aggregate_row(
                trace, arm, scenario, samples, totals, task_count, overhead, &stop_rule,
            );
            if !row.is_empty() {
                aggregate_rows.push(row);
            }
        }
    }
    Ok(ReplayComputation {
        per_task_rows,
        aggregate_rows,
        stop_rule,
        eligible_share,
        median_eligible_per_task,
    })
}

/// Reconcile extracted task counts against `census_per_task.tsv`.
pub(crate) fn reconcile_per_task(
    tasks: &[TaskCommands],
    census: &BTreeMap<String, (u64, u64)>,
    registry: &CommandRegistry,
) -> Result<(), String> {
    if tasks.len() != census.len() {
        return Err(format!(
            "census per-task reconciliation failed: {} tasks extracted vs {} census rows",
            tasks.len(),
            census.len()
        ));
    }
    for task in tasks {
        let Some((expected_commands, expected_eligible)) = census.get(&task.task_id) else {
            return Err(format!(
                "census per-task reconciliation failed: missing task {}",
                task.task_id
            ));
        };
        let total = u64::try_from(task.commands.len()).unwrap_or(0);
        let eligible = task
            .commands
            .iter()
            .filter(|command| {
                classify_command(command, registry) == CommandClass::PipelineStaticEligible
            })
            .count();
        let eligible = u64::try_from(eligible).unwrap_or(0);
        if total != *expected_commands || eligible != *expected_eligible {
            return Err(format!(
                "census per-task reconciliation failed for {}: extracted commands={total} eligible={eligible}, census commands={expected_commands} eligible={expected_eligible}",
                task.task_id
            ));
        }
    }
    Ok(())
}

#[derive(Debug, Clone)]
struct CensusTemplateCount {
    template_id: String,
    category: String,
    count: u64,
}

/// Validate that the replay map covers >= 95% of eligible census commands.
pub(crate) fn mapped_census_coverage(
    census_templates: &[(String, String, u64)],
    map: &[MapRow],
) -> Result<f64, String> {
    let mapped_ids: BTreeSet<&str> = map.iter().map(|row| row.template_id.as_str()).collect();
    let mut total_eligible = 0_u64;
    let mut mapped_eligible = 0_u64;
    for (template, category, count) in census_templates {
        if category != "eligible" {
            continue;
        }
        total_eligible += count;
        if mapped_ids.contains(template.as_str()) {
            mapped_eligible += count;
        }
    }
    if total_eligible == 0 {
        return Ok(1.0);
    }
    let coverage = units_to_f64(mapped_eligible) / units_to_f64(total_eligible);
    if coverage + f64::EPSILON < REQUIRED_MAP_COVERAGE {
        return Err(format!(
            "replay map covers {coverage:.4} of eligible census commands (requires >= {REQUIRED_MAP_COVERAGE:.2})"
        ));
    }
    Ok(coverage)
}

fn parse_map(path: &Path) -> Result<Vec<MapRow>, String> {
    let text =
        fs::read_to_string(path).map_err(|error| format!("read {}: {error}", path.display()))?;
    let table = Table::parse(&text)?;
    table.require_headers(&REPLAY_MAP_COLUMNS)?;
    let mut rows = Vec::with_capacity(table.rows.len());
    for row in &table.rows {
        rows.push(MapRow {
            source_id: col(&table, row, "source_id")?.to_owned(),
            template_id: col(&table, row, "template_id")?.to_owned(),
            template_label: col(&table, row, "template_label")?.to_owned(),
            case_id: col(&table, row, "case_id")?.to_owned(),
            low_slice: col(&table, row, "low_slice")?.to_owned(),
            base_slice: col(&table, row, "base_slice")?.to_owned(),
            high_slice: col(&table, row, "high_slice")?.to_owned(),
            notes: col(&table, row, "notes")?.to_owned(),
            census_eligible_count: col(&table, row, "census_eligible_count")?.to_owned(),
        });
    }
    Ok(rows)
}

fn parse_census_templates(path: &Path) -> Result<Vec<CensusTemplateCount>, String> {
    let text =
        fs::read_to_string(path).map_err(|error| format!("read {}: {error}", path.display()))?;
    let table = Table::parse(&text)?;
    table.require_headers(&census::TEMPLATE_COLUMNS)?;
    let mut rows = Vec::with_capacity(table.rows.len());
    for row in &table.rows {
        let category = col(&table, row, "category")?.to_owned();
        if category != "eligible" && category != "ineligible" {
            return Err(format!("unknown template category: {category:?}"));
        }
        let count = col(&table, row, "count")?
            .parse::<u64>()
            .map_err(|error| format!("invalid template count: {error}"))?;
        rows.push(CensusTemplateCount {
            template_id: col(&table, row, "template_id")?.to_owned(),
            category,
            count,
        });
    }
    Ok(rows)
}

fn parse_census_per_task(path: &Path) -> Result<BTreeMap<String, (u64, u64)>, String> {
    let text =
        fs::read_to_string(path).map_err(|error| format!("read {}: {error}", path.display()))?;
    let table = Table::parse(&text)?;
    table.require_headers(&census::PER_TASK_COLUMNS)?;
    let mut map = BTreeMap::new();
    for row in &table.rows {
        let source = col(&table, row, "source_id")?;
        if source != SNAPSHOT_SOURCE {
            return Err(format!(
                "unexpected census_per_task source_id {source:?} (expected {SNAPSHOT_SOURCE})"
            ));
        }
        let task_id = col(&table, row, "task_id")?.to_owned();
        let commands = col(&table, row, "command_count")?
            .parse::<u64>()
            .map_err(|error| format!("invalid command_count: {error}"))?;
        let eligible = col(&table, row, "static_eligible_count")?
            .parse::<u64>()
            .map_err(|error| format!("invalid static_eligible_count: {error}"))?;
        if map.insert(task_id.clone(), (commands, eligible)).is_some() {
            return Err(format!(
                "duplicate task_id in census_per_task.tsv: {task_id}"
            ));
        }
    }
    Ok(map)
}

fn corpora_dir(root: &Path) -> PathBuf {
    std::env::var("PJ_SUITE_CORPORA_DIR")
        .map_or_else(|_| root.join("target/bench-suite/corpora"), PathBuf::from)
}

fn load_tasks(root: &Path, jq: &Path) -> Result<Vec<TaskCommands>, String> {
    let expectations = slices::load_corpus_expectations(root)?;
    let (expected_bytes, expected_sha) = expectations
        .get(SNAPSHOT_SOURCE)
        .cloned()
        .ok_or_else(|| format!("corpora.tsv missing pinned entry {SNAPSHOT_SOURCE}"))?;
    let corpora = corpora_dir(root);
    let manifest = slices::corpus_sample_path(&corpora, SNAPSHOT_SOURCE);
    verify_sample_file(
        &manifest,
        expected_bytes,
        &expected_sha,
        "swe trajectory manifest",
    )?;
    let files_root = corpora.join(SNAPSHOT_SOURCE).join("files");
    let files = load_trajectory_files(&manifest, &files_root)?;
    let mut tasks = Vec::with_capacity(files.len());
    for file in &files {
        let extracted = extract_trajectory_commands(jq, &file.path)?;
        for item in &extracted {
            if item.instance_id != file.instance_stem {
                return Err(format!(
                    "trajectory {} instance_id {:?} does not match file stem {:?}",
                    file.relative_path, item.instance_id, file.instance_stem
                ));
            }
        }
        tasks.push(TaskCommands {
            task_id: format!("{}/{}", file.mode, file.instance_stem),
            instance_id: file.instance_stem.clone(),
            mode: file.mode.clone(),
            commands: extracted.into_iter().map(|item| item.command).collect(),
        });
    }
    tasks.sort_by(|left, right| left.task_id.cmp(&right.task_id));
    Ok(tasks)
}

fn sample_key(
    run_id: &str,
    host_id: &str,
    case_id: &str,
    slice_id: &str,
    cache_mode: &str,
    arm: &str,
) -> (String, String, String, String, String, String) {
    (
        run_id.to_owned(),
        host_id.to_owned(),
        case_id.to_owned(),
        slice_id.to_owned(),
        cache_mode.to_owned(),
        arm.to_owned(),
    )
}

fn row_sample_key(row: &ResultRow) -> (String, String, String, String, String, String) {
    sample_key(
        &row.run_id,
        &row.host_id,
        &row.case_id,
        &row.slice_id,
        &row.jit_cache_mode,
        &row.arm,
    )
}

fn sample_row_key(sample: &SampleRow) -> (String, String, String, String, String, String) {
    sample_key(
        &sample.run_id,
        &sample.host_id,
        &sample.case_id,
        &sample.slice_id,
        &sample.jit_cache_mode,
        &sample.arm,
    )
}

fn row_measured_delta(row: &ResultRow) -> Result<CaseDelta, String> {
    let shell_wall = row
        .shell_wall_ms_median
        .ok_or_else(|| format!("missing shell wall median for case {}", row.case_id))?;
    let wall = row
        .wall_ms_median
        .ok_or_else(|| format!("missing wall median for case {}", row.case_id))?;
    let shell_cpu = row
        .shell_cpu_ms_median
        .ok_or_else(|| format!("missing shell CPU median for case {}", row.case_id))?;
    let cpu = row
        .cpu_ms_median
        .ok_or_else(|| format!("missing CPU median for case {}", row.case_id))?;
    let delta = CaseDelta {
        wall_saved_ms: shell_wall - wall,
        cpu_saved_ms: shell_cpu - cpu,
    };
    if !delta.wall_saved_ms.is_finite() || !delta.cpu_saved_ms.is_finite() {
        return Err(format!(
            "non-finite measured delta for case {}",
            row.case_id
        ));
    }
    Ok(delta)
}

fn fallback_overhead_for_arm(dataset: &Dataset, arm: &str) -> Result<FallbackOverhead, String> {
    let mut wall_values = Vec::new();
    let mut cpu_values = Vec::new();
    for row in &dataset.results {
        if row.case_class != "fallback"
            || row.status != "ok"
            || row.arm != arm
            || row.parity_ok != 1
        {
            continue;
        }
        let key = row_sample_key(row);
        let mut samples: Vec<&SampleRow> = dataset
            .samples
            .iter()
            .filter(|sample| sample_row_key(sample) == key)
            .collect();
        samples.sort_by_key(|sample| sample.round);
        for sample in samples {
            wall_values.push(sample.arm_wall_ms - sample.shell_wall_ms);
            cpu_values.push(sample.arm_cpu_ms - sample.shell_cpu_ms);
        }
    }
    if wall_values.is_empty() || cpu_values.is_empty() {
        return Err(format!(
            "no measured fallback samples available for arm {arm}"
        ));
    }
    if wall_values.iter().any(|value| !value.is_finite())
        || cpu_values.iter().any(|value| !value.is_finite())
    {
        return Err(format!("non-finite fallback overhead sample for arm {arm}"));
    }
    let wall_ci = bootstrap_median_ci(&wall_values);
    let cpu_ci = bootstrap_median_ci(&cpu_values);
    let includes_zero =
        |bounds: Option<(f64, f64)>| bounds.is_none_or(|(low, high)| low <= 0.0 && high >= 0.0);
    Ok(FallbackOverhead {
        wall_ms: common::median(&wall_values),
        cpu_ms: common::median(&cpu_values),
        wall_ci_includes_zero: includes_zero(wall_ci),
        cpu_ci_includes_zero: includes_zero(cpu_ci),
    })
}

fn load_measurements(dataset: &Dataset) -> Result<(MeasurementMap, OverheadMap), String> {
    let mut deltas = BTreeMap::new();
    for row in &dataset.results {
        if row.case_class != "headline"
            || row.status != "ok"
            || row.jit_cache_mode != "none"
            || !PRICING_ARMS.contains(&row.arm.as_str())
        {
            continue;
        }
        let delta = row_measured_delta(row)?;
        deltas.insert(
            (row.case_id.clone(), row.slice_id.clone(), row.arm.clone()),
            delta,
        );
    }
    let mut overheads = BTreeMap::new();
    for arm in PRICING_ARMS {
        overheads.insert(arm.to_owned(), fallback_overhead_for_arm(dataset, arm)?);
    }
    Ok((deltas, overheads))
}

fn latest_census_dir(root: &Path) -> Result<PathBuf, String> {
    let base = root.join("benchmarks/results");
    let entries =
        fs::read_dir(&base).map_err(|error| format!("read {}: {error}", base.display()))?;
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_dir()
                && path.join("census_funnel.tsv").is_file()
                && path.join("census_per_task.tsv").is_file()
                && path.join("census_templates.tsv").is_file()
        })
        .collect();
    dirs.sort();
    dirs.pop().ok_or_else(|| {
        format!(
            "no census directory found under {} (run just bench-suite-census or pass --census)",
            base.display()
        )
    })
}

struct ReplayArgs {
    root: PathBuf,
    census: Option<PathBuf>,
    inputs: Vec<PathBuf>,
    map: Option<PathBuf>,
    out: Option<PathBuf>,
}

fn parse_replay_args(args: &[String]) -> Result<ReplayArgs, String> {
    let mut root = std::env::current_dir().map_err(|error| format!("cwd: {error}"))?;
    let mut census = None;
    let mut inputs = Vec::new();
    let mut map = None;
    let mut out = None;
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
            "--census" => {
                index += 1;
                census = Some(PathBuf::from(
                    args.get(index)
                        .ok_or_else(|| "missing value for --census".to_owned())?,
                ));
            }
            "--map" => {
                index += 1;
                map = Some(PathBuf::from(
                    args.get(index)
                        .ok_or_else(|| "missing value for --map".to_owned())?,
                ));
            }
            "--out" => {
                index += 1;
                out = Some(PathBuf::from(
                    args.get(index)
                        .ok_or_else(|| "missing value for --out".to_owned())?,
                ));
            }
            "--inputs" => {
                index += 1;
                while index < args.len() && !args[index].starts_with("--") {
                    inputs.push(PathBuf::from(&args[index]));
                    index += 1;
                }
                index = index.wrapping_sub(1);
            }
            other => return Err(format!("replay: unknown argument {other:?}")),
        }
        index += 1;
    }
    Ok(ReplayArgs {
        root,
        census,
        inputs,
        map,
        out,
    })
}

fn write_table(path: &Path, headers: &[&str], rows: &[Vec<String>]) -> Result<(), String> {
    let header_fields: Vec<String> = headers.iter().map(|name| (*name).to_owned()).collect();
    fs::write(path, render_table(&header_fields, rows))
        .map_err(|error| format!("write {}: {error}", path.display()))
}

/// Entry point for `bench_suite replay`.
pub(crate) fn run_replay(args: &[String]) -> Result<(), String> {
    let parsed = parse_replay_args(args)?;
    let (root, census_arg, inputs, map_arg, out_arg) = (
        parsed.root,
        parsed.census,
        parsed.inputs,
        parsed.map,
        parsed.out,
    );
    let path_env = std::env::var("PJ_SUITE_PATH").unwrap_or_else(|_| DEFAULT_PATH.to_owned());
    let jq = resolve_jq(&path_env)?;
    let census_dir = match census_arg {
        Some(dir) => dir,
        None => latest_census_dir(&root)?,
    };
    let map_path = map_arg.unwrap_or_else(|| root.join("benchmarks/replay_map.tsv"));
    let input_dirs = if inputs.is_empty() {
        default_result_dirs(&root)?
    } else {
        inputs
    };
    let datasets = load_datasets(&input_dirs)?;
    let dataset = datasets
        .iter()
        .find(|candidate| candidate.is_primary())
        .ok_or_else(|| "replay requires a primary host dataset".to_owned())?;

    let map = parse_map(&map_path)?;
    let census_templates = parse_census_templates(&census_dir.join("census_templates.tsv"))?;
    let template_tuples: Vec<(String, String, u64)> = census_templates
        .iter()
        .map(|row| (row.template_id.clone(), row.category.clone(), row.count))
        .collect();
    let coverage = mapped_census_coverage(&template_tuples, &map)?;
    let census_per_task = parse_census_per_task(&census_dir.join("census_per_task.tsv"))?;
    let registry = CommandRegistry::new();
    let tasks = load_tasks(&root, &jq)?;
    reconcile_per_task(&tasks, &census_per_task, &registry)?;
    let (measurements, overheads) = load_measurements(dataset)?;
    let trace = Traceability {
        run_id: dataset.run_id().to_owned(),
        host_id: dataset.host_id().to_owned(),
        source_id: SNAPSHOT_SOURCE.to_owned(),
    };
    let computed = compute_replay(&tasks, &map, &measurements, &overheads, &trace, &registry)?;
    let out_dir = out_arg.unwrap_or_else(|| {
        root.join("benchmarks/results")
            .join(format!("replay-{}", crate::runner::today_utc()))
    });
    fs::create_dir_all(&out_dir)
        .map_err(|error| format!("create {}: {error}", out_dir.display()))?;
    write_table(
        &out_dir.join("replay.tsv"),
        &REPLAY_COLUMNS,
        &computed.aggregate_rows,
    )?;
    write_table(
        &out_dir.join("replay_per_task.tsv"),
        &REPLAY_PER_TASK_COLUMNS,
        &computed.per_task_rows,
    )?;
    println!(
        "bench_suite replay: wrote {} ({} tasks, {} per-task rows, {} aggregate rows; map_coverage={coverage:.6}; eligible_share={:.6}; median_eligible_per_task={:.3}; live_ab_stop_rule={})",
        out_dir.display(),
        tasks.len(),
        computed.per_task_rows.len(),
        computed.aggregate_rows.len(),
        computed.eligible_share,
        computed.median_eligible_per_task,
        computed.stop_rule
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map_row(label: &str, case_id: &str) -> MapRow {
        MapRow {
            source_id: "nl2bash".to_owned(),
            template_id: template_id(label),
            template_label: label.to_owned(),
            case_id: case_id.to_owned(),
            low_slice: "xs".to_owned(),
            base_slice: "s".to_owned(),
            high_slice: "m".to_owned(),
            notes: String::new(),
            census_eligible_count: "1".to_owned(),
        }
    }

    fn trace() -> Traceability {
        Traceability {
            run_id: "run-1".to_owned(),
            host_id: "host-1".to_owned(),
            source_id: SNAPSHOT_SOURCE.to_owned(),
        }
    }

    fn measurements_for(
        case_id: &str,
        wall: &[f64],
        cpu: &[f64],
    ) -> BTreeMap<(String, String, String), CaseDelta> {
        let mut map = BTreeMap::new();
        for arm in PRICING_ARMS {
            let (wall_saved, cpu_saved) = if arm == "pj_serial" {
                (wall[0], cpu[0])
            } else {
                (wall[1], cpu[1])
            };
            for (slice, _) in [("xs", 0), ("s", 1), ("m", 2)] {
                let factor = match slice {
                    "xs" => 1.0,
                    "s" => 2.0,
                    _ => 3.0,
                };
                map.insert(
                    (case_id.to_owned(), slice.to_owned(), arm.to_owned()),
                    CaseDelta {
                        wall_saved_ms: wall_saved * factor,
                        cpu_saved_ms: cpu_saved * factor,
                    },
                );
            }
        }
        map
    }

    fn overheads(wall: f64, cpu: f64, includes_zero: bool) -> BTreeMap<String, FallbackOverhead> {
        let mut map = BTreeMap::new();
        for arm in PRICING_ARMS {
            map.insert(
                arm.to_owned(),
                FallbackOverhead {
                    wall_ms: wall,
                    cpu_ms: cpu,
                    wall_ci_includes_zero: includes_zero,
                    cpu_ci_includes_zero: includes_zero,
                },
            );
        }
        map
    }

    fn task(task_id: &str, commands: &[&str]) -> TaskCommands {
        TaskCommands {
            task_id: task_id.to_owned(),
            instance_id: "inst-1".to_owned(),
            mode: "no_think".to_owned(),
            commands: commands
                .iter()
                .map(|command| (*command).to_owned())
                .collect(),
        }
    }

    fn cell(columns: &[&str], row: &[String], name: &str) -> String {
        let index = columns
            .iter()
            .position(|column| *column == name)
            .unwrap_or_else(|| panic!("missing column {name}"));
        row.get(index).cloned().unwrap_or_default()
    }

    fn result(
        tasks: &[TaskCommands],
        map: &[MapRow],
        measurements: &BTreeMap<(String, String, String), CaseDelta>,
        overheads: &BTreeMap<String, FallbackOverhead>,
    ) -> ReplayComputation {
        compute_replay(
            tasks,
            map,
            measurements,
            overheads,
            &trace(),
            &CommandRegistry::new(),
        )
        .unwrap_or_else(|error| panic!("compute_replay failed: {error}"))
    }

    #[test]
    fn synthetic_known_values_and_scenarios() {
        let map = vec![map_row("cat <arg> | grep -F <arg> | wc -l", "case-a")];
        let measurements = measurements_for("case-a", &[10.0, 14.0], &[5.0, 6.0]);
        let overhead = overheads(0.5, 0.25, false);
        let tasks = vec![task(
            "no_think/inst-1",
            &["cat f | grep -F x | wc -l", "python -c 1", "cd /tmp && ls"],
        )];
        let computed = result(&tasks, &map, &measurements, &overhead);
        // 1 eligible mapped + 2 ineligible, for 2 arms x 3 scenarios.
        assert_eq!(computed.per_task_rows.len(), 6);
        assert_eq!(computed.aggregate_rows.len(), 6);
        let low_serial = computed
            .per_task_rows
            .iter()
            .find(|row| {
                cell(&REPLAY_PER_TASK_COLUMNS, row, "arm") == "pj_serial"
                    && cell(&REPLAY_PER_TASK_COLUMNS, row, "size_class") == "low"
            })
            .unwrap_or_else(|| panic!("missing low serial row"));
        assert_eq!(
            cell(&REPLAY_PER_TASK_COLUMNS, low_serial, "eligible_commands"),
            "1"
        );
        assert_eq!(
            cell(&REPLAY_PER_TASK_COLUMNS, low_serial, "mapped_commands"),
            "1"
        );
        assert_eq!(
            cell(&REPLAY_PER_TASK_COLUMNS, low_serial, "mapped_coverage"),
            "1.000000"
        );
        assert_eq!(
            cell(&REPLAY_PER_TASK_COLUMNS, low_serial, "ineligible_commands"),
            "2"
        );
        assert_eq!(
            cell(
                &REPLAY_PER_TASK_COLUMNS,
                low_serial,
                "eligible_wall_saved_ms"
            ),
            "10.000000"
        );
        assert_eq!(
            cell(
                &REPLAY_PER_TASK_COLUMNS,
                low_serial,
                "fallback_wall_overhead_ms"
            ),
            "1.000000"
        );
        assert_eq!(
            cell(
                &REPLAY_PER_TASK_COLUMNS,
                low_serial,
                "modeled_net_wall_saved_ms"
            ),
            "9.000000"
        );
        assert_eq!(
            cell(
                &REPLAY_PER_TASK_COLUMNS,
                low_serial,
                "modeled_net_wall_saved_s"
            ),
            "0.009000"
        );
        assert_eq!(
            cell(
                &REPLAY_PER_TASK_COLUMNS,
                low_serial,
                "modeled_net_cpu_saved_s"
            ),
            "0.004500"
        );
        assert_eq!(
            cell(&REPLAY_PER_TASK_COLUMNS, low_serial, "evidence_class"),
            "modeled"
        );
        assert_eq!(
            cell(&REPLAY_PER_TASK_COLUMNS, low_serial, "outcome"),
            "not_applicable"
        );
        assert_eq!(
            cell(&REPLAY_PER_TASK_COLUMNS, low_serial, "formula_version"),
            "replay_v1"
        );
        assert_eq!(
            cell(&REPLAY_PER_TASK_COLUMNS, low_serial, "run_id"),
            "run-1"
        );
        assert_eq!(
            cell(&REPLAY_PER_TASK_COLUMNS, low_serial, "host_id"),
            "host-1"
        );
        assert_eq!(
            cell(&REPLAY_PER_TASK_COLUMNS, low_serial, "source_id"),
            "swe-deepseek-v4-flash"
        );
        let high_j4 = computed
            .per_task_rows
            .iter()
            .find(|row| {
                cell(&REPLAY_PER_TASK_COLUMNS, row, "arm") == "pj_j4"
                    && cell(&REPLAY_PER_TASK_COLUMNS, row, "size_class") == "high"
            })
            .unwrap_or_else(|| panic!("missing high j4 row"));
        assert_eq!(
            cell(&REPLAY_PER_TASK_COLUMNS, high_j4, "eligible_wall_saved_ms"),
            "42.000000"
        );
        assert_eq!(
            cell(
                &REPLAY_PER_TASK_COLUMNS,
                high_j4,
                "modeled_net_wall_saved_ms"
            ),
            "41.000000"
        );
        let aggregate = computed
            .aggregate_rows
            .iter()
            .find(|row| {
                cell(&REPLAY_COLUMNS, row, "arm") == "pj_serial"
                    && cell(&REPLAY_COLUMNS, row, "size_class") == "base"
            })
            .unwrap_or_else(|| panic!("missing aggregate row"));
        assert_eq!(cell(&REPLAY_COLUMNS, aggregate, "tasks"), "1");
        assert_eq!(
            cell(&REPLAY_COLUMNS, aggregate, "mean_net_wall_saved_s_per_task"),
            "0.019000"
        );
        assert_eq!(
            cell(
                &REPLAY_COLUMNS,
                aggregate,
                "net_wall_saved_s_per_1000_tasks"
            ),
            "19.000000"
        );
        assert_eq!(
            cell(&REPLAY_COLUMNS, aggregate, "evidence_class"),
            "modeled"
        );
        assert_eq!(
            cell(&REPLAY_COLUMNS, aggregate, "outcome"),
            "not_applicable"
        );
        assert_eq!(
            cell(&REPLAY_COLUMNS, aggregate, "live_ab_stop_rule"),
            "clear"
        );
    }

    #[test]
    fn zero_eligible_and_fallback_overhead_flag() {
        let map = vec![map_row("cat <arg> | wc -l", "case-a")];
        let measurements = measurements_for("case-a", &[10.0, 10.0], &[5.0, 5.0]);
        let overhead = overheads(0.5, 0.25, true);
        let tasks = vec![task("t1", &["python -c 1", "cd /x && ls"])];
        let computed = result(&tasks, &map, &measurements, &overhead);
        let row = computed
            .per_task_rows
            .iter()
            .find(|row| cell(&REPLAY_PER_TASK_COLUMNS, row, "arm") == "pj_serial")
            .unwrap_or_else(|| panic!("missing row"));
        assert_eq!(
            cell(&REPLAY_PER_TASK_COLUMNS, row, "eligible_commands"),
            "0"
        );
        assert_eq!(cell(&REPLAY_PER_TASK_COLUMNS, row, "mapped_commands"), "0");
        assert_eq!(
            cell(&REPLAY_PER_TASK_COLUMNS, row, "mapped_coverage"),
            "1.000000"
        );
        assert_eq!(
            cell(&REPLAY_PER_TASK_COLUMNS, row, "modeled_net_wall_saved_ms"),
            "-1.000000"
        );
        assert_eq!(
            cell(&REPLAY_PER_TASK_COLUMNS, row, "modeled_net_wall_saved_s"),
            "-0.001000"
        );
        assert_eq!(
            cell(
                &REPLAY_PER_TASK_COLUMNS,
                row,
                "fallback_overhead_ci_includes_zero"
            ),
            "1"
        );
        assert!(
            cell(&REPLAY_PER_TASK_COLUMNS, row, "notes")
                .contains("fallback overhead CI includes 0")
        );
        // Mean is negative; median with one task is negative.
        let aggregate = computed
            .aggregate_rows
            .iter()
            .find(|row| cell(&REPLAY_COLUMNS, row, "arm") == "pj_serial")
            .unwrap_or_else(|| panic!("missing aggregate"));
        assert_eq!(
            cell(&REPLAY_COLUMNS, aggregate, "mean_net_wall_saved_s_per_task"),
            "-0.001000"
        );
        assert_eq!(
            cell(
                &REPLAY_COLUMNS,
                aggregate,
                "median_net_wall_saved_s_per_task"
            ),
            "-0.001000"
        );
        assert_eq!(
            cell(
                &REPLAY_COLUMNS,
                aggregate,
                "fallback_overhead_ci_includes_zero"
            ),
            "1"
        );
        assert_eq!(computed.stop_rule, "stop");
    }

    #[test]
    fn partial_mapping_coverage_counts_only_mapped_commands() {
        let map = vec![map_row("cat <arg> | wc -l", "case-a")];
        let measurements = measurements_for("case-a", &[10.0, 10.0], &[5.0, 5.0]);
        let overhead = overheads(0.0, 0.0, false);
        let tasks = vec![task(
            "t1",
            &["cat f | wc -l", "cat f | grep -F x | wc -l", "python -c 1"],
        )];
        let computed = result(&tasks, &map, &measurements, &overhead);
        let row = computed
            .per_task_rows
            .iter()
            .find(|row| cell(&REPLAY_PER_TASK_COLUMNS, row, "arm") == "pj_serial")
            .unwrap_or_else(|| panic!("missing row"));
        assert_eq!(
            cell(&REPLAY_PER_TASK_COLUMNS, row, "eligible_commands"),
            "2"
        );
        assert_eq!(cell(&REPLAY_PER_TASK_COLUMNS, row, "mapped_commands"), "1");
        assert_eq!(
            cell(&REPLAY_PER_TASK_COLUMNS, row, "mapped_coverage"),
            "0.500000"
        );
        assert_eq!(
            cell(&REPLAY_PER_TASK_COLUMNS, row, "ineligible_commands"),
            "1"
        );
        assert_eq!(
            cell(&REPLAY_PER_TASK_COLUMNS, row, "eligible_wall_saved_ms"),
            "10.000000"
        );
        assert!(cell(&REPLAY_PER_TASK_COLUMNS, row, "notes").contains("partial mapping"));
    }

    #[test]
    fn empty_tasks_and_missing_measurements_fail() {
        let map = vec![map_row("cat <arg> | wc -l", "case-a")];
        let measurements = measurements_for("case-a", &[1.0, 1.0], &[1.0, 1.0]);
        let overhead = overheads(0.1, 0.1, false);
        let registry = CommandRegistry::new();
        let empty = compute_replay(&[], &map, &measurements, &overhead, &trace(), &registry);
        assert!(empty.is_err());
        let tasks = vec![task("t1", &["cat f | wc -l"])];
        let mut missing = measurements.clone();
        missing.remove(&("case-a".to_owned(), "s".to_owned(), "pj_serial".to_owned()));
        let error = compute_replay(&tasks, &map, &missing, &overhead, &trace(), &registry);
        assert!(
            matches!(error, Err(message) if message.contains("missing measured case/slice/arm"))
        );
        let mut no_overhead = overhead.clone();
        no_overhead.remove("pj_j4");
        let error = compute_replay(
            &tasks,
            &map,
            &measurements,
            &no_overhead,
            &trace(),
            &registry,
        );
        assert!(
            matches!(error, Err(message) if message.contains("fallback overhead for arm pj_j4"))
        );
    }

    #[test]
    fn stop_rule_boundaries() {
        assert_eq!(live_ab_stop_rule(0.0199, 1.0), "stop");
        assert_eq!(live_ab_stop_rule(0.02, 1.0), "clear");
        assert_eq!(live_ab_stop_rule(0.5, 0.0), "stop");
        assert_eq!(live_ab_stop_rule(0.0, 1.0), "stop");
        assert_eq!(live_ab_stop_rule(0.02, 0.5), "clear");
        assert_eq!(live_ab_stop_rule(f64::NAN, 1.0), "stop");
    }

    #[test]
    fn map_coverage_requires_ninety_five_percent() {
        let map = vec![map_row("cat <arg> | wc -l", "case-a")];
        let id = template_id("cat <arg> | wc -l");
        let ok = mapped_census_coverage(
            &[
                (id.clone(), "eligible".to_owned(), 95),
                (id.clone(), "ineligible".to_owned(), 5),
            ],
            &map,
        );
        assert_eq!(ok, Ok(1.0));
        let partial = mapped_census_coverage(
            &[
                (id.clone(), "eligible".to_owned(), 95),
                (template_id("other <arg>"), "eligible".to_owned(), 5),
            ],
            &map,
        );
        assert_eq!(partial, Ok(0.95));
        let low = mapped_census_coverage(
            &[
                (id, "eligible".to_owned(), 94),
                (template_id("other <arg>"), "eligible".to_owned(), 6),
            ],
            &map,
        );
        assert!(low.is_err());
        assert_eq!(mapped_census_coverage(&[], &map), Ok(1.0));
    }

    #[test]
    fn map_validation_rejects_id_mismatch_and_duplicates() {
        let mut row = map_row("cat <arg> | wc -l", "case-a");
        row.template_id = "tpl_bad".to_owned();
        assert!(build_map_index(&[row]).is_err());
        let row = map_row("cat <arg> | wc -l", "case-a");
        assert!(build_map_index(&[row.clone(), row]).is_err());
    }

    #[test]
    fn reconciliation_detects_mismatch_and_duplicates() {
        let registry = CommandRegistry::new();
        let tasks = vec![task("t1", &["cat f | wc -l", "python -c 1"])];
        let mut census = BTreeMap::new();
        census.insert("t1".to_owned(), (2, 1));
        assert!(reconcile_per_task(&tasks, &census, &registry).is_ok());
        let mut wrong = BTreeMap::new();
        wrong.insert("t1".to_owned(), (2, 0));
        assert!(reconcile_per_task(&tasks, &wrong, &registry).is_err());
        let mut missing = BTreeMap::new();
        assert!(reconcile_per_task(&tasks, &missing, &registry).is_err());
    }

    #[test]
    fn aggregate_recomputation_is_deterministic() {
        let map = vec![map_row("cat <arg> | grep -F <arg> | wc -l", "case-a")];
        let measurements = measurements_for("case-a", &[10.0, 12.0], &[4.0, 5.0]);
        let overhead = overheads(0.2, 0.1, false);
        let tasks = vec![
            task("t1", &["cat f | grep -F x | wc -l", "python -c 1"]),
            task(
                "t2",
                &["cat g | grep -F y | wc -l", "python -c 2", "sed -n 1p f"],
            ),
        ];
        let first = result(&tasks, &map, &measurements, &overhead);
        let second = result(&tasks, &map, &measurements, &overhead);
        assert_eq!(first.per_task_rows, second.per_task_rows);
        assert_eq!(first.aggregate_rows, second.aggregate_rows);
        let aggregate = first
            .aggregate_rows
            .iter()
            .find(|row| {
                cell(&REPLAY_COLUMNS, row, "arm") == "pj_serial"
                    && cell(&REPLAY_COLUMNS, row, "size_class") == "low"
            })
            .unwrap_or_else(|| panic!("missing aggregate"));
        // Task1: eligible 10ms - 1*0.2 = 9.8ms; Task2: 10 - 2*0.2 = 9.6ms.
        // Mean = 9.7ms = 0.0097s; per 1000 = 9.7s.
        assert_eq!(cell(&REPLAY_COLUMNS, aggregate, "tasks"), "2");
        assert_eq!(cell(&REPLAY_COLUMNS, aggregate, "eligible_commands"), "2");
        assert_eq!(cell(&REPLAY_COLUMNS, aggregate, "mapped_commands"), "2");
        assert_eq!(cell(&REPLAY_COLUMNS, aggregate, "ineligible_commands"), "3");
        assert_eq!(
            cell(&REPLAY_COLUMNS, aggregate, "mean_net_wall_saved_s_per_task"),
            "0.009700"
        );
        assert_eq!(
            cell(
                &REPLAY_COLUMNS,
                aggregate,
                "median_net_wall_saved_s_per_task"
            ),
            "0.009700"
        );
        assert_eq!(
            cell(
                &REPLAY_COLUMNS,
                aggregate,
                "net_wall_saved_s_per_1000_tasks"
            ),
            "9.700000"
        );
        assert_eq!(first.eligible_share, 2.0 / 5.0);
        assert!((first.median_eligible_per_task - 1.0).abs() < f64::EPSILON);
        assert_eq!(first.stop_rule, "clear");
    }
}
