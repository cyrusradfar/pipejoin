//! Static coding-command routing census from pinned `NL2Bash` and `SWE-bench`
//! trajectory snapshots.
//!
//! Classification runs in-process through `pipejoin_ops::build_pipeline` +
//! `CommandRegistry` + `pipejoin_ir::RowStatus` (no execution, no file reads by
//! the classifier). Raw commands and trajectory files stay under `target/`;
//! only aggregate funnel, template, and per-task TSVs are written.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use pipejoin_ir::RowStatus;
use pipejoin_ops::{CommandRegistry, build_pipeline};

use crate::common;
use crate::constants::DEFAULT_PATH;
use crate::slices;
use crate::tsv::render_table;

/// Pinned jq 1.7.1 filter for trajectory command extraction.
///
/// Each executed bash tool call is emitted once as a `@tsv`-escaped
/// `[instance_id, command]` row. Tool results and non-bash tool calls are
/// ignored; malformed argument JSON is skipped.
pub(crate) const TRAJECTORY_JQ_FILTER: &str = r#". as $root
| .messages[]
| select(.role == "assistant")
| .tool_calls[]?
| select(.function.name == "bash")
| .function.arguments
| (fromjson? | .command // empty)
| select(type == "string" and length > 0)
| [$root.instance_id, .]
| @tsv"#;

const REQUIRED_JQ_VERSION: &str = "1.7.1";
const WILSON_Z: f64 = 1.96;
const TEMPLATE_TOP_N: usize = 20;
const LIVE_AB_STOP_THRESHOLD: f64 = 0.02;
const NL2BASH_SOURCE: &str = "nl2bash";
pub(crate) const SNAPSHOT_SOURCE: &str = "swe-deepseek-v4-flash";
const NL2BASH_REVISION: &str = "commit=10963c9f418e9726944ec0b67ab4bf2926c5180d";
const SNAPSHOT_REVISION: &str = "commit=6c0056f70c0bc895c2b1b7ee4322942bc6e89fe0";

/// Funnel raw table columns.
pub(crate) const FUNNEL_COLUMNS: [&str; 14] = [
    "source_id",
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

/// Template raw table columns.
pub(crate) const TEMPLATE_COLUMNS: [&str; 8] = [
    "source_id",
    "category",
    "rank",
    "template_id",
    "template_label",
    "count",
    "share_of_commands",
    "share_of_pipelines",
];

/// Per-task raw table columns.
pub(crate) const PER_TASK_COLUMNS: [&str; 10] = [
    "source_id",
    "task_id",
    "instance_id",
    "mode",
    "command_count",
    "single_pipeline_count",
    "static_eligible_count",
    "compound_or_unparsed_count",
    "single_stage_count",
    "pipeline_ineligible_count",
];

/// Classification categories from design §3.3 / §5.9.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum CommandClass {
    CompoundOrUnparsed,
    SingleStage,
    PipelineIneligible,
    PipelineStaticEligible,
}

/// Classify one command in-process with the real parser and adapters.
pub(crate) fn classify_command(pipeline: &str, registry: &CommandRegistry) -> CommandClass {
    let ir = build_pipeline(pipeline, registry);
    if ir.is_whole_fallback() || ir.rows.is_empty() {
        return CommandClass::CompoundOrUnparsed;
    }
    if ir.rows.len() < 2 {
        return CommandClass::SingleStage;
    }
    let all_supported = ir
        .rows
        .iter()
        .all(|row| matches!(row.status, RowStatus::Supported | RowStatus::Source));
    if all_supported {
        CommandClass::PipelineStaticEligible
    } else {
        CommandClass::PipelineIneligible
    }
}

fn normalize_tokens(words: &[String]) -> String {
    let Some((first, rest)) = words.split_first() else {
        return "<empty>".to_owned();
    };
    let mut parts = Vec::with_capacity(1 + rest.len());
    parts.push(first.clone());
    for word in rest {
        if word.starts_with('-') && word.len() > 1 {
            parts.push(word.clone());
        } else {
            parts.push("<arg>".to_owned());
        }
    }
    parts.join(" ")
}

fn find_operator(rest: &str) -> Option<(usize, &'static str)> {
    ["&&", "||", ";", "|"]
        .iter()
        .filter_map(|operator| rest.find(operator).map(|index| (index, *operator)))
        .min_by_key(|(index, _)| *index)
}

fn normalize_unparsed(raw: &str) -> String {
    let line = raw.lines().next().unwrap_or("").trim();
    if line.is_empty() {
        return "unparsed".to_owned();
    }
    let mut parts: Vec<String> = Vec::new();
    let mut rest = line;
    loop {
        let (segment, next) = match find_operator(rest) {
            Some((index, operator)) => (
                &rest[..index],
                Some((operator, &rest[index + operator.len()..])),
            ),
            None => (rest, None),
        };
        let tokens: Vec<String> = segment.split_whitespace().map(str::to_owned).collect();
        if !tokens.is_empty() {
            parts.push(normalize_tokens(&tokens));
        }
        match next {
            Some((operator, remainder)) => {
                parts.push(operator.to_owned());
                rest = remainder;
            }
            None => break,
        }
    }
    if parts.is_empty() {
        "unparsed".to_owned()
    } else {
        format!("unparsed: {}", parts.join(" "))
    }
}

/// Normalize a command to a template: command sequence + flag shape with
/// arguments replaced by `<arg>`.
pub(crate) fn normalize_template(command: &str) -> String {
    match pipejoin_syntax::lex(command) {
        pipejoin_syntax::LexOutcome::Empty => "<empty>".to_owned(),
        pipejoin_syntax::LexOutcome::Parsed(stages) => stages
            .iter()
            .map(|stage| normalize_tokens(&stage.words))
            .collect::<Vec<_>>()
            .join(" | "),
        pipejoin_syntax::LexOutcome::WholeFallback => normalize_unparsed(command),
    }
}

/// Deterministic template identifier from the normalized label.
pub(crate) fn template_id(label: &str) -> String {
    let digest = common::sha256_hex(label.as_bytes());
    format!("tpl_{}", &digest[..12])
}

/// Wilson 95% binomial interval (z = 1.96). Returns `None` when `total == 0`.
pub(crate) fn wilson_interval(successes: u64, total: u64) -> Option<(f64, f64)> {
    if total == 0 || successes > total {
        return None;
    }
    let count = f64::from(u32::try_from(total).unwrap_or(u32::MAX));
    let hits = f64::from(u32::try_from(successes).unwrap_or(u32::MAX));
    let proportion = hits / count;
    let z2 = WILSON_Z * WILSON_Z;
    let denominator = 1.0 + z2 / count;
    let center = (proportion + z2 / (2.0 * count)) / denominator;
    let margin = WILSON_Z
        * (proportion * (1.0 - proportion) / count + z2 / (4.0 * count * count)).sqrt()
        / denominator;
    Some(((center - margin).max(0.0), (center + margin).min(1.0)))
}

/// Decode jq `@tsv` escapes (`\t`, `\n`, `\r`, `\\`).
pub(crate) fn decode_tsv_field(raw: &str) -> Result<String, String> {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        let Some(next) = chars.next() else {
            return Err("dangling escape in jq @tsv output".to_owned());
        };
        match next {
            't' => out.push('\t'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            '\\' => out.push('\\'),
            other => out.push(other),
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TrajectoryCommand {
    pub instance_id: String,
    pub command: String,
}

fn resolve_tool(name: &str, path_env: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    for dir in path_env.split(':').filter(|entry| !entry.is_empty()) {
        let candidate = Path::new(dir).join(name);
        let Ok(metadata) = fs::metadata(&candidate) else {
            continue;
        };
        if metadata.is_file() && metadata.permissions().mode() & 0o111 != 0 {
            return Some(candidate);
        }
    }
    None
}

fn command_text(program: &Path, args: &[&str]) -> Result<String, String> {
    let mut command = common::sanitized_command(program);
    command.args(args).stdin(Stdio::null());
    let output = command
        .output()
        .map_err(|error| format!("spawn {}: {error}", program.display()))?;
    if !output.status.success() {
        return Err(format!(
            "{} failed: {}",
            program.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub(crate) fn resolve_jq(path_env: &str) -> Result<PathBuf, String> {
    let jq = resolve_tool("jq", path_env)
        .ok_or_else(|| format!("jq not found in pinned PATH {path_env:?}"))?;
    let version = command_text(&jq, &["--version"])?;
    if !version.trim().contains(REQUIRED_JQ_VERSION) {
        return Err(format!(
            "census requires jq {REQUIRED_JQ_VERSION}, found {:?}",
            version.trim()
        ));
    }
    Ok(jq)
}

/// Parse pinned jq `@tsv` output into trajectory commands.
pub(crate) fn parse_jq_output(stdout: &str) -> Result<Vec<TrajectoryCommand>, String> {
    let mut commands = Vec::new();
    for line in stdout.lines().filter(|line| !line.is_empty()) {
        let Some((instance_raw, command_raw)) = line.split_once('\t') else {
            return Err(format!("malformed jq @tsv row: {line:?}"));
        };
        commands.push(TrajectoryCommand {
            instance_id: decode_tsv_field(instance_raw)?,
            command: decode_tsv_field(command_raw)?,
        });
    }
    Ok(commands)
}

/// Extract executed bash commands from one trajectory via the pinned jq filter.
pub(crate) fn extract_trajectory_commands(
    jq: &Path,
    trajectory: &Path,
) -> Result<Vec<TrajectoryCommand>, String> {
    let path = trajectory.to_string_lossy().into_owned();
    let stdout = command_text(jq, &["-r", TRAJECTORY_JQ_FILTER, &path])
        .map_err(|error| format!("extract {}: {error}", trajectory.display()))?;
    parse_jq_output(&stdout)
}

pub(crate) fn verify_sample_file(
    path: &Path,
    expected_bytes: u64,
    expected_sha: &str,
    label: &str,
) -> Result<(), String> {
    if !path.is_file() {
        return Err(format!(
            "{label} missing: {} (run just bench-suite-fetch)",
            path.display()
        ));
    }
    let actual_bytes = fs::metadata(path)
        .map_err(|error| format!("stat {}: {error}", path.display()))?
        .len();
    if actual_bytes != expected_bytes {
        return Err(format!(
            "{label} byte mismatch: expected {expected_bytes} got {actual_bytes}"
        ));
    }
    let actual_sha = common::sha256_file_hex(path)?;
    if !actual_sha.eq_ignore_ascii_case(expected_sha) {
        return Err(format!(
            "{label} checksum mismatch: expected {expected_sha} got {actual_sha}"
        ));
    }
    Ok(())
}

/// One verified trajectory file from the pinned sample manifest.
#[derive(Debug, Clone)]
pub(crate) struct TrajectoryFile {
    pub relative_path: String,
    pub path: PathBuf,
    pub mode: String,
    pub instance_stem: String,
}

fn parse_mode_and_stem(relative: &str) -> Result<(String, String), String> {
    let mut parts = relative.split('/');
    if parts.next() != Some("data") {
        return Err(format!("unexpected trajectory path {relative:?}"));
    }
    let mode = parts
        .next()
        .ok_or_else(|| format!("trajectory path missing mode: {relative:?}"))?;
    let file = parts
        .next()
        .ok_or_else(|| format!("trajectory path missing file: {relative:?}"))?;
    if parts.next().is_some() {
        return Err(format!("unexpected nested trajectory path {relative:?}"));
    }
    let stem = file
        .strip_suffix(".traj.json")
        .ok_or_else(|| format!("trajectory file must end in .traj.json: {relative:?}"))?;
    Ok((mode.to_owned(), stem.to_owned()))
}

/// Load and verify the trajectory manifest and every listed trajectory file.
pub(crate) fn load_trajectory_files(
    manifest_path: &Path,
    files_root: &Path,
) -> Result<Vec<TrajectoryFile>, String> {
    let text = fs::read_to_string(manifest_path).map_err(|error| {
        format!(
            "read trajectory manifest {}: {error}",
            manifest_path.display()
        )
    })?;
    let mut files = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 3 {
            return Err(format!("malformed trajectory manifest row: {line:?}"));
        }
        let relative = fields[0];
        let expected_sha = fields[1];
        let expected_bytes = fields[2]
            .parse::<u64>()
            .map_err(|error| format!("trajectory bytes {fields:?}: {error}"))?;
        let (mode, instance_stem) = parse_mode_and_stem(relative)?;
        let path = files_root.join(relative);
        verify_sample_file(
            &path,
            expected_bytes,
            expected_sha,
            &format!("trajectory {relative}"),
        )?;
        files.push(TrajectoryFile {
            relative_path: relative.to_owned(),
            path,
            mode,
            instance_stem,
        });
    }
    if files.is_empty() {
        return Err(format!(
            "trajectory manifest is empty: {}",
            manifest_path.display()
        ));
    }
    files.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
    Ok(files)
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ClassCounts {
    pub total: u64,
    pub single_stage: u64,
    pub pipeline_ineligible: u64,
    pub static_eligible: u64,
    pub compound_or_unparsed: u64,
}

impl ClassCounts {
    /// Record one classified command.
    pub(crate) fn record(&mut self, class: CommandClass) {
        self.total += 1;
        match class {
            CommandClass::CompoundOrUnparsed => self.compound_or_unparsed += 1,
            CommandClass::SingleStage => self.single_stage += 1,
            CommandClass::PipelineIneligible => self.pipeline_ineligible += 1,
            CommandClass::PipelineStaticEligible => self.static_eligible += 1,
        }
    }

    /// Simple parsed pipelines with at least two stage rows.
    pub(crate) fn single_pipeline(&self) -> u64 {
        self.pipeline_ineligible + self.static_eligible
    }
}

#[derive(Debug, Clone, Default)]
struct TemplateAccumulator {
    total: u64,
    eligible: u64,
}

#[derive(Debug, Clone)]
struct TemplateRow {
    source_id: String,
    category: String,
    rank: usize,
    template_id: String,
    template_label: String,
    count: u64,
    share_of_commands: Option<f64>,
    share_of_pipelines: Option<f64>,
}

fn format_option(value: Option<f64>) -> String {
    value.map_or_else(String::new, |inner| format!("{inner:.6}"))
}

fn share(numerator: u64, denominator: u64) -> Option<f64> {
    if denominator == 0 {
        return None;
    }
    let top = f64::from(u32::try_from(numerator).unwrap_or(u32::MAX));
    let bottom = f64::from(u32::try_from(denominator).unwrap_or(u32::MAX));
    Some(top / bottom)
}

fn build_template_rows(
    source_id: &str,
    templates: &BTreeMap<String, TemplateAccumulator>,
    counts: &ClassCounts,
) -> Vec<TemplateRow> {
    let parsed = counts.total - counts.compound_or_unparsed;
    let mut eligible_rows: Vec<(u64, String)> = Vec::new();
    let mut ineligible_rows: Vec<(u64, String)> = Vec::new();
    for (label, accumulator) in templates {
        if accumulator.eligible == accumulator.total && accumulator.total > 0 {
            eligible_rows.push((accumulator.total, label.clone()));
        } else {
            ineligible_rows.push((accumulator.total, label.clone()));
        }
    }
    let sort_rows = |rows: &mut Vec<(u64, String)>| {
        rows.sort_by(|left, right| right.0.cmp(&left.0).then_with(|| left.1.cmp(&right.1)));
    };
    sort_rows(&mut eligible_rows);
    sort_rows(&mut ineligible_rows);
    let mut out = Vec::new();
    for (category, rows) in [("eligible", eligible_rows), ("ineligible", ineligible_rows)] {
        for (index, (count, label)) in rows.into_iter().take(TEMPLATE_TOP_N).enumerate() {
            out.push(TemplateRow {
                source_id: source_id.to_owned(),
                category: category.to_owned(),
                rank: index + 1,
                template_id: template_id(&label),
                template_label: label,
                count,
                share_of_commands: share(count, counts.total),
                share_of_pipelines: share(count, parsed),
            });
        }
    }
    out
}

#[derive(Debug, Clone)]
struct FunnelRow {
    source_id: String,
    lane: String,
    stage_order: usize,
    stage_id: String,
    stage_label: String,
    numerator: u64,
    denominator: u64,
    proportion: Option<f64>,
    ci_low: Option<f64>,
    ci_high: Option<f64>,
    ci_method: String,
    n_tasks: String,
    evidence_class: String,
    notes: String,
}

fn build_funnel_rows(
    source_id: &str,
    counts: &ClassCounts,
    n_tasks: Option<u64>,
    snapshot: bool,
    notes: &str,
) -> Vec<FunnelRow> {
    let stages = [
        ("all_extracted", "All extracted commands", counts.total),
        (
            "single_pipeline",
            "Single-pipeline shape (simple pipeline, >= 2 stage rows)",
            counts.single_pipeline(),
        ),
        (
            "pipeline_static_eligible",
            "Statically eligible (all rows Supported/Source)",
            counts.static_eligible,
        ),
    ];
    let ci_method = if snapshot {
        "wilson_binomial"
    } else {
        "descriptive"
    };
    stages
        .iter()
        .enumerate()
        .map(|(index, (stage_id, stage_label, numerator))| {
            let proportion = share(*numerator, counts.total);
            let (ci_low, ci_high) = if snapshot {
                wilson_interval(*numerator, counts.total)
                    .map_or((None, None), |(lo, hi)| (Some(lo), Some(hi)))
            } else {
                (None, None)
            };
            FunnelRow {
                source_id: source_id.to_owned(),
                lane: "census".to_owned(),
                stage_order: index + 1,
                stage_id: (*stage_id).to_owned(),
                stage_label: (*stage_label).to_owned(),
                numerator: *numerator,
                denominator: counts.total,
                proportion,
                ci_low,
                ci_high,
                ci_method: ci_method.to_owned(),
                n_tasks: n_tasks.map_or_else(String::new, |value| value.to_string()),
                evidence_class: "measured".to_owned(),
                notes: notes.to_owned(),
            }
        })
        .collect()
}

fn analyze_commands(
    commands: &[String],
    registry: &CommandRegistry,
    source_id: &str,
) -> (ClassCounts, Vec<TemplateRow>) {
    let mut counts = ClassCounts::default();
    let mut templates: BTreeMap<String, TemplateAccumulator> = BTreeMap::new();
    for command in commands {
        let class = classify_command(command, registry);
        counts.record(class);
        let label = normalize_template(command);
        let accumulator = templates.entry(label).or_default();
        accumulator.total += 1;
        if class == CommandClass::PipelineStaticEligible {
            accumulator.eligible += 1;
        }
    }
    let rows = build_template_rows(source_id, &templates, &counts);
    (counts, rows)
}

fn median_count(values: &[u64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let middle = sorted.len() / 2;
    let raw = if sorted.len() % 2 == 1 {
        sorted[middle]
    } else {
        sorted[middle - 1] + sorted[middle]
    };
    let divisor = if sorted.len() % 2 == 1 { 1 } else { 2 };
    f64::from(u32::try_from(raw / divisor).unwrap_or(u32::MAX))
        + f64::from(u32::try_from(raw % divisor).unwrap_or(u32::MAX)) / 2.0
}

fn funnel_row_fields(row: &FunnelRow) -> Vec<String> {
    vec![
        row.source_id.clone(),
        row.lane.clone(),
        row.stage_order.to_string(),
        row.stage_id.clone(),
        row.stage_label.clone(),
        row.numerator.to_string(),
        row.denominator.to_string(),
        format_option(row.proportion),
        format_option(row.ci_low),
        format_option(row.ci_high),
        row.ci_method.clone(),
        row.n_tasks.clone(),
        row.evidence_class.clone(),
        row.notes.clone(),
    ]
}

fn template_row_fields(row: &TemplateRow) -> Vec<String> {
    vec![
        row.source_id.clone(),
        row.category.clone(),
        row.rank.to_string(),
        row.template_id.clone(),
        row.template_label.clone(),
        row.count.to_string(),
        format_option(row.share_of_commands),
        format_option(row.share_of_pipelines),
    ]
}

fn write_table(path: &Path, headers: &[&str], rows: &[Vec<String>]) -> Result<(), String> {
    let header_fields: Vec<String> = headers.iter().map(|name| (*name).to_owned()).collect();
    let text = render_table(&header_fields, rows);
    fs::write(path, text).map_err(|error| format!("write {}: {error}", path.display()))
}

fn load_nl2bash_commands(sample_path: &Path) -> Result<Vec<String>, String> {
    let text = fs::read_to_string(sample_path)
        .map_err(|error| format!("read {}: {error}", sample_path.display()))?;
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect())
}

fn corpora_dir(root: &Path) -> PathBuf {
    std::env::var("PJ_SUITE_CORPORA_DIR")
        .map_or_else(|_| root.join("target/bench-suite/corpora"), PathBuf::from)
}

fn pinned_expectation(
    expectations: &BTreeMap<String, (u64, String)>,
    id: &str,
) -> Result<(u64, String), String> {
    expectations
        .get(id)
        .cloned()
        .ok_or_else(|| format!("corpora.tsv is missing pinned entry {id}"))
}

fn parse_census_args(args: &[String]) -> Result<(PathBuf, Option<PathBuf>), String> {
    let mut root = std::env::current_dir().map_err(|error| format!("cwd: {error}"))?;
    let mut out = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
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
            other => return Err(format!("census: unknown argument {other:?}")),
        }
        index += 1;
    }
    Ok((root, out))
}

/// Entry point for `bench_suite census`.
pub(crate) fn run_census(args: &[String]) -> Result<(), String> {
    let (root, out_arg) = parse_census_args(args)?;
    let path_env = std::env::var("PJ_SUITE_PATH").unwrap_or_else(|_| DEFAULT_PATH.to_owned());
    let jq = resolve_jq(&path_env)?;
    let expectations = slices::load_corpus_expectations(&root)?;
    let corpora = corpora_dir(&root);

    let (nl2bash_bytes, nl2bash_sha) = pinned_expectation(&expectations, NL2BASH_SOURCE)?;
    let nl2bash_sample = slices::corpus_sample_path(&corpora, NL2BASH_SOURCE);
    verify_sample_file(
        &nl2bash_sample,
        nl2bash_bytes,
        &nl2bash_sha,
        "nl2bash sample",
    )?;
    let (swe_bytes, swe_sha) = pinned_expectation(&expectations, SNAPSHOT_SOURCE)?;
    let swe_sample = slices::corpus_sample_path(&corpora, SNAPSHOT_SOURCE);
    verify_sample_file(&swe_sample, swe_bytes, &swe_sha, "swe trajectory manifest")?;
    let swe_files_root = corpora.join(SNAPSHOT_SOURCE).join("files");
    let trajectory_files = load_trajectory_files(&swe_sample, &swe_files_root)?;

    let registry = CommandRegistry::new();
    let nl2bash_commands = load_nl2bash_commands(&nl2bash_sample)?;
    let (nl2bash_counts, nl2bash_templates) =
        analyze_commands(&nl2bash_commands, &registry, NL2BASH_SOURCE);

    let mut snapshot_counts = ClassCounts::default();
    let mut snapshot_templates: BTreeMap<String, TemplateAccumulator> = BTreeMap::new();
    let mut per_task_rows: Vec<Vec<String>> = Vec::new();
    let mut eligible_per_task: Vec<u64> = Vec::new();
    for file in &trajectory_files {
        let commands = extract_trajectory_commands(&jq, &file.path)?;
        for command in &commands {
            if command.instance_id != file.instance_stem {
                return Err(format!(
                    "trajectory {} instance_id {:?} does not match file stem {:?}",
                    file.relative_path, command.instance_id, file.instance_stem
                ));
            }
        }
        let texts: Vec<String> = commands.iter().map(|item| item.command.clone()).collect();
        let (counts, _) = analyze_commands(&texts, &registry, SNAPSHOT_SOURCE);
        snapshot_counts.total += counts.total;
        snapshot_counts.single_stage += counts.single_stage;
        snapshot_counts.pipeline_ineligible += counts.pipeline_ineligible;
        snapshot_counts.static_eligible += counts.static_eligible;
        snapshot_counts.compound_or_unparsed += counts.compound_or_unparsed;
        for command in &texts {
            let class = classify_command(command, &registry);
            let label = normalize_template(command);
            let accumulator = snapshot_templates.entry(label).or_default();
            accumulator.total += 1;
            if class == CommandClass::PipelineStaticEligible {
                accumulator.eligible += 1;
            }
        }
        eligible_per_task.push(counts.static_eligible);
        per_task_rows.push(vec![
            SNAPSHOT_SOURCE.to_owned(),
            format!("{}/{}", file.mode, file.instance_stem),
            file.instance_stem.clone(),
            file.mode.clone(),
            counts.total.to_string(),
            counts.single_pipeline().to_string(),
            counts.static_eligible.to_string(),
            counts.compound_or_unparsed.to_string(),
            counts.single_stage.to_string(),
            counts.pipeline_ineligible.to_string(),
        ]);
    }
    per_task_rows.sort_by(|left, right| left[1].cmp(&right[1]));
    let snapshot_template_rows =
        build_template_rows(SNAPSHOT_SOURCE, &snapshot_templates, &snapshot_counts);

    let nl2bash_notes = format!(
        "descriptive full-corpus proportions (no CI); {NL2BASH_REVISION}; sample sha256 {nl2bash_sha}; LC_ALL=C is required (non-C locale falls back; listed as an assumption, not a count stage)"
    );
    let eligible_share = share(snapshot_counts.static_eligible, snapshot_counts.total)
        .map_or_else(|| "0.000000".to_owned(), |value| format!("{value:.6}"));
    let median_eligible = median_count(&eligible_per_task);
    let stop_rule = share(snapshot_counts.static_eligible, snapshot_counts.total)
        .is_none_or(|value| value < LIVE_AB_STOP_THRESHOLD)
        || median_eligible == 0.0;
    let stop_rule_label = if stop_rule { "stop" } else { "clear" };
    let snapshot_notes = format!(
        "snapshot interval (Wilson 95% binomial over commands), not a population confidence interval; n_tasks={} (10 no_think, 10 think_high), 1 model, 1 scaffold, 10 SWE-bench Verified instances; {SNAPSHOT_REVISION}; sample sha256 {swe_sha}; stop_rule_eligible_share={eligible_share}; stop_rule_median_static_eligible_per_task={median_eligible:.3}; live_ab_stop_rule={stop_rule_label} (stop when eligible share < 2.0% or median eligible/task = 0); LC_ALL=C is required (non-C locale falls back; listed as an assumption, not a count stage)",
        trajectory_files.len()
    );

    let mut funnel_rows =
        build_funnel_rows(NL2BASH_SOURCE, &nl2bash_counts, None, false, &nl2bash_notes);
    funnel_rows.extend(build_funnel_rows(
        SNAPSHOT_SOURCE,
        &snapshot_counts,
        Some(u64::try_from(trajectory_files.len()).unwrap_or(0)),
        true,
        &snapshot_notes,
    ));
    let funnel_fields: Vec<Vec<String>> = funnel_rows.iter().map(funnel_row_fields).collect();
    let template_fields: Vec<Vec<String>> = nl2bash_templates
        .iter()
        .chain(snapshot_template_rows.iter())
        .map(template_row_fields)
        .collect();

    let out_dir = out_arg.unwrap_or_else(|| {
        root.join("benchmarks/results")
            .join(format!("census-{}", crate::runner::today_utc()))
    });
    fs::create_dir_all(&out_dir)
        .map_err(|error| format!("create {}: {error}", out_dir.display()))?;
    write_table(
        &out_dir.join("census_funnel.tsv"),
        &FUNNEL_COLUMNS,
        &funnel_fields,
    )?;
    write_table(
        &out_dir.join("census_templates.tsv"),
        &TEMPLATE_COLUMNS,
        &template_fields,
    )?;
    write_table(
        &out_dir.join("census_per_task.tsv"),
        &PER_TASK_COLUMNS,
        &per_task_rows,
    )?;
    println!(
        "bench_suite census: wrote {} (nl2bash total={} static_eligible={}; snapshot total={} static_eligible={} eligible_share={eligible_share} median_eligible_per_task={median_eligible:.3}; {} trajectories)",
        out_dir.display(),
        nl2bash_counts.total,
        nl2bash_counts.static_eligible,
        snapshot_counts.total,
        snapshot_counts.static_eligible,
        trajectory_files.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry() -> CommandRegistry {
        CommandRegistry::new()
    }

    #[test]
    fn classification_covers_all_four_categories() {
        let registry = registry();
        assert_eq!(
            classify_command("cat data.txt | grep -F foo | wc -l", &registry),
            CommandClass::PipelineStaticEligible
        );
        assert_eq!(
            classify_command("grep foo | wc -l", &registry),
            CommandClass::PipelineStaticEligible
        );
        assert_eq!(
            classify_command("cat data.txt", &registry),
            CommandClass::SingleStage
        );
        assert_eq!(
            classify_command("cat data.txt | grep -i foo", &registry),
            CommandClass::PipelineIneligible
        );
        assert_eq!(
            classify_command("cat data.txt | rg foo", &registry),
            CommandClass::PipelineIneligible
        );
        assert_eq!(
            classify_command("cat data.txt && echo done", &registry),
            CommandClass::CompoundOrUnparsed
        );
        assert_eq!(
            classify_command("", &registry),
            CommandClass::CompoundOrUnparsed
        );
    }

    #[test]
    fn template_normalization_keeps_commands_and_flags() {
        assert_eq!(
            normalize_template("cat data.txt | grep -F 'ERROR' | wc -l"),
            "cat <arg> | grep -F <arg> | wc -l"
        );
        assert_eq!(
            normalize_template("cat data.txt | grep -Fv 'ERROR' | wc -l"),
            "cat <arg> | grep -Fv <arg> | wc -l"
        );
        assert_eq!(
            normalize_template("awk '{print $1}' data.txt"),
            "awk <arg> <arg>"
        );
        assert_eq!(
            normalize_template("cd /testbed && ls -la"),
            "unparsed: cd <arg> && ls -la"
        );
        assert_eq!(normalize_template("   "), "<empty>");
        let first = template_id("cat <arg> | wc -l");
        assert!(first.starts_with("tpl_"));
        assert_eq!(first.len(), 16);
        assert_eq!(first, template_id("cat <arg> | wc -l"));
    }

    #[test]
    fn wilson_interval_edges_and_known_value() {
        assert_eq!(wilson_interval(0, 0), None);
        let (low, high) = match wilson_interval(0, 1) {
            Some(bounds) => bounds,
            None => panic!("expected bounds"),
        };
        assert!(low.abs() < 1e-9);
        let expected_high = 3.8416 / (1.0 + 3.8416);
        assert!((high - expected_high).abs() < 1e-3, "high={high}");
        let (low, high) = match wilson_interval(1, 1) {
            Some(bounds) => bounds,
            None => panic!("expected bounds"),
        };
        assert!(((1.0 - high).abs()) < 1e-9);
        assert!((low - (1.0 / (1.0 + 3.8416))).abs() < 1e-3, "low={low}");
        let (low, high) = match wilson_interval(50, 100) {
            Some(bounds) => bounds,
            None => panic!("expected bounds"),
        };
        assert!((low - 0.4038).abs() < 0.002, "low={low}");
        assert!((high - 0.5962).abs() < 0.002, "high={high}");
        assert!(wilson_interval(2, 1).is_none());
    }

    #[test]
    fn funnel_rows_never_pool_sources_and_keep_locale_separate() {
        let mut counts_a = ClassCounts::default();
        for class in [
            CommandClass::PipelineStaticEligible,
            CommandClass::PipelineIneligible,
            CommandClass::SingleStage,
            CommandClass::CompoundOrUnparsed,
        ] {
            counts_a.record(class);
        }
        let mut counts_b = ClassCounts::default();
        counts_b.record(CommandClass::CompoundOrUnparsed);
        counts_b.record(CommandClass::CompoundOrUnparsed);
        let rows_a = build_funnel_rows("source-a", &counts_a, None, false, "a-notes");
        let rows_b = build_funnel_rows("source-b", &counts_b, Some(2), true, "b-notes");
        assert_eq!(rows_a.len(), 3);
        assert_eq!(rows_b.len(), 3);
        assert!(rows_a.iter().all(|row| row.source_id == "source-a"));
        assert!(rows_b.iter().all(|row| row.source_id == "source-b"));
        assert_eq!(rows_a[0].numerator, 4);
        assert_eq!(rows_a[1].numerator, 2);
        assert_eq!(rows_a[2].numerator, 1);
        assert_eq!(rows_a[0].ci_method, "descriptive");
        assert!(rows_a[0].ci_low.is_none());
        assert_eq!(rows_b[0].numerator, 2);
        assert_eq!(rows_b[1].numerator, 0);
        assert_eq!(rows_b[2].numerator, 0);
        assert_eq!(rows_b[0].ci_method, "wilson_binomial");
        assert!(rows_b[0].ci_low.is_some());
        assert!(!rows_a[0].notes.contains("LC_ALL") || rows_a[0].notes == "a-notes");
        assert_eq!(rows_a[0].stage_id, "all_extracted");
        assert_eq!(rows_a[1].stage_id, "single_pipeline");
        assert_eq!(rows_a[2].stage_id, "pipeline_static_eligible");
    }

    #[test]
    fn template_counts_split_eligible_and_ineligible() {
        let registry = registry();
        let commands = vec![
            "cat f | grep -F x | wc -l".to_owned(),
            "cat g | grep -F y | wc -l".to_owned(),
            "cat f | grep -i x | wc -l".to_owned(),
            "cat f && echo done".to_owned(),
        ];
        let (counts, rows) = analyze_commands(&commands, &registry, "src");
        assert_eq!(counts.total, 4);
        assert_eq!(counts.static_eligible, 2);
        assert_eq!(rows.len(), 3);
        let eligible: Vec<_> = rows
            .iter()
            .filter(|row| row.category == "eligible")
            .collect();
        let ineligible: Vec<_> = rows
            .iter()
            .filter(|row| row.category == "ineligible")
            .collect();
        assert_eq!(eligible.len(), 1);
        assert_eq!(eligible[0].count, 2);
        assert_eq!(
            eligible[0].template_label,
            "cat <arg> | grep -F <arg> | wc -l"
        );
        assert!((eligible[0].share_of_commands.unwrap_or(0.0) - 0.5).abs() < 1e-9);
        assert_eq!(ineligible.len(), 2);
        assert_eq!(ineligible[0].count, 1);
        assert_eq!(ineligible[0].rank, 1);
    }

    #[test]
    fn jq_filter_extracts_each_bash_command_once_with_escapes() {
        let jq = match resolve_jq(DEFAULT_PATH) {
            Ok(jq) => jq,
            Err(error) => panic!("jq 1.7.1 required for test: {error}"),
        };
        let dir = std::env::temp_dir().join(format!(
            "pj-census-jq-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |duration| duration.as_nanos())
        ));
        let _ = fs::create_dir_all(&dir);
        let trajectory = dir.join("instance-1.traj.json");
        let content = r#"{
          "instance_id": "astropy__astropy-1",
          "messages": [
            {"role": "system", "content": "sys"},
            {"role": "assistant", "content": "", "tool_calls": [
              {"function": {"name": "bash", "arguments": "{\"command\": \"echo one\\nline two\\twith tab\"}"}},
              {"function": {"name": "other", "arguments": "{\"command\": \"ignored\"}"}}
            ]},
            {"role": "tool", "content": "output"},
            {"role": "assistant", "content": "", "tool_calls": [
              {"function": {"name": "bash", "arguments": "{\"command\": \"grep -F x f | wc -l\"}"}}
            ]}
          ]
        }"#;
        assert!(fs::write(&trajectory, content).is_ok());
        let commands = match extract_trajectory_commands(&jq, &trajectory) {
            Ok(commands) => commands,
            Err(error) => panic!("extract failed: {error}"),
        };
        assert_eq!(commands.len(), 2);
        assert_eq!(commands[0].instance_id, "astropy__astropy-1");
        assert_eq!(commands[0].command, "echo one\nline two\twith tab");
        assert_eq!(commands[1].command, "grep -F x f | wc -l");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn manifest_and_sample_hash_checks_fail_closed() {
        let dir = std::env::temp_dir().join(format!(
            "pj-census-hash-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |duration| duration.as_nanos())
        ));
        let files_root = dir.join("files");
        let nested = files_root.join("data/no_think");
        assert!(fs::create_dir_all(&nested).is_ok());
        let trajectory = nested.join("inst-1.traj.json");
        let bytes = b"{\"instance_id\":\"inst-1\",\"messages\":[]}\n";
        assert!(fs::write(&trajectory, bytes).is_ok());
        let sha = common::sha256_hex(bytes);
        let manifest = dir.join("sample");
        let row = format!("data/no_think/inst-1.traj.json\t{sha}\t{}\n", bytes.len());
        assert!(fs::write(&manifest, &row).is_ok());
        let files = match load_trajectory_files(&manifest, &files_root) {
            Ok(files) => files,
            Err(error) => panic!("load failed: {error}"),
        };
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].mode, "no_think");
        assert_eq!(files[0].instance_stem, "inst-1");

        // Wrong expected bytes fails closed.
        verify_sample_file(&manifest, 999, &sha, "sample")
            .err()
            .unwrap_or_else(|| panic!("expected byte mismatch"));
        // Wrong expected SHA fails closed.
        verify_sample_file(
            &manifest,
            u64::try_from(row.len()).unwrap_or(0),
            "0000000000000000000000000000000000000000000000000000000000000000",
            "sample",
        )
        .err()
        .unwrap_or_else(|| panic!("expected checksum mismatch"));
        // Tampered trajectory file fails closed.
        assert!(fs::write(&trajectory, b"tampered").is_ok());
        assert!(load_trajectory_files(&manifest, &files_root).is_err());
        // Missing sample fails closed.
        assert!(verify_sample_file(&dir.join("missing"), 0, &sha, "sample").is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn median_count_handles_odd_even_and_empty() {
        assert!((median_count(&[1, 3, 2]) - 2.0).abs() < f64::EPSILON);
        assert!((median_count(&[1, 2, 3, 4]) - 2.5).abs() < f64::EPSILON);
        assert_eq!(median_count(&[]), 0.0);
    }

    #[test]
    fn decode_tsv_round_trips_escapes() {
        assert_eq!(
            decode_tsv_field("a\\tb\\nc\\rd\\\\e"),
            Ok("a\tb\nc\rd\\e".to_owned())
        );
        assert!(decode_tsv_field("dangling\\").is_err());
        let rows = parse_jq_output("inst\ta\\nb\n").unwrap_or_default();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].command, "a\nb");
        assert!(parse_jq_output("badline").is_err());
    }
}
