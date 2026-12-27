//! `--explain` planning and human-readable renderer.

use std::fmt::Write as _;

use pipejoin_ir::{
    PassManager, PipelineIr, PlanItem, RowStatus, StageRow, Tier, apply_input_profile,
};
use pipejoin_ops::{CommandRegistry, build_pipeline};
use pipejoin_runtime::probe_input;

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

/// Render the stable `--explain` output for a planned pipeline.
///
/// `whole_detail` supplies an optional label suffix for whole-pipeline fallback
/// (for example `"non-C locale"`), overriding any detail stored in the IR.
#[must_use]
pub fn render_explain(pipeline: &str, ir: &PipelineIr, whole_detail: Option<&str>) -> String {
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
    out
}

fn items_need_nul_scan(ir: &PipelineIr) -> bool {
    ir.items.iter().any(|item| match item {
        PlanItem::Stage(stage) => stage.op.properties().requires_nul_free_input,
        PlanItem::Opaque(_) => false,
    })
}

fn lower_and_plan(pipeline: &str, ir: PipelineIr) -> PipelineIr {
    if ir.is_whole_fallback() {
        return ir;
    }
    let profile = probe_input(&ir.source, items_need_nul_scan(&ir));
    let lowered = apply_input_profile(ir, &profile);
    match PassManager::new().run(lowered) {
        Ok(planned) => planned,
        Err(_) => PipelineIr::whole_fallback(pipeline, None),
    }
}

/// Plan a pipeline for `--explain` without executing it.
#[must_use]
pub(crate) fn plan_explain(pipeline: &str) -> PipelineIr {
    let registry = CommandRegistry::new();
    let ir = build_pipeline(pipeline, &registry);
    lower_and_plan(pipeline, ir)
}

/// Produce `--explain` output for a pipeline using the live input probe.
#[must_use]
pub(crate) fn explain_pipeline(pipeline: &str) -> String {
    let ir = plan_explain(pipeline);
    render_explain(pipeline, &ir, None)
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
}
