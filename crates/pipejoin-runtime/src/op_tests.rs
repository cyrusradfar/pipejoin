//! Differential operator tests against the live host shell oracle.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use pipejoin_ir::{InputProfile, PipelineIr, PlanItem, RowStatus};
use pipejoin_ops::{CommandRegistry, build_operator, build_pipeline};

use crate::engine::{FusedChain, execute_chain};
use crate::input::Input;
use crate::output::OutputWriter;

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

fn temp_path(input: &[u8]) -> PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("pj-op-test-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mk dir");
    let path = dir.join("input");
    std::fs::write(&path, input).expect("write fixture");
    path
}

/// Build candidate plan for a single pipeline over a regular temp file input.
pub(crate) fn planned_pipeline(pipeline: &str, input: &[u8]) -> PipelineIr {
    let registry = CommandRegistry::new();
    let ir = build_pipeline(pipeline, &registry);
    let nul_free = !input.contains(&0);
    let profile = InputProfile::SingleRegular {
        size_bytes: input.len() as u64,
        nul_free,
    };
    let lowered = pipejoin_ir::apply_input_profile(ir, &profile);
    pipejoin_ir::PassManager::new()
        .run(lowered)
        .expect("passes")
}

/// Run candidate pipeline; returns `None` when any stage fell back.
pub(crate) fn run_candidate(pipeline: &str, input: &[u8]) -> Option<(Vec<u8>, i32)> {
    let planned = planned_pipeline(pipeline, input);
    if planned.is_whole_fallback() {
        return None;
    }
    let mut ops = Vec::new();
    for item in &planned.items {
        match item {
            PlanItem::Stage(stage) => ops.push(build_operator(&stage.op).expect("operator")),
            PlanItem::Opaque(_) => return None,
        }
    }
    let path = temp_path(input);
    let source = pipejoin_ir::Source::Files(vec![path.clone()]);
    let mut actual_input = Input::open(&source).expect("open");
    let mut chain = FusedChain::new(ops);
    let mut sink = OutputWriter::with_capacity(Vec::new(), 8);
    let outcome = execute_chain(&mut actual_input, &mut chain, &mut sink).expect("execute");
    let _ = std::fs::remove_dir_all(path.parent().unwrap_or(&path));
    let out = sink.finish().expect("finish");
    Some((out, outcome.exit_status()))
}

/// Run the live host oracle under `LC_ALL=C` with regular-file stdin.
pub(crate) fn run_host(pipeline: &str, input: &[u8]) -> (Vec<u8>, i32) {
    let path = temp_path(input);
    let file = std::fs::File::open(&path).expect("open oracle input");
    let output = Command::new("/bin/sh")
        .arg("-c")
        .arg(pipeline)
        .stdin(std::process::Stdio::from(file))
        .env("LC_ALL", "C")
        .output()
        .expect("host shell");
    let _ = std::fs::remove_dir_all(path.parent().unwrap_or(&path));
    let status = output.status.code().unwrap_or(128);
    (output.stdout, status)
}

pub(crate) fn assert_parity(pipeline: &str, input: &[u8]) {
    let (host_out, host_status) = run_host(pipeline, input);
    let (cand_out, cand_status) = run_candidate(pipeline, input)
        .unwrap_or_else(|| panic!("candidate fell back for {pipeline}"));
    assert_eq!(
        cand_status, host_status,
        "status mismatch for {pipeline} input {input:?}"
    );
    assert_eq!(
        cand_out, host_out,
        "stdout mismatch for {pipeline} input {input:?}: cand={cand_out:?} host={host_out:?}"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grep_literal_parity_basic() {
        for (pipe, input) in [
            ("grep foo", b"foo\nbar\nfoobar\n".as_slice()),
            ("grep foo", b"foo\nbar"),
            ("grep abc", b"abc"),
            ("grep -v foo", b"foo\nbar\nbaz"),
            ("grep -F 'a.b'", b"a.b\naxb\n"),
            ("grep -aF x", b"x\0y\n"),
            ("grep ''", b"a\n\nb\n"),
            ("grep -av foo", b"foo\nbar\nfoo2"),
            ("grep nomatch", b"a\nb\n"),
            ("grep -v ''", b"a\n\nb\n"),
        ] {
            assert_parity(pipe, input);
        }
    }

    #[test]
    fn grep_combined_flags_and_empty_input() {
        let cases: [(&str, &[u8]); 5] = [
            ("grep -aFv foo", b"foo\nbar\nFOO\n"),
            ("grep -vFa foo", b"xfoo\nbar\n"),
            ("grep -avF ''", b"\0\n"),
            ("grep foo", b""),
            ("grep -F '*'", b"*\na\n"),
        ];
        for (pipe, input) in cases {
            assert_parity(pipe, input);
        }
    }

    #[test]
    fn grep_pattern_rules_and_fallbacks() {
        assert_eq!(
            planned_pipeline("grep a.b", b"a.b\n").rows[0].status,
            RowStatus::Opaque
        );
        assert_eq!(
            planned_pipeline("grep -E a", b"a\n").rows[0].status,
            RowStatus::Opaque
        );
        assert_eq!(
            planned_pipeline("grep -e a", b"a\n").rows[0].status,
            RowStatus::Opaque
        );
        assert_eq!(
            planned_pipeline("grep -- -a", b"a\n").rows[0].status,
            RowStatus::Opaque
        );
        assert_eq!(
            planned_pipeline("grep a file", b"a\n").rows[0].status,
            RowStatus::Opaque
        );
        assert_eq!(
            planned_pipeline("grep -a x", b"x\n\0\n").rows[0].status,
            RowStatus::Supported
        );
    }

    #[test]
    fn grep_plain_lowers_on_binary_but_binary_mode_fuses() {
        assert_eq!(
            planned_pipeline("grep x", b"x\0\n").rows[0].status,
            RowStatus::Opaque
        );
        assert_eq!(
            planned_pipeline("grep -a x", b"x\0\n").rows[0].status,
            RowStatus::Supported
        );
        assert_parity("grep -a x", b"x\0\nfoo\nx\xff\n");
    }

    #[test]
    fn grep_status_is_no_match_one() {
        let (_, status) = run_candidate("grep zzz", b"abc\n").expect("supported");
        assert_eq!(status, 1);
        let (_, status) = run_candidate("grep -v zzz", b"abc\n").expect("supported");
        assert_eq!(status, 0);
    }
    #[test]
    fn cut_single_field_and_lists() {
        for (pipe, input) in [
            ("cut -d: -f1", b"a:b:c\n1:2:3\n".as_slice()),
            ("cut -d: -f2", b"a:b:c\n1:2:3\n"),
            ("cut -d: -f2,1", b"a:b:c\n"),
            ("cut -d: -f1,1", b"a:b:c\n"),
            ("cut -d: -f1-2,2-3", b"a:b:c:d\n"),
            ("cut -d: -f3,1-2", b"a:b:c:d\n"),
            ("cut -d: -f2-1", b"a:b:c\n"),
            ("cut -d: -f2-2,1", b"a:b:c\n"),
            ("cut -f2", b"a\tb\tc\n"),
            ("cut -d: -f1,3", b"a:b\na:b:c\n"),
            ("cut -d: -f4", b"a:b\n"),
            ("cut -d: -f1,3", b"a:b:\n"),
        ] {
            assert_parity(pipe, input);
        }
    }

    #[test]
    fn cut_edge_cases_match_host() {
        for (pipe, input) in [
            ("cut -d: -f1", b"".as_slice()),
            ("cut -d: -f1", b"abc\n"),
            ("cut -d: -f1", b"abc"),
            ("cut -d: -f2-1", b"abc\n"),
            ("cut -d: -f2-1", b"abc"),
            ("cut -d: -f1,2", b"a:b"),
            ("cut -d: -f2", b"a\0b:c\n"),
            ("cut -d: -f2", b"a:b\r\n"),
            ("cut -d: -f1", b":\n"),
            ("cut -d: -f1", b"\n"),
            ("cut -d: -f2", b"a::b\n"),
            ("cut -d: -f1", b"a:b"),
            ("cut -d' ' -f2", b"a b c\n"),
            ("cut -f 2,1 -d:", b"a:b:c\n"),
        ] {
            assert_parity(pipe, input);
        }
    }

    #[test]
    fn cut_unsupported_flags_fall_back() {
        for pipe in [
            "cut -s -d: -f1",
            "cut -c1",
            "cut -d:: -f1",
            "cut -d: -f0",
            "cut -d: -f1-",
            "cut -d: -f1,",
            "cut -d: -f2-",
            "cut -f1 file",
            "cut -d: -f1 -d,",
            "cut -d: -f1 -f2",
            "cut -d: -sf1",
            "cut -d: -f1,2-3-4",
        ] {
            assert_eq!(
                planned_pipeline(pipe, b"a:b\n").rows[0].status,
                RowStatus::Opaque,
                "expected fallback for {pipe}"
            );
        }
        assert_eq!(
            planned_pipeline("cut -d: -f2,1-3", b"a:b\n").rows[0].status,
            RowStatus::Supported
        );
    }
    #[test]
    fn awk_print_parity_basic() {
        for (pipe, input) in [
            ("awk '{print $1}'", b" a\tb  c \n".as_slice()),
            ("awk '{print $1, $3}'", b"a b c\nx  y\tz\n"),
            ("awk '{print $3}'", b"a b\n"),
            ("awk '{print $3, $1}'", b"a b\n"),
            ("awk '{print $1, $1}'", b"a b\n"),
            ("awk '{print $2}'", b"a\tb\n"),
            ("awk '{print $1}'", b"\n   \n\t\n"),
            ("awk '{print $100}'", b"a\n"),
            ("awk '{print $1}'", b"a b"),
            ("awk '{print $2}'", b"a b\r\n"),
            ("awk '{print $1}'", b""),
            ("awk '{print $1}'", b"onlyonefield"),
            ("awk '{print $1, $2}'", b" a  b \n"),
        ] {
            assert_parity(pipe, input);
        }
    }

    #[test]
    fn awk_print_with_prefix_pipeline_matches_host() {
        assert_parity("grep a | awk '{print $2}'", b"a 1\nb 2\nax 3\n");
        assert_parity("cut -d: -f2 | awk '{print $1}'", b"x:a b\n: c d\n");
    }

    #[test]
    fn awk_print_fallbacks_and_profile_lowering() {
        for pipe in [
            "awk '{print $0}'",
            "awk '{print}'",
            "awk '{print $1,}'",
            "awk '{print $ 1}'",
            "awk '{print $1 + $2}'",
            "awk '{print x}'",
            "awk -F: '{print $1}'",
            "awk '{print $1}' file",
            "awk '{print $1; print $2}'",
            "awk '{print $1, $2' ",
        ] {
            assert_eq!(
                planned_pipeline(pipe, b"a b\n").rows[0].status,
                RowStatus::Opaque,
                "expected fallback for {pipe}"
            );
        }
        assert_eq!(
            planned_pipeline("awk '{print $2}'", b"a b\n").rows[0].status,
            RowStatus::Supported
        );
        assert_eq!(
            planned_pipeline("awk '{print $2}'", b"a\0b c\n").rows[0].status,
            RowStatus::Opaque
        );
        let registry = CommandRegistry::new();
        let ir = build_pipeline("awk '{print $2}'", &registry);
        let streamed = pipejoin_ir::apply_input_profile(ir, &InputProfile::Streamed);
        assert_eq!(streamed.rows[0].status, RowStatus::Opaque);
        assert_eq!(
            streamed.rows[0].fallback_note.as_deref(),
            Some("profile fallback")
        );
    }
}
