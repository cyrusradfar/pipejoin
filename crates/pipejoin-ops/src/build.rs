//! Build candidate IR from lexed pipeline stages.

use pipejoin_ir::{OpaqueRun, PipelineIr, PlanItem, RowStatus, Source, Stage, StageRow, Tier};
use pipejoin_syntax::{LexOutcome, RawStage, lex};

use crate::adapter::{CommandParse, CommandRegistry};

fn row_command(words: &[String]) -> String {
    words.first().cloned().unwrap_or_default()
}

fn source_row(index: usize, stage: &RawStage) -> StageRow {
    StageRow::new(
        index,
        stage.raw.clone(),
        row_command(&stage.words),
        "cat-source".to_owned(),
        Tier::Tier1,
        RowStatus::Source,
    )
}

fn opaque_row(index: usize, stage: &RawStage, note: &str) -> StageRow {
    let mut row = StageRow::new(
        index,
        stage.raw.clone(),
        row_command(&stage.words),
        "opaque".to_owned(),
        Tier::Tier1,
        RowStatus::Opaque,
    );
    row.fallback_note = Some(note.to_owned());
    row
}

fn stage_row(index: usize, stage: &RawStage, op: &pipejoin_ir::StageOp) -> StageRow {
    StageRow::new(
        index,
        stage.raw.clone(),
        row_command(&stage.words),
        op.kind().to_owned(),
        op.properties().tier,
        RowStatus::Supported,
    )
}

struct Builder<'a> {
    registry: &'a CommandRegistry,
    source: Source,
    items: Vec<PlanItem>,
    rows: Vec<StageRow>,
}

impl<'a> Builder<'a> {
    fn new(registry: &'a CommandRegistry) -> Self {
        Self {
            registry,
            source: Source::Stdin,
            items: Vec::new(),
            rows: Vec::new(),
        }
    }

    fn push_source(&mut self, index: usize, stage: &RawStage, files: Vec<std::path::PathBuf>) {
        self.source = Source::Files(files);
        self.rows.push(source_row(index, stage));
    }

    fn push_stage(&mut self, index: usize, stage: &RawStage, op: pipejoin_ir::StageOp) {
        self.rows.push(stage_row(index, stage, &op));
        self.items.push(PlanItem::Stage(Stage {
            raw: stage.raw.clone(),
            op,
            origin: index,
        }));
    }

    fn push_opaque(&mut self, index: usize, stage: &RawStage, note: &str) {
        self.rows.push(opaque_row(index, stage, note));
        self.items.push(PlanItem::Opaque(OpaqueRun {
            raw: stage.raw.clone(),
            origins: vec![index],
        }));
    }

    fn add_stage(&mut self, index: usize, stage: &RawStage) {
        match self.registry.parse(&stage.words) {
            CommandParse::Source(files) if index == 1 => self.push_source(index, stage, files),
            CommandParse::Source(_) | CommandParse::Unsupported => {
                self.push_opaque(index, stage, "unsupported");
            }
            CommandParse::Stage(op) => self.push_stage(index, stage, op),
        }
    }

    fn finish(self) -> PipelineIr {
        PipelineIr {
            source: self.source,
            items: self.items,
            rows: self.rows,
            whole_fallback: None,
        }
    }
}

/// Build candidate IR from pipeline text using the registry.
#[must_use]
pub fn build_pipeline(input: &str, registry: &CommandRegistry) -> PipelineIr {
    match lex(input) {
        LexOutcome::Empty => PipelineIr::empty(),
        LexOutcome::WholeFallback => PipelineIr::whole_fallback(input, None),
        LexOutcome::Parsed(stages) => {
            let mut builder = Builder::new(registry);
            for (offset, stage) in stages.iter().enumerate() {
                builder.add_stage(offset + 1, stage);
            }
            builder.finish()
        }
    }
}
