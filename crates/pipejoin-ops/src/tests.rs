use std::path::PathBuf;

use pipejoin_ir::{RowStatus, Source, StageOp};

use crate::{CommandAdapter, CommandParse, CommandRegistry, build_pipeline};

struct FakeAdapter;

impl CommandAdapter for FakeAdapter {
    fn name(&self) -> &'static str {
        "fake"
    }

    fn parse(&self, words: &[String]) -> CommandParse {
        match words.get(1).map(String::as_str) {
            Some("src") => CommandParse::Source(vec![PathBuf::from("a")]),
            Some("stage") => CommandParse::Stage(StageOp::Identity),
            _ => CommandParse::Unsupported,
        }
    }
}

fn words(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn registry_adapts_source_stage_and_unsupported() {
    let mut registry = CommandRegistry::new();
    registry.register(Box::new(FakeAdapter));
    assert_eq!(
        registry.parse(&words(&["fake", "src"])),
        CommandParse::Source(vec![PathBuf::from("a")])
    );
    assert_eq!(
        registry.parse(&words(&["fake", "stage"])),
        CommandParse::Stage(StageOp::Identity)
    );
    assert_eq!(
        registry.parse(&words(&["fake", "bad"])),
        CommandParse::Unsupported
    );
    assert_eq!(
        registry.parse(&words(&["cat"])),
        CommandParse::Stage(StageOp::Identity)
    );
    assert_eq!(
        registry.parse(&words(&["cat", "a", "b"])),
        CommandParse::Source(vec![PathBuf::from("a"), PathBuf::from("b")])
    );
}

#[test]
fn exact_command_matching_and_cat_flags() {
    let registry = CommandRegistry::new();
    assert_eq!(
        registry.parse(&words(&["/usr/bin/cat", "a"])),
        CommandParse::Unsupported
    );
    assert_eq!(
        registry.parse(&words(&["cat", "-n", "a"])),
        CommandParse::Unsupported
    );
    assert_eq!(
        registry.names(),
        vec![
            "awk", "cat", "cut", "grep", "head", "jq", "sed", "sort", "tail", "tr", "uniq", "wc"
        ]
    );
}

#[test]
fn leading_cat_files_become_source_row() {
    let registry = CommandRegistry::new();
    let ir = build_pipeline("cat a b | wc -l", &registry);
    assert_eq!(
        ir.source,
        Source::Files(vec![PathBuf::from("a"), PathBuf::from("b")])
    );
    assert_eq!(ir.rows.len(), 2);
    assert_eq!(ir.rows[0].status, RowStatus::Source);
    assert_eq!(ir.items.len(), 1);
}

#[test]
fn non_leading_cat_files_stay_opaque() {
    let registry = CommandRegistry::new();
    let ir = build_pipeline("grep x | cat a", &registry);
    assert_eq!(ir.source, Source::Stdin);
    assert_eq!(ir.rows[0].status, RowStatus::Supported);
    assert_eq!(ir.rows[1].status, RowStatus::Opaque);
    assert_eq!(ir.items.len(), 2);
    assert!(matches!(ir.items[1], pipejoin_ir::PlanItem::Opaque(_)));
}

#[test]
fn unknown_commands_become_opaque_with_raw_text() {
    let registry = CommandRegistry::new();
    let ir = build_pipeline("grep -E 'a|b' file | unknown --flag value", &registry);
    assert_eq!(ir.items.len(), 2);
    let note = ir.rows[1].fallback_note.as_deref();
    assert_eq!(note, Some("unsupported"));
    let raw = ir.items.iter().find_map(|item| match item {
        pipejoin_ir::PlanItem::Opaque(run) => Some(run.raw.clone()),
        pipejoin_ir::PlanItem::Stage(_) => None,
    });
    assert!(ir.rows.iter().any(|r| r.raw.contains("'a|b'")));
    assert!(raw.is_some());
}

#[test]
fn whole_fallback_preserves_raw_pipeline() {
    let registry = CommandRegistry::new();
    let ir = build_pipeline("cat a && grep b", &registry);
    assert!(ir.is_whole_fallback());
    assert_eq!(
        ir.whole_fallback.as_ref().map(|w| w.raw.as_str()),
        Some("cat a && grep b")
    );
}

#[test]
fn bare_cat_identity_removed_by_pass() {
    let registry = CommandRegistry::new();
    let raw = build_pipeline("cat", &registry);
    assert_eq!(raw.source, Source::Stdin);
    assert_eq!(raw.rows.len(), 1);
    let planned = pipejoin_ir::PassManager::new().run(raw).expect("passes");
    assert!(planned.items.is_empty());
    assert_eq!(planned.rows[0].status, RowStatus::Removed);
}

#[test]
fn leading_cat_files_and_nonleading_fallback() {
    let registry = CommandRegistry::new();
    let leading = build_pipeline("cat f1 f2", &registry);
    assert_eq!(
        leading.source,
        Source::Files(vec![PathBuf::from("f1"), PathBuf::from("f2")])
    );
    assert!(leading.items.is_empty());
    let nonleading = build_pipeline("cat", &registry);
    assert!(nonleading.items.len() == 1);
    let raw_flag = build_pipeline("cat -n f1", &registry);
    assert!(raw_flag.rows[0].status == RowStatus::Opaque);
}
