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
    fn assert_parity_cases(pipeline: &str, cases: &[&[u8]]) {
        for input in cases {
            assert_parity(pipeline, input);
        }
    }

    #[test]
    fn sort_lexical_and_newline_parity() {
        assert_parity_cases(
            "sort",
            &[
                b"b\na\nc\n",
                b"",
                b"abc",
                b"abc\n",
                b"b\na",
                b"\n\n\na\n",
                b"a\naa\nab\na-\n",
                b"\xff\n\x01\n\x7f\n",
                b"a\0b\nab\na\0a\n",
                b"b\r\na\r\n",
                b"a",
            ],
        );
        assert_parity_cases("sort -r", &[b"b\na\nc\n", b"b\na", b"\xff\n\x01\n\x7f\n"]);
        assert_parity_cases(
            "sort -u",
            &[
                b"b\na\nb\na\nc\n",
                b"b\nb\na\n",
                b"b\na\nb",
                b"a\na \na\n",
                b"",
            ],
        );
        assert_parity_cases("sort -ru", &[b"b\na\nb\n", b"b\nb\na\n", b"a\na \na\n"]);
    }

    #[test]
    fn sort_numeric_parity_and_quirks() {
        assert_parity_cases(
            "sort -n",
            &[
                b"10\n2\n-1\n-10\n3.5\n0\n",
                b"  2\n1\n\t3\n",
                b"1.5\n1.50\n1.05\n.5\n0.5\n",
                b"abc\n2\nxyz\n-1\n\n",
                b"1e3\n2\n10\n",
                b"+3\n2\n-4\n",
                b"2abc\n2xyz\n10\n",
                b"9007199254740993\n9007199254740992\n",
                b"1.000000000000000000001\n1.000000000000000000000\n",
                b"-1.000000000000000000001\n-1.000000000000000000000\n",
                b"  2\n\t3\n\x0b4\n\x0c5\n\r6\n7\n",
                b" -2\n-1\n",
                b"- 2\n-1\n0\n",
                b"001.50\n1.5\n01.500\n",
                b"1.\n1\n1.0\n",
                b".001\n.01\n.1\n-.01\n",
                b"nan\ninf\n1\n",
                b"2\0z\n2\n1\n",
                b"0.5\n-0.5\n-.5\n+0.5\n0\n",
                b"99999999999999999999\n1\n-99999999999999999999\n",
                b".\n1\n-.5\n",
                b"   \n1\n",
                b"2 b\n2 a\n2 c\n",
            ],
        );
        assert_parity_cases(
            "sort -nr",
            &[
                b"10\n2\n-1\n",
                b"+3\n2\n-4\n",
                b"2 b\n2 a\n2 c\n",
                b"3 b\n2 a\n2 c\n3 a\n",
                b"2\0a\n2\0b\n",
            ],
        );
        assert_parity_cases("sort -rn", &[b"10\n2\n-1\n"]);
    }

    #[test]
    fn sort_unique_retention_matches_host() {
        for pipeline in ["sort -nu", "sort -n -u", "sort -nru", "sort -nr -u"] {
            assert_parity(pipeline, b"2 b\n2 a\n2 c\n");
            assert_parity(pipeline, b"2 c\n2 a\n2 b\n");
            assert_parity(pipeline, b"0\n-0\n+0\n0.0\n");
            assert_parity(pipeline, b"0.0\n+0\n-0\n0\n");
            assert_parity(pipeline, b"2\0z\n2\n");
        }
        assert_parity("sort -nu", b"2abc\n2xyz\n10\n");
        assert_parity("sort -n", b"2 b\n2 a\n2 c\n");
    }

    struct Lcg {
        state: u64,
    }

    impl Lcg {
        fn next(&mut self) -> u64 {
            self.state = self
                .state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            self.state >> 16
        }

        fn below(&mut self, limit: usize) -> usize {
            usize::try_from(self.next() % (limit as u64)).unwrap_or(0)
        }
    }

    fn random_sort_input(seed: u64, lines: usize) -> Vec<u8> {
        const TOKENS: &[&str] = &[
            "",
            " ",
            "\t",
            "-",
            "+",
            ".",
            "0",
            "00",
            "2",
            "2x",
            "10",
            "-3",
            "+4",
            "1.5",
            ".5",
            "007",
            "abc",
            "xyz",
            "nan",
            "\0",
            "9007199254740993",
            "1e3",
            " 2",
            "- 2",
        ];
        let mut rng = Lcg { state: seed };
        let mut data = Vec::new();
        for line in 0..lines {
            let parts = 1 + rng.below(3);
            for _ in 0..parts {
                data.extend_from_slice(TOKENS[rng.below(TOKENS.len())].as_bytes());
            }
            if line + 1 < lines || rng.below(3) != 0 {
                data.push(b'\n');
            }
        }
        data
    }

    #[test]
    fn sort_randomized_matches_host() {
        let pipelines = [
            "sort",
            "sort -r",
            "sort -u",
            "sort -n",
            "sort -nr",
            "sort -nu",
            "sort -nru",
            "sort -ru",
        ];
        for seed in 1..=5_u64 {
            let input = random_sort_input(seed * 97 + 13, 28);
            for pipeline in pipelines {
                assert_parity(pipeline, &input);
            }
        }
    }

    #[test]
    fn sort_unsupported_flags_fall_back() {
        for pipe in [
            "sort -k1",
            "sort -t:",
            "sort -b",
            "sort -f",
            "sort -c",
            "sort -o out",
            "sort file",
            "sort --",
            "sort -",
            "sort -n file",
            "sort -n -k2",
            "sort -s",
            "sort -R",
        ] {
            assert_eq!(
                planned_pipeline(pipe, b"b\na\n").rows[0].status,
                RowStatus::Opaque,
                "expected fallback for {pipe}"
            );
        }
        for pipe in [
            "sort",
            "sort -n",
            "sort -r",
            "sort -u",
            "sort -nr",
            "sort -ru",
            "sort -nu",
            "sort -nru",
            "sort -u -r",
            "sort -n -n",
        ] {
            assert_eq!(
                planned_pipeline(pipe, b"b\na\n").rows[0].status,
                RowStatus::Supported,
                "expected supported for {pipe}"
            );
        }
        let (out, status) = run_candidate("sort", b"").expect("supported");
        assert_eq!(out, b"");
        assert_eq!(status, 0);
    }
    #[test]
    fn uniq_parity_matches_host() {
        let inputs: &[&[u8]] = &[
            b"a\na\nb\na\n",
            b"a\na\nb",
            b"a\na",
            b"abc",
            b"abc\n",
            b"",
            b"\n\n\na\n",
            b"a\0\nb\na\0\n",
            b"a\0b\na\0c\n",
            b"\0a\n\0b\n",
            b"a\0\n",
            b"a\0",
            b"\0\n",
            b"a\r\na\r\na\n",
            b"a\na \na\n",
            b"a\nb\na\nb\n",
            b"same\nsame\nsame\n",
        ];
        for input in inputs {
            assert_parity("uniq", input);
            assert_parity("uniq -c", input);
        }
        let many = b"dup\n".repeat(12345);
        assert_parity("uniq -c", &many);
        assert_parity("uniq -c", b"x\n".repeat(1000).as_slice());
    }

    #[test]
    fn wc_lines_parity_matches_host() {
        let inputs: &[&[u8]] = &[
            b"",
            b"abc",
            b"a\na\nb",
            b"\n\n",
            b"a\0\nb\n",
            b"a\r\nb\r\n",
            b"\0\0\0",
        ];
        for input in inputs {
            assert_parity("wc -l", input);
        }
        for count in [1_usize, 10, 100, 1000, 12_345] {
            let input = b"a\n".repeat(count);
            assert_parity("wc -l", &input);
        }
    }

    #[test]
    fn uniq_wc_pipeline_parity() {
        assert_parity("uniq | wc -l", b"a\na\nb\nc\nc\n");
        assert_parity("sort | uniq -c", b"b\na\nb\nc\na\n");
        assert_parity("sort -n | uniq -c", b"2 b\n2 a\n10\n-1\n");
        assert_parity("uniq -c | wc -l", b"a\na\nb\n");
        assert_parity("uniq -c | sort -nr", b"a\na\nb\nc\nc\nc\n");
    }

    #[test]
    fn uniq_wc_unsupported_forms_fall_back() {
        for pipe in [
            "uniq -d",
            "uniq -u",
            "uniq -i",
            "uniq -D",
            "uniq -c -d",
            "uniq -c -c",
            "uniq file",
            "uniq -c file",
            "uniq -",
            "uniq -cu",
            "wc",
            "wc -c",
            "wc -w",
            "wc -l -c",
            "wc -l -l",
            "wc -l file",
            "wc -",
        ] {
            assert_eq!(
                planned_pipeline(pipe, b"a\n").rows[0].status,
                RowStatus::Opaque,
                "expected fallback for {pipe}"
            );
        }
        for pipe in ["uniq", "uniq -c", "wc -l"] {
            assert_eq!(
                planned_pipeline(pipe, b"a\n").rows[0].status,
                RowStatus::Supported,
                "expected supported for {pipe}"
            );
        }
        let (out, status) = run_candidate("uniq", b"").expect("supported");
        assert_eq!(out, b"");
        assert_eq!(status, 0);
        let (_, status) = run_candidate("wc -l", b"").expect("supported");
        assert_eq!(status, 0);
    }
}
