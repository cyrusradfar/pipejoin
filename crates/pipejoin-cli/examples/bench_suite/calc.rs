//! Savings calculator and one-way sensitivity for measured per-1,000-call and
//! modeled per-1,000-task results.
//!
//! Pricing inputs accept only the `pj_serial` and `pj_j4` arms; the default
//! jobs arm is host-specific and rejected. All modeled rows are
//! `evidence_class=modeled`; no token-cost savings are claimed.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::constants::{PRICING_ARMS, SCHEMA_VERSION};
use crate::model::{ResultRow, col};
use crate::report::default_result_dirs;
use crate::tsv::{Table, render_table};
use crate::validate::{Dataset, load_datasets};

/// Calculator formula version recorded on every row.
pub(crate) const CALC_FORMULA_VERSION: &str = "calc_v1";

const SECONDS_PER_HOUR: f64 = 3600.0;
const TASKS_PER_1000: f64 = 1000.0;
const DEFAULT_VCPU_HOUR: [f64; 3] = [0.02, 0.05, 0.10];
const DEFAULT_VCPUS: [f64; 3] = [2.0, 4.0, 8.0];
const DEFAULT_CRITICAL_PATH: [f64; 3] = [0.25, 0.5, 1.0];
const DEFAULT_SIZE: &str = "s";
const SIZE_CLASSES: [&str; 3] = ["xs", "s", "m"];
const SCENARIOS: [&str; 3] = ["low", "base", "high"];
const LEVERS: [&str; 4] = ["vcpu_hour_usd", "vcpus", "critical_path", "size_class"];
const SENSITIVITY_METRICS: [&str; 2] = ["container_usd", "wall_saved_s"];
const MODEL_METRICS: [&str; 7] = [
    "wall_saved_s",
    "cpu_saved_s",
    "agent_wall_saved_s",
    "container_vcpu_saved_s",
    "container_usd",
    "shared_cpu_usd",
    "llm_cost_delta_usd",
];

/// Columns of `calc.tsv`.
pub(crate) const CALC_COLUMNS: [&str; 19] = [
    "schema_version",
    "run_id",
    "host_id",
    "source_id",
    "per_basis",
    "scope",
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
    "formula_version",
    "coverage",
    "notes",
];

/// Columns of `calc_sensitivity.tsv`.
pub(crate) const SENSITIVITY_COLUMNS: [&str; 18] = [
    "schema_version",
    "run_id",
    "host_id",
    "source_id",
    "arm",
    "lever",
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

/// Modeled assumptions with low/base/high lever values.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CalcAssumptions {
    pub vcpu_hour: [f64; 3],
    pub vcpus: [f64; 3],
    pub critical_path: [f64; 3],
    pub size: String,
}

impl Default for CalcAssumptions {
    fn default() -> Self {
        Self {
            vcpu_hour: DEFAULT_VCPU_HOUR,
            vcpus: DEFAULT_VCPUS,
            critical_path: DEFAULT_CRITICAL_PATH,
            size: DEFAULT_SIZE.to_owned(),
        }
    }
}

/// Inputs to the modeled savings formulas.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ModelInput {
    pub wall_saved_s: f64,
    pub cpu_saved_s: f64,
    pub vcpu_hour_usd: f64,
    pub vcpus: f64,
    pub critical_path: f64,
}

/// Outputs of the modeled savings formulas.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ModelOutput {
    pub wall_saved_s: f64,
    pub cpu_saved_s: f64,
    pub agent_wall_saved_s: f64,
    pub container_vcpu_saved_s: f64,
    pub container_usd: f64,
    pub shared_cpu_usd: f64,
    pub llm_cost_delta_usd: f64,
}

fn clean_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn unit_of(metric: &str) -> Result<&'static str, String> {
    match metric {
        "wall_saved_s" | "cpu_saved_s" | "agent_wall_saved_s" | "container_vcpu_saved_s" => Ok("s"),
        "container_usd" | "shared_cpu_usd" | "llm_cost_delta_usd" => Ok("USD"),
        other => Err(format!("unknown modeled metric: {other}")),
    }
}

fn metric_value(output: &ModelOutput, metric: &str) -> Result<f64, String> {
    let value = match metric {
        "wall_saved_s" => output.wall_saved_s,
        "cpu_saved_s" => output.cpu_saved_s,
        "agent_wall_saved_s" => output.agent_wall_saved_s,
        "container_vcpu_saved_s" => output.container_vcpu_saved_s,
        "container_usd" => output.container_usd,
        "shared_cpu_usd" => output.shared_cpu_usd,
        "llm_cost_delta_usd" => output.llm_cost_delta_usd,
        other => return Err(format!("unknown modeled metric: {other}")),
    };
    Ok(value)
}

fn validate_model_inputs(input: ModelInput) -> Result<(), String> {
    let values = [
        ("wall_saved_s", input.wall_saved_s),
        ("cpu_saved_s", input.cpu_saved_s),
        ("vcpu_hour_usd", input.vcpu_hour_usd),
        ("vcpus", input.vcpus),
        ("critical_path", input.critical_path),
    ];
    for (label, value) in values {
        if !value.is_finite() {
            return Err(format!("non-finite calculator input for {label}"));
        }
    }
    if input.vcpu_hour_usd < 0.0 || input.vcpus < 0.0 || input.critical_path < 0.0 {
        return Err(
            "negative calculator assumption (vcpu_hour_usd, vcpus, critical_path must be >= 0)"
                .to_owned(),
        );
    }
    Ok(())
}

/// Apply the design §5.9 modeled savings formulas.
pub(crate) fn compute_model(input: ModelInput) -> Result<ModelOutput, String> {
    validate_model_inputs(input)?;
    let wall_saved_s = clean_zero(input.wall_saved_s);
    let cpu_saved_s = clean_zero(input.cpu_saved_s);
    let agent_wall_saved_s = clean_zero(wall_saved_s * input.critical_path);
    let container_vcpu_saved_s = clean_zero(agent_wall_saved_s * input.vcpus);
    let container_usd = clean_zero(container_vcpu_saved_s * input.vcpu_hour_usd / SECONDS_PER_HOUR);
    let shared_cpu_usd = clean_zero(cpu_saved_s * input.vcpu_hour_usd / SECONDS_PER_HOUR);
    let output = ModelOutput {
        wall_saved_s,
        cpu_saved_s,
        agent_wall_saved_s,
        container_vcpu_saved_s,
        container_usd,
        shared_cpu_usd,
        llm_cost_delta_usd: 0.0,
    };
    let outputs = [
        output.wall_saved_s,
        output.cpu_saved_s,
        output.agent_wall_saved_s,
        output.container_vcpu_saved_s,
        output.container_usd,
        output.shared_cpu_usd,
        output.llm_cost_delta_usd,
    ];
    if outputs.iter().any(|value| !value.is_finite()) {
        return Err("non-finite calculator output".to_owned());
    }
    Ok(output)
}

/// Reject any arm other than the serial and 4-job pricing arms.
pub(crate) fn validate_pricing_arm(arm: &str) -> Result<(), String> {
    if PRICING_ARMS.contains(&arm) {
        Ok(())
    } else {
        Err(format!(
            "arm {arm:?} is not allowed in pricing inputs (only pj_serial and pj_j4; pj_default is host-specific and never priced)"
        ))
    }
}

fn parse_finite(raw: &str, label: &str) -> Result<f64, String> {
    let value = raw
        .parse::<f64>()
        .map_err(|error| format!("invalid {label}: {raw:?} ({error})"))?;
    if !value.is_finite() {
        return Err(format!("non-finite {label}: {raw:?}"));
    }
    Ok(value)
}

fn parse_finite_opt(raw: &str, label: &str) -> Result<Option<f64>, String> {
    if raw.is_empty() {
        return Ok(None);
    }
    parse_finite(raw, label).map(Some)
}

fn fmt(value: f64) -> String {
    format!("{:.6}", clean_zero(value))
}

fn fmt_input(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.6}")
    }
}

fn size_to_replay_scenario(size: &str) -> Result<&'static str, String> {
    match size {
        "xs" => Ok("low"),
        "s" => Ok("base"),
        "m" => Ok("high"),
        other => Err(format!(
            "unknown size class {other:?} (expected xs, s, or m)"
        )),
    }
}

fn scenario_size(scenario: &str, base_size: &str) -> Result<String, String> {
    match scenario {
        "low" => Ok("xs".to_owned()),
        "base" => Ok(base_size.to_owned()),
        "high" => Ok("m".to_owned()),
        other => Err(format!("unknown scenario {other:?}")),
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ReplayPricingRow {
    pub arm: String,
    pub size_class: String,
    pub mean_net_wall_saved_s: f64,
    pub mean_net_cpu_saved_s: f64,
    pub mapped_coverage: Option<f64>,
}

#[derive(Debug, Clone)]
pub(crate) struct ReplayPricing {
    pub rows: Vec<ReplayPricingRow>,
    pub run_id: String,
    pub host_id: String,
    pub source_id: String,
}

impl ReplayPricing {
    fn lookup(&self, arm: &str, replay_scenario: &str) -> Result<&ReplayPricingRow, String> {
        validate_pricing_arm(arm)?;
        self.rows
            .iter()
            .find(|row| row.arm == arm && row.size_class == replay_scenario)
            .ok_or_else(|| {
                format!("replay pricing input is missing arm={arm} size_class={replay_scenario}")
            })
    }

    fn wall_cpu_per_1000(
        &self,
        arm: &str,
        replay_scenario: &str,
    ) -> Result<(f64, f64, Option<f64>), String> {
        let row = self.lookup(arm, replay_scenario)?;
        let wall = row.mean_net_wall_saved_s * TASKS_PER_1000;
        let cpu = row.mean_net_cpu_saved_s * TASKS_PER_1000;
        if !wall.is_finite() || !cpu.is_finite() {
            return Err("non-finite replay savings per 1,000 tasks".to_owned());
        }
        Ok((clean_zero(wall), clean_zero(cpu), row.mapped_coverage))
    }
}

fn parse_replay_table(path: &Path) -> Result<ReplayPricing, String> {
    let text =
        fs::read_to_string(path).map_err(|error| format!("read {}: {error}", path.display()))?;
    let table = Table::parse(&text)?;
    table.require_headers(&crate::replay::REPLAY_COLUMNS)?;
    let mut rows = Vec::new();
    let mut traces = BTreeSet::new();
    let mut keys = BTreeSet::new();
    for row in &table.rows {
        let evidence = col(&table, row, "evidence_class")?;
        if evidence != "modeled" {
            return Err(format!(
                "replay pricing inputs require evidence_class=modeled, found {evidence:?} (observed rows are rejected)"
            ));
        }
        let outcome = col(&table, row, "outcome")?;
        if outcome != "not_applicable" {
            return Err(format!(
                "replay pricing inputs require outcome=not_applicable, found {outcome:?}"
            ));
        }
        let arm = col(&table, row, "arm")?;
        validate_pricing_arm(arm)?;
        let size_class = col(&table, row, "size_class")?;
        if !SCENARIOS.contains(&size_class) {
            return Err(format!("unknown replay size_class {size_class:?}"));
        }
        let run_id = col(&table, row, "run_id")?.to_owned();
        let host_id = col(&table, row, "host_id")?.to_owned();
        let source_id = col(&table, row, "source_id")?.to_owned();
        traces.insert((run_id.clone(), host_id.clone(), source_id.clone()));
        let key = (arm.to_owned(), size_class.to_owned());
        if !keys.insert(key) {
            return Err(format!(
                "duplicate replay pricing key arm={arm} size_class={size_class}"
            ));
        }
        rows.push(ReplayPricingRow {
            arm: arm.to_owned(),
            size_class: size_class.to_owned(),
            mean_net_wall_saved_s: parse_finite(
                col(&table, row, "mean_net_wall_saved_s_per_task")?,
                "mean_net_wall_saved_s_per_task",
            )?,
            mean_net_cpu_saved_s: parse_finite(
                col(&table, row, "mean_net_cpu_saved_s_per_task")?,
                "mean_net_cpu_saved_s_per_task",
            )?,
            mapped_coverage: parse_finite_opt(
                col(&table, row, "mapped_coverage")?,
                "mapped_coverage",
            )?,
        });
    }
    if traces.len() != 1 {
        return Err(format!(
            "replay pricing inputs must share one run_id/host_id/source_id trace, found {}",
            traces.len()
        ));
    }
    let (run_id, host_id, source_id) = traces
        .into_iter()
        .next()
        .ok_or_else(|| "replay pricing input has no rows".to_owned())?;
    Ok(ReplayPricing {
        rows,
        run_id,
        host_id,
        source_id,
    })
}

/// Build measured per-1,000-eligible-call rows from raw headline results.
pub(crate) fn compute_measured_rows(
    rows: &[ResultRow],
    run_id: &str,
    host_id: &str,
) -> Result<Vec<Vec<String>>, String> {
    let mut groups: BTreeMap<(String, String, String), Vec<(f64, f64)>> = BTreeMap::new();
    for row in rows {
        if row.case_class != "headline" || row.status != "ok" || row.jit_cache_mode != "none" {
            continue;
        }
        if !SIZE_CLASSES.contains(&row.slice_id.as_str())
            || !PRICING_ARMS.contains(&row.arm.as_str())
        {
            continue;
        }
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
        let wall_delta = shell_wall - wall;
        let cpu_delta = shell_cpu - cpu;
        if !wall_delta.is_finite() || !cpu_delta.is_finite() {
            return Err(format!(
                "non-finite measured delta for case {}",
                row.case_id
            ));
        }
        groups
            .entry((row.segment.clone(), row.slice_id.clone(), row.arm.clone()))
            .or_default()
            .push((wall_delta, cpu_delta));
    }
    let mut out = Vec::new();
    for ((segment, size, arm), deltas) in groups {
        let walls: Vec<f64> = deltas.iter().map(|(wall, _)| *wall).collect();
        let cpus: Vec<f64> = deltas.iter().map(|(_, cpu)| *cpu).collect();
        let median_wall = clean_zero(crate::common::median(&walls));
        let median_cpu = clean_zero(crate::common::median(&cpus));
        let notes = format!(
            "measured median across {} headline case(s): (shell - arm) delta ms per call equals seconds saved per 1,000 calls; only pj_serial and pj_j4 priced",
            deltas.len()
        );
        for (metric, value, unit) in [
            ("wall_saved_s", median_wall, "s"),
            ("cpu_saved_s", median_cpu, "s"),
        ] {
            out.push(vec![
                SCHEMA_VERSION.to_string(),
                run_id.to_owned(),
                host_id.to_owned(),
                String::new(),
                "per_1000_eligible_calls".to_owned(),
                segment.clone(),
                arm.clone(),
                size.clone(),
                "base".to_owned(),
                String::new(),
                String::new(),
                String::new(),
                metric.to_owned(),
                fmt(value),
                unit.to_owned(),
                "measured".to_owned(),
                CALC_FORMULA_VERSION.to_owned(),
                String::new(),
                notes.clone(),
            ]);
        }
    }
    Ok(out)
}

fn assumption_note(census_share: &str) -> String {
    format!(
        "census_snapshot_static_eligible_share={census_share}; replay net savings include measured fallback overhead; only pj_serial and pj_j4 priced; pj_default never priced"
    )
}

#[allow(clippy::too_many_arguments)]
fn modeled_row(
    trace: (&str, &str, &str),
    arm: &str,
    size: &str,
    scenario: &str,
    values: (f64, f64, f64),
    metric: &str,
    value: f64,
    coverage: Option<f64>,
    census_share: &str,
) -> Result<Vec<String>, String> {
    let (vcpu_hour, vcpus, critical_path) = values;
    let mut notes = assumption_note(census_share);
    if metric == "llm_cost_delta_usd" {
        notes.push_str("; pj output is byte-identical so token use is assumed unchanged; llm_cost_delta_usd=0; live token check deferred; no token-cost savings claimed");
    }
    Ok(vec![
        SCHEMA_VERSION.to_string(),
        trace.0.to_owned(),
        trace.1.to_owned(),
        trace.2.to_owned(),
        "per_1000_coding_tasks".to_owned(),
        "coding_tasks".to_owned(),
        arm.to_owned(),
        size.to_owned(),
        scenario.to_owned(),
        fmt_input(vcpu_hour),
        fmt_input(vcpus),
        fmt_input(critical_path),
        metric.to_owned(),
        fmt(value),
        unit_of(metric)?.to_owned(),
        "modeled".to_owned(),
        CALC_FORMULA_VERSION.to_owned(),
        coverage.map_or_else(String::new, fmt),
        notes,
    ])
}

fn model_at(
    replay: &ReplayPricing,
    arm: &str,
    size: &str,
    vcpu_hour: f64,
    vcpus: f64,
    critical_path: f64,
) -> Result<(ModelOutput, Option<f64>), String> {
    let replay_scenario = size_to_replay_scenario(size)?;
    let (wall_saved_s, cpu_saved_s, coverage) = replay.wall_cpu_per_1000(arm, replay_scenario)?;
    let output = compute_model(ModelInput {
        wall_saved_s,
        cpu_saved_s,
        vcpu_hour_usd: vcpu_hour,
        vcpus,
        critical_path,
    })?;
    Ok((output, coverage))
}

/// Modeled scenario rows plus one-way sensitivity rows.
pub(crate) struct ModeledRows {
    pub calc_rows: Vec<Vec<String>>,
    pub sensitivity_rows: Vec<Vec<String>>,
}

/// Build modeled per-1,000-task scenario rows and one-way sensitivity rows.
pub(crate) fn compute_modeled_rows(
    replay: &ReplayPricing,
    assumptions: &CalcAssumptions,
    census_share: &str,
) -> Result<ModeledRows, String> {
    let trace = (
        replay.run_id.as_str(),
        replay.host_id.as_str(),
        replay.source_id.as_str(),
    );
    let mut calc_rows = Vec::new();
    for (index, scenario) in SCENARIOS.iter().enumerate() {
        let size = scenario_size(scenario, &assumptions.size)?;
        let vcpu_hour = assumptions.vcpu_hour[index];
        let vcpus = assumptions.vcpus[index];
        let critical_path = assumptions.critical_path[index];
        for arm in PRICING_ARMS {
            let (output, coverage) = model_at(replay, arm, &size, vcpu_hour, vcpus, critical_path)?;
            for metric in MODEL_METRICS {
                calc_rows.push(modeled_row(
                    trace,
                    arm,
                    &size,
                    scenario,
                    (vcpu_hour, vcpus, critical_path),
                    metric,
                    metric_value(&output, metric)?,
                    coverage,
                    census_share,
                )?);
            }
        }
    }
    let sensitivity_rows = compute_sensitivity_rows(replay, assumptions, census_share)?;
    Ok(ModeledRows {
        calc_rows,
        sensitivity_rows,
    })
}

fn lever_inputs(assumptions: &CalcAssumptions, lever: &str) -> (String, String, String) {
    match lever {
        "vcpu_hour_usd" => (
            fmt_input(assumptions.vcpu_hour[0]),
            fmt_input(assumptions.vcpu_hour[1]),
            fmt_input(assumptions.vcpu_hour[2]),
        ),
        "vcpus" => (
            fmt_input(assumptions.vcpus[0]),
            fmt_input(assumptions.vcpus[1]),
            fmt_input(assumptions.vcpus[2]),
        ),
        "critical_path" => (
            fmt_input(assumptions.critical_path[0]),
            fmt_input(assumptions.critical_path[1]),
            fmt_input(assumptions.critical_path[2]),
        ),
        _ => ("xs".to_owned(), assumptions.size.clone(), "m".to_owned()),
    }
}

fn model_for_lever(
    replay: &ReplayPricing,
    arm: &str,
    assumptions: &CalcAssumptions,
    lever: &str,
    index: usize,
) -> Result<ModelOutput, String> {
    let vcpu_hour = if lever == "vcpu_hour_usd" {
        assumptions.vcpu_hour[index]
    } else {
        assumptions.vcpu_hour[1]
    };
    let vcpus = if lever == "vcpus" {
        assumptions.vcpus[index]
    } else {
        assumptions.vcpus[1]
    };
    let critical_path = if lever == "critical_path" {
        assumptions.critical_path[index]
    } else {
        assumptions.critical_path[1]
    };
    let size = if lever == "size_class" {
        SIZE_CLASSES[index].to_owned()
    } else {
        assumptions.size.clone()
    };
    let (output, _) = model_at(replay, arm, &size, vcpu_hour, vcpus, critical_path)?;
    Ok(output)
}

fn compute_sensitivity_rows(
    replay: &ReplayPricing,
    assumptions: &CalcAssumptions,
    census_share: &str,
) -> Result<Vec<Vec<String>>, String> {
    let mut rows = Vec::new();
    for arm in PRICING_ARMS {
        for lever in LEVERS {
            let (low_input, base_input, high_input) = lever_inputs(assumptions, lever);
            for metric in SENSITIVITY_METRICS {
                let low = model_for_lever(replay, arm, assumptions, lever, 0)?;
                let base = model_for_lever(replay, arm, assumptions, lever, 1)?;
                let high = model_for_lever(replay, arm, assumptions, lever, 2)?;
                rows.push(vec![
                    SCHEMA_VERSION.to_string(),
                    replay.run_id.clone(),
                    replay.host_id.clone(),
                    replay.source_id.clone(),
                    arm.to_owned(),
                    lever.to_owned(),
                    low_input.clone(),
                    base_input.clone(),
                    high_input.clone(),
                    metric.to_owned(),
                    fmt(metric_value(&low, metric)?),
                    fmt(metric_value(&base, metric)?),
                    fmt(metric_value(&high, metric)?),
                    unit_of(metric)?.to_owned(),
                    "per_1000_coding_tasks".to_owned(),
                    "modeled".to_owned(),
                    CALC_FORMULA_VERSION.to_owned(),
                    format!(
                        "one-way sensitivity; all other levers at base; size_class uses xs/base/m replay aggregates; {}",
                        assumption_note(census_share)
                    ),
                ]);
            }
        }
    }
    Ok(rows)
}

fn read_census_snapshot_share(census_dir: &Path) -> Result<f64, String> {
    let path = census_dir.join("census_funnel.tsv");
    let text =
        fs::read_to_string(&path).map_err(|error| format!("read {}: {error}", path.display()))?;
    let table = Table::parse(&text)?;
    table.require_headers(&crate::census::FUNNEL_COLUMNS)?;
    for row in &table.rows {
        if col(&table, row, "source_id")? == crate::census::SNAPSHOT_SOURCE
            && col(&table, row, "stage_id")? == "pipeline_static_eligible"
        {
            let proportion = parse_finite(col(&table, row, "proportion")?, "census proportion")?;
            return Ok(proportion);
        }
    }
    Err(format!(
        "census funnel {} has no snapshot pipeline_static_eligible row",
        path.display()
    ))
}

pub(crate) fn latest_dir_with(root: &Path, prefix: &str, required: &[&str]) -> Option<PathBuf> {
    let base = root.join("benchmarks/results");
    let entries = fs::read_dir(base).ok()?;
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            let Some(name) = path.file_name() else {
                return false;
            };
            path.is_dir()
                && name.to_string_lossy().starts_with(prefix)
                && required.iter().all(|file| path.join(file).is_file())
        })
        .collect();
    dirs.sort();
    dirs.pop()
}

struct CalcArgs {
    root: PathBuf,
    replay: Option<PathBuf>,
    census: Option<PathBuf>,
    inputs: Vec<PathBuf>,
    out: Option<PathBuf>,
    assumptions: CalcAssumptions,
}

fn parse_three_f64(args: &[String], index: &mut usize, flag: &str) -> Result<[f64; 3], String> {
    let mut values = [0.0; 3];
    for (offset, slot) in values.iter_mut().enumerate() {
        let position = *index + 1 + offset;
        let raw = args
            .get(position)
            .ok_or_else(|| format!("{flag} requires three values (low base high)"))?;
        *slot = parse_finite(raw, flag)?;
    }
    *index += 3;
    Ok(values)
}

fn validate_assumptions(assumptions: &CalcAssumptions) -> Result<(), String> {
    let mut probe = ModelInput {
        wall_saved_s: 0.0,
        cpu_saved_s: 0.0,
        vcpu_hour_usd: 0.0,
        vcpus: 0.0,
        critical_path: 0.0,
    };
    for index in 0..3 {
        probe.vcpu_hour_usd = assumptions.vcpu_hour[index];
        probe.vcpus = assumptions.vcpus[index];
        probe.critical_path = assumptions.critical_path[index];
        validate_model_inputs(probe)?;
    }
    if !SIZE_CLASSES.contains(&assumptions.size.as_str()) {
        return Err(format!(
            "unknown --size {:?} (expected xs, s, or m)",
            assumptions.size
        ));
    }
    Ok(())
}

fn parse_calc_args(args: &[String]) -> Result<CalcArgs, String> {
    let mut root = std::env::current_dir().map_err(|error| format!("cwd: {error}"))?;
    let mut replay = None;
    let mut census = None;
    let mut inputs = Vec::new();
    let mut out = None;
    let mut assumptions = CalcAssumptions::default();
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
            "--replay" => {
                index += 1;
                replay = Some(PathBuf::from(
                    args.get(index)
                        .ok_or_else(|| "missing value for --replay".to_owned())?,
                ));
            }
            "--census" => {
                index += 1;
                census = Some(PathBuf::from(
                    args.get(index)
                        .ok_or_else(|| "missing value for --census".to_owned())?,
                ));
            }
            "--out" => {
                index += 1;
                out = Some(PathBuf::from(
                    args.get(index)
                        .ok_or_else(|| "missing value for --out".to_owned())?,
                ));
            }
            "--vcpu-hour" => {
                assumptions.vcpu_hour = parse_three_f64(args, &mut index, flag)?;
            }
            "--vcpus" => {
                assumptions.vcpus = parse_three_f64(args, &mut index, flag)?;
            }
            "--critical-path" => {
                assumptions.critical_path = parse_three_f64(args, &mut index, flag)?;
            }
            "--size" => {
                index += 1;
                assumptions.size = args
                    .get(index)
                    .cloned()
                    .ok_or_else(|| "missing value for --size".to_owned())?;
            }
            "--inputs" => {
                index += 1;
                while index < args.len() && !args[index].starts_with("--") {
                    inputs.push(PathBuf::from(&args[index]));
                    index += 1;
                }
                index = index.wrapping_sub(1);
            }
            other => return Err(format!("calc: unknown argument {other:?}")),
        }
        index += 1;
    }
    validate_assumptions(&assumptions)?;
    Ok(CalcArgs {
        root,
        replay,
        census,
        inputs,
        out,
        assumptions,
    })
}

fn write_table(path: &Path, headers: &[&str], rows: &[Vec<String>]) -> Result<(), String> {
    let header_fields: Vec<String> = headers.iter().map(|name| (*name).to_owned()).collect();
    fs::write(path, render_table(&header_fields, rows))
        .map_err(|error| format!("write {}: {error}", path.display()))
}

fn primary_dataset(dataset: &[Dataset]) -> Result<&Dataset, String> {
    dataset
        .iter()
        .find(|candidate| candidate.is_primary())
        .ok_or_else(|| "calc requires a primary host dataset".to_owned())
}

/// Entry point for `bench_suite calc`.
pub(crate) fn run_calc(args: &[String]) -> Result<(), String> {
    let parsed = parse_calc_args(args)?;
    let replay_dir = match parsed.replay {
        Some(dir) => dir,
        None => latest_dir_with(
            &parsed.root,
            "replay-",
            &["replay.tsv", "replay_per_task.tsv"],
        )
        .ok_or_else(|| {
            "no replay-* directory found; run just bench-suite-replay or pass --replay".to_owned()
        })?,
    };
    let census_dir = match parsed.census {
        Some(dir) => dir,
        None => latest_dir_with(
            &parsed.root,
            "census-",
            &[
                "census_funnel.tsv",
                "census_per_task.tsv",
                "census_templates.tsv",
            ],
        )
        .ok_or_else(|| {
            "no census-* directory found; run just bench-suite-census or pass --census".to_owned()
        })?,
    };
    let input_dirs = if parsed.inputs.is_empty() {
        default_result_dirs(&parsed.root)?
    } else {
        parsed.inputs
    };
    let datasets = load_datasets(&input_dirs)?;
    let dataset = primary_dataset(&datasets)?;
    let replay = parse_replay_table(&replay_dir.join("replay.tsv"))?;
    let census_share = read_census_snapshot_share(&census_dir)?;
    let census_share_text = fmt(census_share);
    let measured = compute_measured_rows(&dataset.results, dataset.run_id(), dataset.host_id())?;
    let modeled_rows = compute_modeled_rows(&replay, &parsed.assumptions, &census_share_text)?;
    let (modeled, sensitivity) = (modeled_rows.calc_rows, modeled_rows.sensitivity_rows);
    let mut calc_rows = measured;
    let measured_count = calc_rows.len();
    calc_rows.extend(modeled);
    let modeled_count = calc_rows.len() - measured_count;
    let out_dir = parsed.out.unwrap_or_else(|| {
        parsed
            .root
            .join("benchmarks/results")
            .join(format!("calc-{}", crate::runner::today_utc()))
    });
    fs::create_dir_all(&out_dir)
        .map_err(|error| format!("create {}: {error}", out_dir.display()))?;
    write_table(&out_dir.join("calc.tsv"), &CALC_COLUMNS, &calc_rows)?;
    write_table(
        &out_dir.join("calc_sensitivity.tsv"),
        &SENSITIVITY_COLUMNS,
        &sensitivity,
    )?;
    println!(
        "bench_suite calc: wrote {} (measured_rows={measured_count}, modeled_rows={modeled_count}, sensitivity_rows={}, replay={}, census={})",
        out_dir.display(),
        sensitivity.len(),
        replay_dir.display(),
        census_dir.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::SEGMENTS;

    fn close(left: f64, right: f64) -> bool {
        (left - right).abs() < 1e-9
    }

    fn cell(columns: &[&str], row: &[String], name: &str) -> String {
        let index = columns
            .iter()
            .position(|column| *column == name)
            .unwrap_or_else(|| panic!("missing column {name}"));
        row.get(index).cloned().unwrap_or_default()
    }

    fn replay_fixture(wall_serial: f64, cpu_serial: f64) -> ReplayPricing {
        let mut rows = Vec::new();
        for arm in PRICING_ARMS {
            for (size, factor) in [("low", 1.0), ("base", 1.0), ("high", 1.0)] {
                let wall = if arm == "pj_serial" {
                    wall_serial * factor / 1000.0
                } else {
                    wall_serial * 1.1 * factor / 1000.0
                };
                let cpu = if arm == "pj_serial" {
                    cpu_serial * factor / 1000.0
                } else {
                    cpu_serial * 1.2 * factor / 1000.0
                };
                rows.push(ReplayPricingRow {
                    arm: arm.to_owned(),
                    size_class: size.to_owned(),
                    mean_net_wall_saved_s: wall,
                    mean_net_cpu_saved_s: cpu,
                    mapped_coverage: Some(1.0),
                });
            }
        }
        ReplayPricing {
            rows,
            run_id: "run-1".to_owned(),
            host_id: "host-1".to_owned(),
            source_id: "swe-deepseek-v4-flash".to_owned(),
        }
    }

    #[test]
    fn hand_computed_model_formula() {
        let output = match compute_model(ModelInput {
            wall_saved_s: 12.0,
            cpu_saved_s: 4.0,
            vcpu_hour_usd: 0.05,
            vcpus: 4.0,
            critical_path: 0.5,
        }) {
            Ok(output) => output,
            Err(error) => panic!("model failed: {error}"),
        };
        assert!(close(output.wall_saved_s, 12.0));
        assert!(close(output.cpu_saved_s, 4.0));
        assert!(close(output.agent_wall_saved_s, 6.0));
        assert!(close(output.container_vcpu_saved_s, 24.0));
        assert!(close(output.container_usd, 24.0 * 0.05 / 3600.0));
        assert!(close(output.shared_cpu_usd, 4.0 * 0.05 / 3600.0));
        assert!(close(output.llm_cost_delta_usd, 0.0));
    }

    #[test]
    fn zero_and_negative_branches_and_critical_path_zero() {
        // Zero eligible savings stays zero.
        let zero = match compute_model(ModelInput {
            wall_saved_s: 0.0,
            cpu_saved_s: 0.0,
            vcpu_hour_usd: 0.05,
            vcpus: 4.0,
            critical_path: 0.5,
        }) {
            Ok(output) => output,
            Err(error) => panic!("model failed: {error}"),
        };
        assert!(
            zero.wall_saved_s == 0.0 && zero.container_usd == 0.0 && zero.shared_cpu_usd == 0.0
        );
        // Critical path 0 zeroes agent wall and container cost.
        let zero_cp = match compute_model(ModelInput {
            wall_saved_s: 12.0,
            cpu_saved_s: 4.0,
            vcpu_hour_usd: 0.05,
            vcpus: 4.0,
            critical_path: 0.0,
        }) {
            Ok(output) => output,
            Err(error) => panic!("model failed: {error}"),
        };
        assert!(zero_cp.agent_wall_saved_s == 0.0);
        assert!(zero_cp.container_vcpu_saved_s == 0.0);
        assert!(zero_cp.container_usd == 0.0);
        assert!(zero_cp.shared_cpu_usd > 0.0);
        // Negative CPU savings are allowed and produce negative shared CPU cost.
        let negative = match compute_model(ModelInput {
            wall_saved_s: -1.0,
            cpu_saved_s: -8.0,
            vcpu_hour_usd: 0.05,
            vcpus: 4.0,
            critical_path: 0.5,
        }) {
            Ok(output) => output,
            Err(error) => panic!("model failed: {error}"),
        };
        assert!(negative.wall_saved_s < 0.0);
        assert!(negative.shared_cpu_usd < 0.0);
        assert!(negative.container_usd < 0.0);
        // Non-finite input is rejected.
        assert!(
            compute_model(ModelInput {
                wall_saved_s: f64::NAN,
                cpu_saved_s: 1.0,
                vcpu_hour_usd: 0.05,
                vcpus: 4.0,
                critical_path: 0.5,
            })
            .is_err()
        );
        // Equal/zero wall and CPU baseline deltas stay finite.
        let equal = match compute_model(ModelInput {
            wall_saved_s: 0.0,
            cpu_saved_s: 0.0,
            vcpu_hour_usd: 0.0,
            vcpus: 0.0,
            critical_path: 0.0,
        }) {
            Ok(output) => output,
            Err(error) => panic!("model failed: {error}"),
        };
        assert!(equal.container_usd.is_finite() && equal.shared_cpu_usd.is_finite());
    }

    #[test]
    fn default_arm_is_rejected_in_pricing_inputs() {
        assert!(validate_pricing_arm("pj_serial").is_ok());
        assert!(validate_pricing_arm("pj_j4").is_ok());
        let error = validate_pricing_arm("pj_default");
        assert!(
            matches!(error, Err(message) if message.contains("pj_default") && message.contains("never priced"))
        );
        // Parsing a replay table with pj_default is rejected too.
        let dir = std::env::temp_dir().join(format!("pj-calc-reject-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let headers: Vec<String> = crate::replay::REPLAY_COLUMNS
            .iter()
            .map(|name| (*name).to_owned())
            .collect();
        let mut row = vec![String::new(); headers.len()];
        let set = |row: &mut Vec<String>, name: &str, value: &str| {
            let idx = headers.iter().position(|h| h == name).unwrap_or(0);
            row[idx] = value.to_owned();
        };
        set(&mut row, "run_id", "run-1");
        set(&mut row, "host_id", "host-1");
        set(&mut row, "source_id", "swe-deepseek-v4-flash");
        set(&mut row, "arm", "pj_default");
        set(&mut row, "size_class", "low");
        set(&mut row, "evidence_class", "modeled");
        set(&mut row, "outcome", "not_applicable");
        set(&mut row, "mean_net_wall_saved_s_per_task", "0.001");
        set(&mut row, "mean_net_cpu_saved_s_per_task", "0.001");
        let path = dir.join("replay.tsv");
        assert!(fs::write(&path, render_table(&headers, &[row])).is_ok());
        assert!(parse_replay_table(&path).is_err());
        // Observed evidence rows are rejected.
        let mut observed = vec![String::new(); headers.len()];
        let set2 = |row: &mut Vec<String>, name: &str, value: &str| {
            let idx = headers.iter().position(|h| h == name).unwrap_or(0);
            row[idx] = value.to_owned();
        };
        set2(&mut observed, "run_id", "run-1");
        set2(&mut observed, "host_id", "host-1");
        set2(&mut observed, "source_id", "src");
        set2(&mut observed, "arm", "pj_serial");
        set2(&mut observed, "size_class", "low");
        set2(&mut observed, "evidence_class", "observed");
        set2(&mut observed, "outcome", "not_applicable");
        set2(&mut observed, "mean_net_wall_saved_s_per_task", "0.001");
        set2(&mut observed, "mean_net_cpu_saved_s_per_task", "0.001");
        let path2 = dir.join("observed.tsv");
        assert!(fs::write(&path2, render_table(&headers, &[observed])).is_ok());
        assert!(parse_replay_table(&path2).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn modeled_rows_and_sensitivity_are_consistent() {
        let replay = replay_fixture(10.0, 4.0);
        let assumptions = CalcAssumptions::default();
        let ModeledRows {
            calc_rows,
            sensitivity_rows,
        } = match compute_modeled_rows(&replay, &assumptions, "0.000000") {
            Ok(rows) => rows,
            Err(error) => panic!("modeled rows failed: {error}"),
        };
        assert_eq!(calc_rows.len(), 7 * 3 * 2);
        assert_eq!(sensitivity_rows.len(), 4 * 2 * 2);
        let base_serial = calc_rows
            .iter()
            .find(|row| {
                cell(&CALC_COLUMNS, row, "arm") == "pj_serial"
                    && cell(&CALC_COLUMNS, row, "scenario_id") == "base"
                    && cell(&CALC_COLUMNS, row, "metric") == "container_usd"
            })
            .unwrap_or_else(|| panic!("missing base container row"));
        // wall_saved_s = 10 ms/task*? replay fixture mean wall = 10.0/1000 s per task -> 10 s per 1000 tasks.
        // base: 10 s * 0.5 * 4 * 0.05 / 3600 = 1 / 3600 = 0.00027778
        assert_eq!(cell(&CALC_COLUMNS, base_serial, "value"), "0.000278");
        assert_eq!(
            cell(&CALC_COLUMNS, base_serial, "evidence_class"),
            "modeled"
        );
        assert_eq!(
            cell(&CALC_COLUMNS, base_serial, "per_basis"),
            "per_1000_coding_tasks"
        );
        let llm = calc_rows
            .iter()
            .filter(|row| cell(&CALC_COLUMNS, row, "metric") == "llm_cost_delta_usd")
            .all(|row| {
                cell(&CALC_COLUMNS, row, "value") == "0.000000"
                    && cell(&CALC_COLUMNS, row, "notes").contains("no token-cost savings claimed")
            });
        assert!(llm);
        // Base values in sensitivity match base scenario container_usd.
        let sensitivity = sensitivity_rows
            .iter()
            .find(|row| {
                cell(&SENSITIVITY_COLUMNS, row, "arm") == "pj_serial"
                    && cell(&SENSITIVITY_COLUMNS, row, "lever") == "vcpu_hour_usd"
                    && cell(&SENSITIVITY_COLUMNS, row, "metric") == "container_usd"
            })
            .unwrap_or_else(|| panic!("missing sensitivity row"));
        assert_eq!(
            cell(&SENSITIVITY_COLUMNS, sensitivity, "base_value"),
            "0.000278"
        );
        assert_eq!(
            cell(&SENSITIVITY_COLUMNS, sensitivity, "low_input"),
            "0.020000"
        );
        assert_eq!(
            cell(&SENSITIVITY_COLUMNS, sensitivity, "high_input"),
            "0.100000"
        );
        // Low scenario uses vcpu_hour=0.02, vcpus=2, critical_path=0.25:
        // 10 s * 0.25 * 2 * 0.02 / 3600 = 0.1/3600 = 0.0000278
        let low_serial = calc_rows
            .iter()
            .find(|row| {
                cell(&CALC_COLUMNS, row, "arm") == "pj_serial"
                    && cell(&CALC_COLUMNS, row, "scenario_id") == "low"
                    && cell(&CALC_COLUMNS, row, "metric") == "container_usd"
            })
            .unwrap_or_else(|| panic!("missing low row"));
        assert_eq!(cell(&CALC_COLUMNS, low_serial, "value"), "0.000028");
        // Shared CPU cost is positive for positive CPU savings and can be negative.
        assert!(
            calc_rows
                .iter()
                .any(|row| cell(&CALC_COLUMNS, row, "metric") == "shared_cpu_usd"
                    && cell(&CALC_COLUMNS, row, "value").starts_with('0'))
        );
        let zero_replay = replay_fixture(0.0, 0.0);
        let zero_rows = match compute_modeled_rows(&zero_replay, &assumptions, "0.000000") {
            Ok(rows) => rows.calc_rows,
            Err(error) => panic!("zero rows failed: {error}"),
        };
        assert!(zero_rows.iter().all(|row| {
            let metric = cell(&CALC_COLUMNS, row, "metric");
            metric == "wall_saved_s"
                || metric == "cpu_saved_s"
                || cell(&CALC_COLUMNS, row, "value") == "0.000000"
        }));
        // Critical path 0 in base assumption zeroes container USD in base scenario.
        let mut zero_cp = assumptions.clone();
        zero_cp.critical_path = [0.0, 0.0, 0.0];
        let cp_rows = match compute_modeled_rows(&replay, &zero_cp, "0.000000") {
            Ok(rows) => rows.calc_rows,
            Err(error) => panic!("cp rows failed: {error}"),
        };
        assert!(cp_rows.iter().all(|row| {
            if cell(&CALC_COLUMNS, row, "metric") == "container_usd" {
                cell(&CALC_COLUMNS, row, "value") == "0.000000"
            } else {
                true
            }
        }));
        // Size lever changes wall savings (fixture currently flat factors 1.0, so test sensitivity rows exist and low/base/high inputs).
        let size_row = sensitivity_rows
            .iter()
            .find(|row| {
                cell(&SENSITIVITY_COLUMNS, row, "lever") == "size_class"
                    && cell(&SENSITIVITY_COLUMNS, row, "metric") == "wall_saved_s"
            })
            .unwrap_or_else(|| panic!("missing size sensitivity"));
        assert_eq!(cell(&SENSITIVITY_COLUMNS, size_row, "low_input"), "xs");
        assert_eq!(cell(&SENSITIVITY_COLUMNS, size_row, "base_input"), "s");
        assert_eq!(cell(&SENSITIVITY_COLUMNS, size_row, "high_input"), "m");
    }

    #[test]
    fn measured_rows_aggregate_medians_and_ignore_default_arm() {
        let make = |case: &str, segment: &str, size: &str, arm: &str, delta: f64| ResultRow {
            schema_version: 1,
            run_id: "run-1".to_owned(),
            host_id: "host-1".to_owned(),
            case_id: case.to_owned(),
            case_label: case.to_owned(),
            segment: segment.to_owned(),
            corpus_id: "corpus".to_owned(),
            slice_id: size.to_owned(),
            slice_bytes: 100,
            slice_sha256: "abc".to_owned(),
            jit_cache_mode: "none".to_owned(),
            arm: arm.to_owned(),
            jobs: 1,
            case_class: "headline".to_owned(),
            status: "ok".to_owned(),
            skip_reason: String::new(),
            n_runs: 7,
            shell_wall_ms_median: Some(10.0),
            wall_ms_median: Some(10.0 - delta),
            wall_ms_mad: Some(0.1),
            wall_ratio_median: Some(1.1),
            wall_ratio_ci_low: Some(1.05),
            wall_ratio_ci_high: Some(1.2),
            shell_cpu_ms_median: Some(8.0),
            cpu_ms_median: Some(8.0 - delta),
            cpu_ms_mad: Some(0.1),
            cpu_ratio_median: Some(1.1),
            cpu_ratio_ci_low: Some(1.05),
            cpu_ratio_ci_high: Some(1.2),
            cpu_delta_ms_median: Some(delta),
            cpu_delta_ci_low: Some(delta - 0.1),
            cpu_delta_ci_high: Some(delta + 0.1),
            output_bytes: Some(1),
            exit_code: Some(0),
            parity_ok: 1,
            evidence_class: "measured".to_owned(),
            outcome: "faster".to_owned(),
            headline_eligible: 1,
            exclusion_reason: String::new(),
            flags: String::new(),
            load_before: Some(0.1),
            load_after: Some(0.1),
            noisy: 0,
            plan_tier: "Tier 1".to_owned(),
            plan_parallel: "enabled".to_owned(),
            plan_serial_reason: String::new(),
            plan_opaque: Some(0),
            plan_boundaries: Some(0),
            plan_raw: String::new(),
            notes: String::new(),
        };
        let rows = vec![
            make("case-a", "search_extraction", "s", "pj_serial", 4.0),
            make("case-b", "search_extraction", "s", "pj_serial", 8.0),
            make("case-c", "search_extraction", "s", "pj_j4", 6.0),
            // pj_default rows are present in normal results but never priced.
            make("case-a", "search_extraction", "s", "pj_default", 99.0),
            // Non-headline and skipped rows are ignored.
            {
                let mut row = make("case-d", "search_extraction", "s", "pj_serial", 100.0);
                row.case_class = "fallback".to_owned();
                row
            },
        ];
        let calc = match compute_measured_rows(&rows, "run-1", "host-1") {
            Ok(rows) => rows,
            Err(error) => panic!("measured rows failed: {error}"),
        };
        assert_eq!(calc.len(), 4);
        assert!(
            calc.iter()
                .all(|row| cell(&CALC_COLUMNS, row, "arm") != "pj_default")
        );
        assert!(
            calc.iter()
                .all(|row| cell(&CALC_COLUMNS, row, "evidence_class") == "measured")
        );
        assert!(
            calc.iter()
                .all(|row| cell(&CALC_COLUMNS, row, "per_basis") == "per_1000_eligible_calls")
        );
        let wall = calc
            .iter()
            .find(|row| {
                cell(&CALC_COLUMNS, row, "arm") == "pj_serial"
                    && cell(&CALC_COLUMNS, row, "metric") == "wall_saved_s"
            })
            .unwrap_or_else(|| panic!("missing measured wall row"));
        // Median of 4 and 8 is 6.
        assert_eq!(cell(&CALC_COLUMNS, wall, "value"), "6.000000");
        assert_eq!(cell(&CALC_COLUMNS, wall, "scope"), "search_extraction");
        assert_eq!(cell(&CALC_COLUMNS, wall, "size_class"), "s");
        assert_eq!(cell(&CALC_COLUMNS, wall, "unit"), "s");
    }

    #[test]
    fn segment_and_size_helpers_validate() {
        for segment in SEGMENTS {
            assert!(!segment.is_empty());
        }
        assert_eq!(size_to_replay_scenario("xs"), Ok("low"));
        assert_eq!(size_to_replay_scenario("s"), Ok("base"));
        assert_eq!(size_to_replay_scenario("m"), Ok("high"));
        assert!(size_to_replay_scenario("l").is_err());
        assert_eq!(scenario_size("low", "s"), Ok("xs".to_owned()));
        assert_eq!(scenario_size("base", "s"), Ok("s".to_owned()));
        assert_eq!(scenario_size("high", "s"), Ok("m".to_owned()));
    }
}
