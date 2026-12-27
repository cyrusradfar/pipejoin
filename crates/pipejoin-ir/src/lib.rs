//! Typed pipeline IR, optimization passes, input-profile lowering, and planning.

mod parallel;

pub use parallel::{
    PARALLEL_PREFIX_MIN_BYTES, PARALLEL_SORT_MIN_BYTES, ParallelPlan, ParallelThresholds,
    SerialReason, StageRange, plan_parallelism,
};

use std::path::PathBuf;

/// Optimization pass error.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("pass {pass} failed: {message}")]
pub struct PassError {
    /// Pass name.
    pub pass: &'static str,
    /// Failure detail.
    pub message: String,
}

/// Execution tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    /// Fused streaming operator.
    Tier1,
    /// Cranelift-compiled kernel.
    Tier2,
}

/// Input source extracted from a leading `cat FILE...`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// Read pipeline stdin.
    Stdin,
    /// Read the listed files in order.
    Files(Vec<PathBuf>),
}

/// Properties declared by an adapter/operator contract.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StageProperties {
    /// Execution tier.
    pub tier: Tier,
    /// Needs all input before emitting (a supported barrier).
    pub materializing: bool,
    /// Chunk-safe for ordered data-parallel prefix execution.
    pub chunk_safe: bool,
    /// Requires proven NUL-free input to stay supported.
    pub requires_nul_free_input: bool,
    /// Output can contain NUL bytes even when input is NUL-free.
    pub can_introduce_nul: bool,
}

/// Literal grep specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterSpec {
    /// Literal pattern bytes.
    pub pattern: Vec<u8>,
    /// Invert selection.
    pub invert: bool,
    /// Raw binary mode (`-a`).
    pub binary_mode: bool,
}

/// Inclusive 1-based cut field range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldRange {
    /// First field.
    pub start: usize,
    /// Last field (inclusive).
    pub end: usize,
}

/// Projection operator specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectSpec {
    /// `cut` field projection.
    Cut {
        /// Single-byte delimiter.
        delimiter: u8,
        /// Selected fields.
        fields: Vec<FieldRange>,
    },
    /// `awk` field projection.
    AwkPrint {
        /// 1-based fields to print.
        fields: Vec<usize>,
    },
    /// `jq -r` simple path projection.
    JqPath {
        /// Object identifier path.
        path: Vec<String>,
    },
}

/// `tr` operating mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrMode {
    /// Translate SET1 to SET2.
    Translate,
    /// Delete SET1.
    Delete,
    /// Squeeze runs of SET1.
    Squeeze,
}

/// `tr` byte set specification (already expanded to bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrSpec {
    /// Mode.
    pub mode: TrMode,
    /// First byte set.
    pub set1: Vec<u8>,
    /// Second byte set (empty for delete/squeeze).
    pub set2: Vec<u8>,
}

/// `sed -n` line range specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RangeSpec {
    /// First emitted line (1-based).
    pub start: usize,
    /// Last emitted line (inclusive).
    pub end: usize,
}

/// Aggregate operator specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AggregateSpec {
    /// `uniq` adjacent collapse, optionally with `-c`.
    Uniq {
        /// Prefix counts.
        count: bool,
    },
    /// `wc -l`.
    WcLines,
    /// Tier 2 `awk` numeric sum of one field.
    AwkSum {
        /// 1-based field.
        field: usize,
    },
}

/// `sort` flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortSpec {
    /// Numeric comparison.
    pub numeric: bool,
    /// Reverse comparison.
    pub reverse: bool,
    /// Remove duplicate keys.
    pub unique: bool,
}

/// Window operator specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowSpec {
    /// First N records.
    Head {
        /// Record count.
        count: usize,
    },
    /// Last N records.
    Tail {
        /// Record count.
        count: usize,
    },
}

/// Operator specification for a supported stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StageOp {
    /// Bare `cat` identity, removed by pass.
    Identity,
    /// Literal grep filter.
    Filter(FilterSpec),
    /// Field or path projection.
    Project(ProjectSpec),
    /// Byte translation/delete/squeeze.
    Map(TrSpec),
    /// Line range selector.
    Range(RangeSpec),
    /// Aggregate/reduction.
    Aggregate(AggregateSpec),
    /// Sort barrier.
    Sort(SortSpec),
    /// Head/tail window.
    Window(WindowSpec),
}

impl StageOp {
    /// Stable explain op-kind label.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Identity => "cat-identity",
            Self::Filter(_) => "grep",
            Self::Project(ProjectSpec::Cut { .. }) => "cut",
            Self::Project(ProjectSpec::AwkPrint { .. }) => "awk-print",
            Self::Project(ProjectSpec::JqPath { .. }) => "jq-path",
            Self::Map(tr) if tr.mode == TrMode::Translate => "tr-translate",
            Self::Map(tr) if tr.mode == TrMode::Delete => "tr-delete",
            Self::Map(_) => "tr-squeeze",
            Self::Range(_) => "sed-range",
            Self::Aggregate(AggregateSpec::Uniq { .. }) => "uniq",
            Self::Aggregate(AggregateSpec::WcLines) => "wc-l",
            Self::Aggregate(AggregateSpec::AwkSum { .. }) => "awk-sum",
            Self::Sort(_) => "sort",
            Self::Window(WindowSpec::Head { .. }) => "head",
            Self::Window(WindowSpec::Tail { .. }) => "tail",
        }
    }

    /// Properties declared by this operator specification.
    #[must_use]
    pub fn properties(&self) -> StageProperties {
        match self {
            Self::Identity => StageProperties {
                tier: Tier::Tier1,
                materializing: false,
                chunk_safe: false,
                requires_nul_free_input: false,
                can_introduce_nul: false,
            },
            Self::Filter(spec) => StageProperties {
                tier: Tier::Tier1,
                materializing: false,
                chunk_safe: true,
                requires_nul_free_input: !spec.binary_mode,
                can_introduce_nul: false,
            },
            Self::Project(ProjectSpec::Cut { .. }) => base_properties(true, false),
            Self::Project(ProjectSpec::AwkPrint { .. }) => StageProperties {
                requires_nul_free_input: true,
                ..base_properties(true, false)
            },
            Self::Project(ProjectSpec::JqPath { .. }) => StageProperties {
                can_introduce_nul: true,
                ..base_properties(false, false)
            },
            Self::Map(tr) => map_properties(tr),
            Self::Aggregate(AggregateSpec::AwkSum { .. }) => StageProperties {
                tier: Tier::Tier2,
                materializing: false,
                chunk_safe: false,
                requires_nul_free_input: true,
                can_introduce_nul: false,
            },
            Self::Range(_) | Self::Aggregate(_) | Self::Window(_) => base_properties(false, false),
            Self::Sort(_) => base_properties(false, true),
        }
    }
}

const fn base_properties(chunk_safe: bool, materializing: bool) -> StageProperties {
    StageProperties {
        tier: Tier::Tier1,
        materializing,
        chunk_safe,
        requires_nul_free_input: false,
        can_introduce_nul: false,
    }
}

fn map_properties(tr: &TrSpec) -> StageProperties {
    StageProperties {
        tier: Tier::Tier1,
        materializing: false,
        chunk_safe: tr.mode != TrMode::Squeeze,
        requires_nul_free_input: false,
        can_introduce_nul: tr.mode == TrMode::Translate && tr.set2.contains(&0),
    }
}

/// A supported stage with its original raw text and original row index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stage {
    /// Original raw stage span.
    pub raw: String,
    /// Operator specification.
    pub op: StageOp,
    /// 1-based original stage row index.
    pub origin: usize,
}

/// Contiguous opaque/fallback run executed by one host shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpaqueRun {
    /// Original raw shell text for the whole run.
    pub raw: String,
    /// 1-based original row indices covered by this run.
    pub origins: Vec<usize>,
}

/// Planned item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanItem {
    /// Supported in-process stage.
    Stage(Stage),
    /// Host-shell fallback run.
    Opaque(OpaqueRun),
}

/// Explain row marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowStatus {
    /// Statically supported stage.
    Supported,
    /// Opaque/fallback stage.
    Opaque,
    /// Leading `cat FILE` source extraction.
    Source,
    /// Removed bare `cat` identity.
    Removed,
}

/// Explain metadata for one original stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageRow {
    /// 1-based original stage index.
    pub index: usize,
    /// Original stage raw text.
    pub raw: String,
    /// Command name or fallback marker.
    pub command: String,
    /// Operator kind label.
    pub op_kind: String,
    /// Execution tier.
    pub tier: Tier,
    /// Row marker.
    pub status: RowStatus,
    /// Fusion group (supported rows only).
    pub group: Option<usize>,
    /// Materializing barrier row (sort).
    pub barrier: bool,
    /// Optional fallback note.
    pub fallback_note: Option<String>,
}

impl StageRow {
    /// Construct an initial row from an original stage description.
    #[must_use]
    pub fn new(
        index: usize,
        raw: String,
        command: String,
        op_kind: String,
        tier: Tier,
        status: RowStatus,
    ) -> Self {
        Self {
            index,
            raw,
            command,
            op_kind,
            tier,
            status,
            group: None,
            barrier: false,
            fallback_note: None,
        }
    }
}

/// Whole-pipeline fallback shape (syntax failure or locale gate).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WholeFallback {
    /// Raw original pipeline.
    pub raw: String,
    /// Optional reason detail for explain (e.g. `non-C locale`).
    pub detail: Option<String>,
}

/// Pipeline IR with planning metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineIr {
    /// Input source.
    pub source: Source,
    /// Planned items in order.
    pub items: Vec<PlanItem>,
    /// Original stage rows for explain/fusion counts.
    pub rows: Vec<StageRow>,
    /// Whole-pipeline fallback, if the input is not a parsed simple pipeline.
    pub whole_fallback: Option<WholeFallback>,
}

impl PipelineIr {
    /// Build an empty stdin IR.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            source: Source::Stdin,
            items: Vec::new(),
            rows: Vec::new(),
            whole_fallback: None,
        }
    }

    /// Build a whole-pipeline fallback IR.
    #[must_use]
    pub fn whole_fallback(raw: impl Into<String>, detail: Option<String>) -> Self {
        Self {
            source: Source::Stdin,
            items: Vec::new(),
            rows: Vec::new(),
            whole_fallback: Some(WholeFallback {
                raw: raw.into(),
                detail,
            }),
        }
    }

    /// Whether this IR represents whole-pipeline fallback.
    #[must_use]
    pub fn is_whole_fallback(&self) -> bool {
        self.whole_fallback.is_some()
    }

    /// Count opaque runs.
    #[must_use]
    pub fn opaque_run_count(&self) -> usize {
        self.items
            .iter()
            .filter(|item| matches!(item, PlanItem::Opaque(_)))
            .count()
    }

    /// Row indices participating in a plan boundary summary.
    fn boundary_counts(&self) -> (usize, usize) {
        let mut fallback = 0;
        for pair in self.rows.windows(2) {
            let opaque = pair[0].status == RowStatus::Opaque || pair[1].status == RowStatus::Opaque;
            if opaque {
                fallback += 1;
            }
        }
        let total = self.rows.len().saturating_sub(1);
        (fallback, total - fallback)
    }

    /// Explain counts for a parsed simple pipeline; `None` for whole fallback.
    #[must_use]
    pub fn summary(&self) -> Option<PlanSummary> {
        if self.is_whole_fallback() {
            return None;
        }
        let rows = &self.rows;
        let supported_stages = rows
            .iter()
            .filter(|r| r.status == RowStatus::Supported)
            .count();
        let tier1_stages = rows
            .iter()
            .filter(|r| is_supported_tier(r, Tier::Tier1))
            .count();
        let tier2_stages = rows
            .iter()
            .filter(|r| is_supported_tier(r, Tier::Tier2))
            .count();
        let fused_groups = self
            .items
            .iter()
            .filter_map(|item| match item {
                PlanItem::Stage(stage) => stage_group(self, stage.origin),
                PlanItem::Opaque(_) => None,
            })
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        let opaque_runs = self.opaque_run_count();
        let (fallback_boundaries, forks_eliminated) = self.boundary_counts();
        Some(PlanSummary {
            supported_stages,
            fused_groups,
            tier1_stages,
            tier2_stages,
            opaque_runs,
            processes: 1 + opaque_runs,
            forks_eliminated,
            pipe_copies_eliminated: forks_eliminated,
            fallback_boundaries,
        })
    }
}

fn is_supported_tier(row: &StageRow, tier: Tier) -> bool {
    row.status == RowStatus::Supported && row.tier == tier
}

fn stage_group(ir: &PipelineIr, origin: usize) -> Option<usize> {
    ir.rows
        .iter()
        .find(|row| row.index == origin)
        .and_then(|row| row.group)
}

/// Explain summary counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanSummary {
    /// Supported stage count.
    pub supported_stages: usize,
    /// Fusion group count.
    pub fused_groups: usize,
    /// Tier 1 supported stage count.
    pub tier1_stages: usize,
    /// Tier 2 supported stage count.
    pub tier2_stages: usize,
    /// Opaque runs.
    pub opaque_runs: usize,
    /// Planned processes (pj plus host children).
    pub processes: usize,
    /// Forks eliminated vs shell pipeline.
    pub forks_eliminated: usize,
    /// OS pipe copies eliminated.
    pub pipe_copies_eliminated: usize,
    /// Fallback boundaries.
    pub fallback_boundaries: usize,
}

/// Input profile from probing metadata and optional NUL scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputProfile {
    /// A single regular input.
    SingleRegular {
        /// Byte size.
        size_bytes: u64,
        /// Proven NUL-free.
        nul_free: bool,
    },
    /// Pipe/stdin stream or unknown input.
    Streamed,
    /// Multiple regular files.
    MultipleFiles,
}

impl InputProfile {
    /// Whether the source starts with a NUL-free proof.
    fn starts_nul_free(&self) -> bool {
        matches!(self, Self::SingleRegular { nul_free: true, .. })
    }
}

fn mark_row_opaque(rows: &mut [StageRow], origin: usize, note: &str) {
    if let Some(row) = rows.iter_mut().find(|r| r.index == origin) {
        if !matches!(row.status, RowStatus::Source | RowStatus::Removed) {
            row.status = RowStatus::Opaque;
        }
        row.group = None;
        row.barrier = false;
        if row.fallback_note.is_none() {
            row.fallback_note = Some(note.to_owned());
        }
    }
}

fn mark_run_rows(rows: &mut [StageRow], origins: &[usize]) {
    for origin in origins {
        mark_row_opaque(rows, *origin, "opaque");
    }
}

/// Pure input-profile lowering.
#[must_use]
pub fn apply_input_profile(mut ir: PipelineIr, profile: &InputProfile) -> PipelineIr {
    if ir.is_whole_fallback() {
        return ir;
    }
    let mut proven = profile.starts_nul_free();
    let mut items = Vec::with_capacity(ir.items.len());
    let rows = &mut ir.rows;
    for item in std::mem::take(&mut ir.items) {
        match item {
            PlanItem::Stage(stage) => {
                let props = stage.op.properties();
                if props.requires_nul_free_input && !proven {
                    mark_row_opaque(rows, stage.origin, "profile fallback");
                    items.push(PlanItem::Opaque(OpaqueRun {
                        raw: stage.raw,
                        origins: vec![stage.origin],
                    }));
                    proven = false;
                } else {
                    if props.can_introduce_nul {
                        proven = false;
                    }
                    items.push(PlanItem::Stage(stage));
                }
            }
            PlanItem::Opaque(run) => {
                mark_run_rows(rows, &run.origins);
                proven = false;
                items.push(PlanItem::Opaque(run));
            }
        }
    }
    ir.items = items;
    ir
}

/// Pure IR-to-IR optimization pass.
pub trait Pass {
    /// Stable pass name.
    fn name(&self) -> &'static str;
    /// Run the pass on a plan.
    fn run(&self, ir: PipelineIr) -> Result<PipelineIr, PassError>;
}

/// Ordered pass runner.
pub struct PassManager {
    passes: Vec<Box<dyn Pass>>,
}

impl PassManager {
    /// Create a manager with the default pass sequence.
    #[must_use]
    pub fn new() -> Self {
        Self {
            passes: vec![Box::new(DropIdentityCatPass), Box::new(FuseStreamingPass)],
        }
    }

    /// Run all passes in order.
    pub fn run(&self, mut ir: PipelineIr) -> Result<PipelineIr, PassError> {
        for pass in &self.passes {
            ir = pass.run(ir)?;
        }
        Ok(ir)
    }

    /// Pass names in execution order.
    #[must_use]
    pub fn names(&self) -> Vec<&'static str> {
        self.passes.iter().map(|pass| pass.name()).collect()
    }
}

impl Default for PassManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Remove bare `cat` identity stages.
#[derive(Debug, Clone, Copy, Default)]
pub struct DropIdentityCatPass;

impl Pass for DropIdentityCatPass {
    fn name(&self) -> &'static str {
        "drop-identity-cat"
    }

    fn run(&self, mut ir: PipelineIr) -> Result<PipelineIr, PassError> {
        if ir.is_whole_fallback() {
            return Ok(ir);
        }
        let last_position = ir.items.len().saturating_sub(1);
        let item_count = ir.items.len();
        let source_is_files = matches!(ir.source, Source::Files(_));
        let mut items = Vec::with_capacity(item_count);
        for (position, item) in std::mem::take(&mut ir.items).into_iter().enumerate() {
            match item {
                PlanItem::Stage(stage) if matches!(stage.op, StageOp::Identity) => {
                    let keep_trailing =
                        position == last_position && (item_count > 1 || source_is_files);
                    if keep_trailing {
                        // A trailing bare `cat` determines pipeline exit status: the real
                        // cat succeeds even when an earlier stage failed or the file source
                        // was missing.
                        items.push(PlanItem::Stage(stage));
                        continue;
                    }
                    if let Some(row) = ir.rows.iter_mut().find(|r| r.index == stage.origin)
                        && row.status != RowStatus::Source
                    {
                        row.status = RowStatus::Removed;
                        row.group = None;
                        row.barrier = false;
                    }
                }
                other => items.push(other),
            }
        }
        ir.items = items;
        Ok(ir)
    }
}

/// Merge opaque runs and assign fusion groups and explain metadata.
#[derive(Debug, Clone, Copy, Default)]
pub struct FuseStreamingPass;

fn merge_opaque(items: &mut Vec<PlanItem>, run: OpaqueRun) {
    if let Some(PlanItem::Opaque(last)) = items.last_mut() {
        last.raw.push('|');
        last.raw.push_str(&run.raw);
        last.origins.extend(run.origins);
    } else {
        items.push(PlanItem::Opaque(run));
    }
}

fn update_stage_row(rows: &mut [StageRow], stage: &Stage, group: usize) {
    let props = stage.op.properties();
    if let Some(row) = rows.iter_mut().find(|r| r.index == stage.origin) {
        row.status = RowStatus::Supported;
        stage.op.kind().clone_into(&mut row.op_kind);
        row.tier = props.tier;
        row.group = Some(group);
        row.barrier = props.materializing;
        row.fallback_note = None;
    }
}

fn assign_groups(items: &[PlanItem], rows: &mut [StageRow]) {
    let mut next_group = 0;
    let mut open_streaming: Option<usize> = None;
    for item in items {
        let PlanItem::Stage(stage) = item else {
            open_streaming = None;
            continue;
        };
        let props = stage.op.properties();
        let group = if props.materializing {
            open_streaming = None;
            next_group += 1;
            next_group
        } else if let Some(open) = open_streaming {
            open
        } else {
            next_group += 1;
            open_streaming = Some(next_group);
            next_group
        };
        update_stage_row(rows, stage, group);
    }
}

impl Pass for FuseStreamingPass {
    fn name(&self) -> &'static str {
        "fuse-streaming"
    }

    fn run(&self, mut ir: PipelineIr) -> Result<PipelineIr, PassError> {
        if ir.is_whole_fallback() {
            return Ok(ir);
        }
        let mut items: Vec<PlanItem> = Vec::with_capacity(ir.items.len());
        for item in std::mem::take(&mut ir.items) {
            match item {
                PlanItem::Opaque(run) => {
                    mark_run_rows(&mut ir.rows, &run.origins);
                    merge_opaque(&mut items, run);
                }
                stage @ PlanItem::Stage(_) => items.push(stage),
            }
        }
        assign_groups(&items, &mut ir.rows);
        ir.items = items;
        Ok(ir)
    }
}

#[cfg(test)]
mod tests;
