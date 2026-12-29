//! Planning and stable `--explain` renderer.

use std::fmt::Write as _;

use pipejoin_ir::{
    AggregateSpec, InputProfile, OpaqueRun, ParallelPlan, ParallelThresholds, PassManager,
    PipelineIr, PlanItem, RowStatus, SerialReason, StageOp, StageRow, Tier, apply_input_profile,
    plan_parallelism,
};
use pipejoin_ops::{CommandRegistry, build_pipeline};
use pipejoin_runtime::{InputProbe, probe_input_for_plan};

/// Pipeline plan plus profile and parallel decisions shared by explain and execution.
pub(crate) struct PlannedPipeline {
    pub(crate) ir: PipelineIr,
    pub(crate) profile: InputProfile,
    pub(crate) parallel: ParallelPlan,
}

fn tier_label(tier: Tier) -> &'static str {
    match tier {
        Tier::Tier1 => "Tier 1",
        Tier::Tier2 => "Tier 2 (Cranelift)",
    }
}

fn status_label(status: RowStatus) -> &'static str {
    match status {
        RowStatus::Supported => "supported",
        RowStatus::Opaque => "opaque",
        RowStatus::Source => "source",
        RowStatus::Removed => "removed",
    }
}

fn row_line(row: &StageRow) -> String {
    let group = row
        .group
        .map_or_else(|| "group=none".to_owned(), |group| format!("group={group}"));
    let mut line = format!(
        "Stage {}: {} | {} | op={} | {} | {}",
        row.index,
        status_label(row.status),
        row.raw.trim(),
        row.op_kind,
        tier_label(row.tier),
        group
    );
    if row.barrier {
        line.push_str(" | barrier");
    }
    if let Some(note) = &row.fallback_note {
        let _ = write!(line, " | fallback={note}");
    }
    line
}

fn render_whole_fallback(pipeline: &str, detail: Option<&str>) -> String {
    let mut out = format!("Pipeline: {pipeline}\n");
    match detail.filter(|text| !text.is_empty()) {
        Some(text) => {
            let _ = writeln!(out, "Whole-pipeline fallback ({text})");
        }
        None => out.push_str("Whole-pipeline fallback\n"),
    }
    let _ = writeln!(
        out,
        "Parallel: serial (reason={})",
        SerialReason::FallbackPresent.label()
    );
    out
}

fn render_summary(out: &mut String, ir: &PipelineIr) {
    let summary = ir.summary().unwrap_or(pipejoin_ir::PlanSummary {
        supported_stages: 0,
        fused_groups: 0,
        tier1_stages: 0,
        tier2_stages: 0,
        opaque_runs: 0,
        processes: 1,
        forks_eliminated: 0,
        pipe_copies_eliminated: 0,
        fallback_boundaries: 0,
    });
    out.push_str("Summary:\n");
    let _ = writeln!(out, "  Supported stages: {}", summary.supported_stages);
    let _ = writeln!(out, "  Fusion groups: {}", summary.fused_groups);
    let _ = writeln!(out, "  Tier 1 stages: {}", summary.tier1_stages);
    let _ = writeln!(out, "  Tier 2 stages: {}", summary.tier2_stages);
    let _ = writeln!(out, "  Opaque runs: {}", summary.opaque_runs);
    let _ = writeln!(
        out,
        "  Processes spawned by Pipejoin: {}",
        summary.processes
    );
    let _ = writeln!(out, "  Forks eliminated: {}", summary.forks_eliminated);
    let _ = writeln!(
        out,
        "  OS-pipe copies eliminated: {}",
        summary.pipe_copies_eliminated
    );
    let _ = writeln!(
        out,
        "  Fallback boundaries: {}",
        summary.fallback_boundaries
    );
}

fn prefix_label(plan: &ParallelPlan) -> String {
    match plan.prefix {
        Some(range) => format!("stages {}-{}", range.start, range.end),
        None => "none".to_owned(),
    }
}

fn sort_label(plan: &ParallelPlan) -> String {
    if plan.parallel_sort.is_empty() {
        return "none".to_owned();
    }
    let indices: Vec<String> = plan.parallel_sort.iter().map(usize::to_string).collect();
    format!("stages {}", indices.join(","))
}

/// Render the `Parallel:` explain line for a plan.
pub(crate) fn parallel_line(plan: &ParallelPlan) -> String {
    match plan.serial_reason {
        Some(reason) => format!("Parallel: serial (reason={})", reason.label()),
        None => format!(
            "Parallel: enabled (jobs={}, prefix={}, parallel_sort={}, thresholds=prefix>={},sort>={})",
            plan.jobs,
            prefix_label(plan),
            sort_label(plan),
            plan.thresholds.prefix_min_bytes,
            plan.thresholds.sort_min_bytes
        ),
    }
}

/// Render the stable `--explain` output for a planned pipeline.
///
/// `whole_detail` supplies an optional label suffix for whole-pipeline fallback
/// (for example `"non-C locale; hint: export LC_ALL=C to fuse"`), overriding any
/// detail stored in the IR.
#[must_use]
pub fn render_explain(
    pipeline: &str,
    ir: &PipelineIr,
    whole_detail: Option<&str>,
    parallel: &ParallelPlan,
) -> String {
    if let Some(whole) = &ir.whole_fallback {
        let detail = whole_detail.or(whole.detail.as_deref());
        return render_whole_fallback(pipeline, detail);
    }
    let mut out = format!("Pipeline: {pipeline}\n");
    for row in &ir.rows {
        out.push_str(&row_line(row));
        out.push('\n');
    }
    render_summary(&mut out, ir);
    out.push_str(&parallel_line(parallel));
    out.push('\n');
    out
}

fn items_need_nul_scan(ir: &PipelineIr) -> bool {
    ir.items.iter().any(|item| match item {
        PlanItem::Stage(stage) => stage.op.properties().requires_nul_free_input,
        PlanItem::Opaque(_) => false,
    })
}

/// Plan a pipeline, probe its input profile, apply passes, and compute parallelism.
pub(crate) fn plan_pipeline(pipeline: &str, jobs: usize) -> PlannedPipeline {
    let thresholds = ParallelThresholds::default();
    if pipeline.trim().is_empty() {
        let ir = PipelineIr::whole_fallback(pipeline, Some("empty pipeline".to_owned()));
        let profile = InputProfile::Streamed;
        let parallel = plan_parallelism(&ir, &profile, jobs, &thresholds);
        return PlannedPipeline {
            ir,
            profile,
            parallel,
        };
    }
    let registry = CommandRegistry::new();
    let ir = build_pipeline(pipeline, &registry);
    if ir.is_whole_fallback() {
        let profile = InputProfile::Streamed;
        let parallel = plan_parallelism(&ir, &profile, jobs, &thresholds);
        return PlannedPipeline {
            ir,
            profile,
            parallel,
        };
    }
    let profile = match probe_input_for_plan(
        &ir.source,
        items_need_nul_scan(&ir),
        thresholds.prefix_min_bytes,
    ) {
        InputProbe::Profile(profile) => profile,
        InputProbe::NonRegular => {
            let ir = PipelineIr::whole_fallback(pipeline, Some("non-regular input".to_owned()));
            let profile = InputProfile::Streamed;
            let parallel = plan_parallelism(&ir, &profile, jobs, &thresholds);
            return PlannedPipeline {
                ir,
                profile,
                parallel,
            };
        }
    };
    let lowered = apply_input_profile(ir, &profile);
    let ir = match PassManager::new().run(lowered) {
        Ok(planned) => planned,
        Err(_) => PipelineIr::whole_fallback(pipeline, None),
    };
    let parallel = plan_parallelism(&ir, &profile, jobs, &thresholds);
    PlannedPipeline {
        ir,
        profile,
        parallel,
    }
}

/// Produce `--explain` output for a pipeline using the live input probe.
#[must_use]
pub(crate) fn explain_pipeline(pipeline: &str, jobs: usize) -> String {
    let planned = plan_pipeline(pipeline, jobs);
    render_explain(pipeline, &planned.ir, None, &planned.parallel)
}

/// Whether a supported plan still contains a Tier 2 `awk` sum stage.
pub(crate) fn has_awk_sum(ir: &PipelineIr) -> bool {
    ir.items.iter().any(|item| {
        matches!(
            item,
            PlanItem::Stage(stage)
                if matches!(&stage.op, StageOp::Aggregate(AggregateSpec::AwkSum { .. }))
        )
    })
}

/// Lower Tier 2 `awk` sum stages to opaque host-`awk` runs when JIT is unavailable.
pub(crate) fn lower_jit_unavailable(planned: &mut PlannedPipeline, pipeline: &str, jobs: usize) {
    let old = std::mem::replace(&mut planned.ir, PipelineIr::empty());
    let mut rows = old.rows;
    let mut items = Vec::with_capacity(old.items.len());
    for item in old.items {
        match item {
            PlanItem::Stage(stage)
                if matches!(&stage.op, StageOp::Aggregate(AggregateSpec::AwkSum { .. })) =>
            {
                if let Some(row) = rows.iter_mut().find(|row| row.index == stage.origin) {
                    row.status = RowStatus::Opaque;
                    row.group = None;
                    row.barrier = false;
                    row.fallback_note = Some("jit unavailable".to_owned());
                }
                items.push(PlanItem::Opaque(OpaqueRun {
                    raw: stage.raw,
                    origins: vec![stage.origin],
                }));
            }
            other => items.push(other),
        }
    }
    let transformed = PipelineIr {
        source: old.source,
        items,
        rows,
        whole_fallback: old.whole_fallback,
    };
    let ir = match PassManager::new().run(transformed) {
        Ok(planned_ir) => planned_ir,
        Err(_) => PipelineIr::whole_fallback(pipeline, None),
    };
    planned.parallel = plan_parallelism(&ir, &planned.profile, jobs, &planned.parallel.thresholds);
    planned.ir = ir;
}

/// Produce `--explain` output for whole-pipeline fallback without probing input.
#[must_use]
pub(crate) fn explain_whole_fallback(pipeline: &str, detail: Option<&str>, jobs: usize) -> String {
    let ir = PipelineIr::whole_fallback(pipeline, detail.map(str::to_owned));
    let parallel = plan_parallelism(
        &ir,
        &InputProfile::Streamed,
        jobs,
        &ParallelThresholds::default(),
    );
    render_explain(pipeline, &ir, None, &parallel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tier_and_status_labels_are_stable() {
        assert_eq!(tier_label(Tier::Tier1), "Tier 1");
        assert_eq!(tier_label(Tier::Tier2), "Tier 2 (Cranelift)");
        assert_eq!(status_label(RowStatus::Supported), "supported");
        assert_eq!(status_label(RowStatus::Opaque), "opaque");
        assert_eq!(status_label(RowStatus::Source), "source");
        assert_eq!(status_label(RowStatus::Removed), "removed");
    }

    #[test]
    fn parallel_line_formats_enabled_and_serial() {
        let thresholds = ParallelThresholds::default();
        let enabled = ParallelPlan {
            jobs: 4,
            thresholds,
            prefix: Some(pipejoin_ir::StageRange { start: 2, end: 3 }),
            parallel_sort: vec![4, 6],
            serial_reason: None,
        };
        assert_eq!(
            parallel_line(&enabled),
            "Parallel: enabled (jobs=4, prefix=stages 2-3, parallel_sort=stages 4,6, thresholds=prefix>=8388608,sort>=8388608)"
        );
        let serial = ParallelPlan {
            jobs: 1,
            thresholds,
            prefix: None,
            parallel_sort: Vec::new(),
            serial_reason: Some(SerialReason::JobsOne),
        };
        assert_eq!(parallel_line(&serial), "Parallel: serial (reason=jobs=1)");
    }
}
