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
    #[test]
    fn head_parity_matches_host() {
        let long = vec![b'x'; 200_000];
        let inputs: &[&[u8]] = &[
            b"",
            b"a",
            b"a\nb",
            b"a\nb\n",
            b"a\nb\nc\nd\n",
            b"\n\n\n",
            b"a\0b\nc\n",
            b"a\r\nb\r\n",
            long.as_slice(),
        ];
        for pipeline in [
            "head",
            "head -n 0",
            "head -n 1",
            "head -n 2",
            "head -n 3",
            "head -n 10",
            "head -n 010",
            "head -n 100",
            "head -n2",
            "head -n0",
            "head -n1",
        ] {
            for input in inputs {
                assert_parity(pipeline, input);
            }
        }
        let many = b"line\n".repeat(50_000);
        assert_parity("head -n 3", &many);
        assert_parity("head -n 0", &many);
        assert_parity("head", &many);
    }

    #[test]
    fn head_pipeline_and_early_stop_parity() {
        assert_parity("grep a | head -n 2", b"a1\nb\na2\na3\n");
        assert_parity("head -n 2 | wc -l", b"a\nb\nc\nd\n");
        assert_parity("sort | head -n 2", b"c\nb\na\n");
        assert_parity("head -n 0 | wc -l", b"a\nb\n");
        assert_parity("head -n 0 | sort", b"b\na\n");
        assert_parity("head -n 1 | head -n 1", b"a\nb\n");
        assert_parity("cat | head -n 2 | wc -l", b"a\nb\nc\n");
        let planned = planned_pipeline("head -n 2", b"a\nb\nc\n");
        assert_eq!(planned.rows[0].status, RowStatus::Supported);
    }

    #[test]
    fn head_zero_and_early_stop_unit_behavior() {
        use pipejoin_ir::StageOp;
        use pipejoin_ops::{Flow, build_operator};
        let mut head = build_operator(&StageOp::Window(pipejoin_ir::WindowSpec::Head { count: 2 }))
            .expect("operator");
        let mut sink = OutputWriter::with_capacity(Vec::new(), 16);
        let mut emitted = 0;
        let mut stops = 0;
        for line in [b"a".as_slice(), b"b", b"c", b"d"] {
            let record = pipejoin_ops::Record {
                bytes: line,
                terminated: true,
            };
            match head.push(record, &mut sink).expect("push") {
                Flow::Continue => emitted += 1,
                Flow::Stop => {
                    stops += 1;
                    break;
                }
            }
        }
        head.finish(&mut sink).expect("finish");
        assert_eq!(stops, 1);
        assert_eq!(emitted, 1);
        assert_eq!(sink.finish().expect("finish"), b"a\nb\n");
        let mut zero = build_operator(&StageOp::Window(pipejoin_ir::WindowSpec::Head { count: 0 }))
            .expect("operator");
        let mut sink = OutputWriter::with_capacity(Vec::new(), 16);
        let outcome = zero
            .push(
                pipejoin_ops::Record {
                    bytes: b"a",
                    terminated: true,
                },
                &mut sink,
            )
            .expect("push");
        assert_eq!(outcome, Flow::Stop);
        assert_eq!(sink.finish().expect("finish"), b"");
        assert_eq!(zero.status(), i32::from(cfg!(target_os = "macos")));
    }

    #[test]
    fn head_unsupported_forms_fall_back() {
        for pipe in [
            "head -n -1",
            "head -n +2",
            "head -c 5",
            "head -5",
            "head file",
            "head -n 2 file",
            "head --lines 2",
            "head -n",
            "head -n x",
            "head -n2x",
            "head -vn 1",
            "head -q",
            "head -n1 -n2",
            "head -n -- 1",
        ] {
            assert_eq!(
                planned_pipeline(pipe, b"a\nb\n").rows[0].status,
                RowStatus::Opaque,
                "expected fallback for {pipe}"
            );
        }
        for pipe in ["head", "head -n 0", "head -n 5", "head -n5", "head -n 010"] {
            assert_eq!(
                planned_pipeline(pipe, b"a\nb\n").rows[0].status,
                RowStatus::Supported,
                "expected supported for {pipe}"
            );
        }
    }
    #[test]
    fn tail_parity_matches_host() {
        let twelve = b"1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n".as_slice();
        let inputs: &[&[u8]] = &[
            b"",
            b"a",
            b"a\nb",
            b"a\nb\n",
            b"\n\n\n",
            b"a\0\nb\nc\0",
            b"a\r\nb\r\n",
            b"a\0b\nc\n",
        ];
        for input in inputs {
            assert_parity("tail", input);
            assert_parity("tail -n 1", input);
            assert_parity("tail -n 2", input);
            assert_parity("tail -n 3", input);
            assert_parity("tail -n 100", input);
        }
        for pipeline in [
            "tail",
            "tail -n 1",
            "tail -n1",
            "tail -n 2",
            "tail -n 12",
            "tail -n 100",
        ] {
            assert_parity(pipeline, twelve);
        }
        let many = b"line\n".repeat(50_000);
        assert_parity("tail -n 3", &many);
        assert_parity("tail", &many);
    }

    #[test]
    fn tail_pipeline_parity() {
        assert_parity("grep a | tail -n 2", b"a1\nb\na2\na3\n");
        assert_parity("sort | tail -n 2", b"c\nb\na\n");
        assert_parity("tail -n 2 | wc -l", b"a\nb\nc\nd\n");
        assert_parity("head -n 5 | tail -n 2", b"1\n2\n3\n4\n5\n6\n7\n");
        assert_parity("tail -n 3 | sort -r", b"c\nb\na\nd\n");
        assert_parity("uniq | tail -n 1", b"a\na\nb\nc\nc\n");
    }

    #[test]
    fn tail_unsupported_forms_fall_back() {
        for pipe in [
            "tail -n 0",
            "tail -n0",
            "tail -n 00",
            "tail -n 010",
            "tail -n 01",
            "tail -n 08",
            "tail -n 0x5",
            "tail -n -1",
            "tail -n +2",
            "tail +2",
            "tail -5",
            "tail -c 3",
            "tail file",
            "tail -n 2 file",
            "tail -f",
            "tail -q",
            "tail -n",
            "tail -n x",
            "tail -n2x",
            "tail --lines=2",
            "tail -n1 -n2",
        ] {
            assert_eq!(
                planned_pipeline(pipe, b"a\nb\n").rows[0].status,
                RowStatus::Opaque,
                "expected fallback for {pipe}"
            );
        }
        for pipe in ["tail", "tail -n 1", "tail -n1", "tail -n 10"] {
            assert_eq!(
                planned_pipeline(pipe, b"a\nb\n").rows[0].status,
                RowStatus::Supported,
                "expected supported for {pipe}"
            );
        }
        let (out, status) = run_candidate("tail -n 2", b"").expect("supported");
        assert_eq!(out, b"");
        assert_eq!(status, 0);
    }
    #[test]
    fn tr_translate_parity_matches_host() {
        let cases: &[(&str, &[u8])] = &[
            ("tr abc xyz", b"abcabc\n"),
            ("tr abc x", b"abcabc\n"),
            ("tr ab xyz", b"abc\n"),
            ("tr a-z A-Z", b"abcxyz\n"),
            ("tr a-z A-C", b"abcxyz\n"),
            (r"tr '\n' '|'", b"a\tb\nc\\d\n"),
            (r"tr '\\' '|'", b"a\\b\n"),
            (r"tr '\t' '_'", b"a\tb\n"),
            (r"tr '\r' '_'", b"a\rb\n"),
            (r"tr '\012' '|'", b"a\nb\n"),
            (r"tr '\101-\132' '\141-\172'", b"ABC123\n"),
            (r"tr a '\000'", b"a\0b\n"),
            (r"tr '\000' x", b"a\0b\n"),
            (r"tr x '\000'", b"axb\n"),
            (r"tr '\n' ' '", b"a\nb\n"),
            (r"tr x '\n'", b"axbxa"),
            (r"tr '\n' '\000'", b"a\nb\n"),
            ("tr aa XY", b"ab\n"),
            ("tr a- XY", b"a-b\n"),
            ("tr '' x", b"abc\n"),
            ("tr abc xyz", b""),
            ("tr abc xyz", b"abc"),
            ("tr a b", b"a\r\n"),
            ("tr a b", b"a\0x\n"),
            ("tr a b", b"a\xffb\n"),
            ("tr - x", b"a-b\n"),
            ("tr a -x", b"a-b\n"),
        ];
        for (pipeline, input) in cases {
            assert_parity(pipeline, input);
        }
        let binary: Vec<u8> = (0..=255_u8).collect();
        assert_parity("tr a-z A-Z", &binary);
        assert_parity(r"tr '\000' 'x'", &binary);
    }

    #[test]
    fn tr_delete_parity_matches_host() {
        let cases: &[(&str, &[u8])] = &[
            ("tr -d abc", b"abcabc\n"),
            (r"tr -d '\n'", b"a\nb\n"),
            (r"tr -d '\000'", b"a\0b\n"),
            ("tr -d a-z", b"abcXYZ\n"),
            ("tr -d ''", b"abc\n"),
            (r"tr -d '\\'", b"a\\b\n"),
            (r"tr -d '\t'", b"a\tb\n"),
            (r"tr -d '\101-\103'", b"ABCD\n"),
            ("tr -d -", b"a-b\n"),
            ("tr -d abc", b""),
            ("tr -d abc", b"abc"),
            ("tr -d abc", b"xyz"),
        ];
        for (pipeline, input) in cases {
            assert_parity(pipeline, input);
        }
        let binary: Vec<u8> = (0..=255_u8).collect();
        assert_parity(r"tr -d '\000'", &binary);
        assert_parity("tr -d a-z", &binary);
    }

    #[test]
    fn tr_squeeze_parity_matches_host() {
        let cases: &[(&str, &[u8])] = &[
            ("tr -s abc", b"aaabbbcca\n"),
            (r"tr -s '\n'", b"a\n\nb\n\n\nc\n"),
            ("tr -s a", b"aa\naa\n"),
            ("tr -s ' \t'", b"a   b\t\tc\n"),
            (r"tr -s '\000'", b"a\0\0b\n"),
            ("tr -s a-c", b"aaabbbcccabc\n"),
            ("tr -s -", b"a--b---c\n"),
            ("tr -s ''", b"abc\n"),
            ("tr -s a", b""),
            ("tr -s a", b"aa"),
            ("tr -s a", b"a\r\na\r\n"),
            ("tr -s a", b"a\xffa\xffa\n"),
        ];
        for (pipeline, input) in cases {
            assert_parity(pipeline, input);
        }
        let binary: Vec<u8> = (0..=255_u8).collect();
        assert_parity("tr -s a-z", &binary);
        assert_parity(r"tr -s '\000'", &binary);
    }

    #[test]
    fn tr_pipeline_record_boundary_parity() {
        assert_parity("tr a-z A-Z | grep A", b"abc\nA\nzzz\n");
        assert_parity("tr '\\n' ' ' | wc -l", b"a\nb\n");
        assert_parity("tr a '\\n' | grep b", b"aba\n");
        assert_parity("tr -d '\\n' | sort", b"b\na\n");
        assert_parity("tr -d '\\n' | wc -l", b"a\nb\n");
        assert_parity("tr a '\\n' | wc -l", b"aba\n");
        assert_parity("tr a '\\n' | sort", b"cba\n");
        assert_parity("tr -s a | uniq", b"aaa\naab\n");
        assert_parity("tr x '\\000' | grep -a y", b"x y\n");
    }

    #[test]
    fn tr_property_lowering_and_fallbacks() {
        let nuls = planned_pipeline("tr x '\\000' | grep a", b"x\n");
        assert_eq!(nuls.rows[0].status, RowStatus::Supported);
        assert_eq!(nuls.rows[1].status, RowStatus::Opaque);
        assert_eq!(
            nuls.rows[1].fallback_note.as_deref(),
            Some("profile fallback")
        );
        let nuls_awk = planned_pipeline("tr x '\\000' | awk '{print $1}'", b"x\n");
        assert_eq!(nuls_awk.rows[1].status, RowStatus::Opaque);
        for pipeline in [
            "tr -d '\\000' | grep a",
            "tr -s a | grep a",
            "tr x y | awk '{print $1}'",
        ] {
            let planned = planned_pipeline(pipeline, b"a\n");
            assert!(
                planned
                    .rows
                    .iter()
                    .all(|row| row.status != RowStatus::Opaque),
                "unexpected fallback for {pipeline}"
            );
        }
        for pipe in [
            "tr -c a x",
            "tr -C a x",
            "tr -t a x",
            "tr -ds a",
            "tr -s -d a",
            "tr '[:space:]' x",
            "tr '[=a=]' x",
            "tr 'a' 'b' c",
            "tr -d a b",
            "tr 'c-a' x",
            "tr '\\400' x",
            "tr '\\x41' Z",
            "tr 'a\\' x",
            "tr 'a--' XYZ",
            "tr -- a x",
            "tr -a XY",
            "tr -d -a",
            "tr 'a' ''",
        ] {
            assert_eq!(
                planned_pipeline(pipe, b"a\n").rows[0].status,
                RowStatus::Opaque,
                "expected fallback for {pipe}"
            );
        }
    }
    #[test]
    fn sed_range_parity_matches_host() {
        let cases: &[(&str, &[u8])] = &[
            ("sed -n '1p'", b"a\nb\nc\n"),
            ("sed -n '2p'", b"a\nb\nc\n"),
            ("sed -n '2,3p'", b"a\nb\nc\nd\n"),
            ("sed -n '2,2p'", b"a\nb\nc\n"),
            ("sed -n '1,10p'", b"a\nb\n"),
            ("sed -n '3,5p'", b"a\nb\n"),
            ("sed -n '1p'", b""),
            ("sed -n '1p'", b"\n"),
            ("sed -n '2,3p'", b"\n\n\n"),
            ("sed -n '1p'", b"a"),
            ("sed -n '2p'", b"a\nb"),
            ("sed -n '2,3p'", b"a\nb\nc"),
            ("sed -n '1p'", b"a\0b\nc\n"),
            ("sed -n '2p'", b"a\0b\nc\n"),
            ("sed -n '2p'", b"a\nb\0c"),
            ("sed -n '1,2p'", b"a\r\nb\r\n"),
            ("sed -n '5,5p'", b"1\n2\n3\n4\n5\n6\n"),
            ("sed -n '01p'", b"a\nb\n"),
            ("sed -n '2,3p'", b"a\0b\nc\nd\n"),
        ];
        for (pipeline, input) in cases {
            assert_parity(pipeline, input);
        }
        let long = vec![b'x'; 200_000];
        assert_parity("sed -n '1p'", &long);
    }

    #[test]
    fn sed_pipeline_parity() {
        assert_parity("grep a | sed -n '1p'", b"a1\nb\na2\n");
        assert_parity("sed -n '1,2p' | sort -r", b"c\nb\na\n");
        assert_parity("sed -n '2,3p' | wc -l", b"1\n2\n3\n4\n");
        assert_parity("head -n 3 | sed -n '2,2p'", b"1\n2\n3\n4\n");
        assert_parity("sed -n '1p' | sed -n '1p'", b"a\nb\n");
        assert_parity("uniq | sed -n '2,3p'", b"a\na\nb\nc\nc\nd\n");
    }

    #[test]
    fn sed_unsupported_forms_fall_back() {
        for pipe in [
            "sed -n '2,1p'",
            "sed -n '0p'",
            "sed -n '0,2p'",
            "sed -n '1,$p'",
            "sed -n '2p;3p'",
            "sed -n '/x/p'",
            "sed 's/a/b/'",
            "sed -n 's/a/b/p'",
            "sed -n -e '2p'",
            "sed -e '2p'",
            "sed -n '2p' file",
            "sed -i -n '2p'",
            "sed -n 'p'",
            "sed -n '2'",
            "sed -n '2,3'",
            "sed -n '2P'",
            "sed -ne '2p'",
            "sed '2p'",
            "sed -n '1,2,3p'",
        ] {
            assert_eq!(
                planned_pipeline(pipe, b"a\nb\n").rows[0].status,
                RowStatus::Opaque,
                "expected fallback for {pipe}"
            );
        }
        for pipe in [
            "sed -n '1p'",
            "sed -n '2p'",
            "sed -n '2,3p'",
            "sed -n '2,2p'",
            "sed -n '01p'",
        ] {
            assert_eq!(
                planned_pipeline(pipe, b"a\nb\n").rows[0].status,
                RowStatus::Supported,
                "expected supported for {pipe}"
            );
        }
    }
    #[test]
    fn jq_path_and_stream_parity() {
        let cases: &[(&str, &[u8])] = &[
            ("jq -r '.a'", b"{\"a\":1}\n{\"a\":2}\n"),
            ("jq -r '.a'", b"{\"a\":1}{\"a\":2}"),
            ("jq -r '.a'", b"{\"a\":1} {\"a\":2}"),
            ("jq -r '.a'", b"{\n  \"a\": [\n    1,\n    2\n  ]\n}\n"),
            ("jq -r '.a'", b"  \n\t\r\n "),
            ("jq -r '.a'", b""),
            ("jq -r '.a'", b"{\"b\":1}\n"),
            ("jq -r '.a'", b"null\n"),
            ("jq -r '.a'", b"{\"a\":true}\n"),
            ("jq -r '.a'", b"{\"a\":false}\n"),
            ("jq -r '.a'", b"{\"a\":null}\n"),
            ("jq -r '.a.b'", b"{\"a\":{}}\n"),
            ("jq -r '.a.b'", b"{\"a\":null}\n"),
            ("jq -r '.a.b'", b"{\"a\":{\"b\":2}}\n"),
            ("jq -r '.a.b'", b"{\"a\":{\"c\":2}}\n"),
            ("jq -r '.a.b'", b"{\"a\":{\"b\":{\"c\":3}}}\n"),
            ("jq -r '.a'", b"{\"a\":1}\n5\n{\"a\":3}\n"),
            ("jq -r '.a'", b"{\"a\":1}\n5\n"),
            ("jq -r '.a'", b"5\n{\"a\":1}\n"),
            ("jq -r '.a'", b"5\n6\n"),
            ("jq -r '.a'", b"5\n{\"a\":1}\n6\n"),
            ("jq -r '.a.b'", b"{\"a\":5}\n{\"a\":{\"b\":1}}\n"),
            ("jq -r '.a.b'", b"{\"a\":\"s\"}\n"),
            ("jq -r '.a.b'", b"{\"a\":[1]}\n"),
            ("jq -r '.a'", b"true\n"),
            ("jq -r '.a'", b"\"x\"\n"),
            ("jq -r '.a'", b"[1,2]\n"),
            ("jq -r '.a'", b"1{\"a\":2}"),
            ("jq -r '.a'", b"{\"a\":1}1"),
            ("jq -r '.a'", b"{\"a\":1}[1]"),
            ("jq -r '.a'", b"{\"a\":1}\"x\""),
            ("jq -r '.a'", b"{\"a\":1} true"),
            ("jq -r '.a'", b"{\"a\":1}\n{\"b\":2}\n"),
            ("jq -r '.a'", b"{\"a\":{\"z\":1,\"m\":2,\"a\":3}}\n"),
            ("jq -r '.a'", b"{\"a\":{\"b\":1,\"b\":2}}\n"),
            ("jq -r '.a'", b"{\"a\":1,\"a\":2}\n"),
            ("jq -r '.a.b'", b"{\"a\":{\"b\":1,\"b\":2}}\n"),
        ];
        for (pipeline, input) in cases {
            assert_parity(pipeline, input);
        }
    }

    fn jq_nested_arrays(depth: usize) -> Vec<u8> {
        let mut out = vec![b'['; depth];
        out.push(b'1');
        out.extend(std::iter::repeat_n(b']', depth));
        out
    }

    fn jq_object_wrapping_arrays(depth: usize) -> Vec<u8> {
        let mut out = b"{\"a\":".to_vec();
        out.extend_from_slice(&jq_nested_arrays(depth));
        out.push(b'}');
        out
    }

    fn jq_nested_objects(depth: usize) -> Vec<u8> {
        let mut out = Vec::new();
        for _ in 0..depth {
            out.extend_from_slice(b"{\"a\":");
        }
        out.push(b'1');
        out.extend(std::iter::repeat_n(b'}', depth));
        out
    }

    fn jq_arrays_around_empty_object(depth: usize) -> Vec<u8> {
        let mut out = vec![b'['; depth];
        out.extend_from_slice(b"{}");
        out.extend(std::iter::repeat_n(b']', depth));
        out
    }

    #[test]
    fn jq_depth_limits_match_host_jq_stack_slots() {
        let mut cases: Vec<Vec<u8>> = Vec::new();
        for depth in [255usize, 256, 257] {
            cases.push(jq_nested_arrays(depth));
        }
        for depth in [253usize, 254, 255] {
            cases.push(jq_object_wrapping_arrays(depth));
        }
        for depth in [127usize, 128, 129] {
            cases.push(jq_nested_objects(depth));
        }
        for depth in [254usize, 255, 256] {
            cases.push(jq_arrays_around_empty_object(depth));
        }
        let mut mixed = b"{\"a\":".to_vec();
        mixed.extend_from_slice(&jq_object_wrapping_arrays(252));
        cases.push(mixed);
        let mut prefix = b"{\"a\":1}\n".to_vec();
        prefix.extend_from_slice(&jq_nested_arrays(257));
        cases.push(prefix);
        let mut deep = vec![b'['; 20_000];
        deep.push(b'1');
        deep.extend(std::iter::repeat_n(b']', 20_000));
        cases.push(deep);
        for input in cases {
            assert_parity("jq -r '.a'", &input);
        }
    }

    #[test]
    fn jq_bom_and_invalid_utf8_match_host_jq() {
        let bom_cases: &[&[u8]] = &[
            b"\xef\xbb\xbf{\"a\":1}\n",
            b"\xef\xbb\xbf",
            b"\xef\xbb\xbf\n",
            b"\xef\xbb\xbf  {\"a\":1}\n",
            b" \xef\xbb\xbf{\"a\":1}\n",
            b"\xef\xbb\xbf\xef\xbb\xbf{\"a\":1}\n",
            b"{\"a\":1}\n\xef\xbb\xbf{\"a\":2}\n",
            b"{\"a\":\"\xef\xbb\xbf\"}\n",
            b"\xef\xbb\xbf{\"a\":1}{\"a\":2}\n",
        ];
        for input in bom_cases {
            assert_parity("jq -r '.a'", input);
        }
        let vectors: &[&[u8]] = &[
            b"\xff",
            b"\xe2\x82",
            b"\xc0\xaf",
            b"\xf0\x9f\x41",
            b"\xf0\x9f\x41\x42",
            b"\xf0\x80\x80\x80",
            b"\xed\xa0\x80",
            b"\xe0\x80\x80",
            "é😀".as_bytes(),
            b"\xf0\xc3\xa9",
            b"\xf0\xc3\xa9\x41",
            b"\xff\xc2",
            b"\x80\x80",
        ];
        for raw in vectors {
            let mut input = b"{\"a\":\"".to_vec();
            input.extend_from_slice(raw);
            input.extend_from_slice(b"\"}\n");
            assert_parity("jq -r '.a'", &input);
        }
        assert_parity("jq -r '.a'", b"{\"\xff\":1}\n");
        for input in [
            b"{\"a\":\"\xff\",}".as_slice(),
            b"{\"a\":\"\\udc00\",}".as_slice(),
            b"{\"a\":1e309,}".as_slice(),
        ] {
            assert_parity("jq -r '.a'", input);
        }
    }

    #[test]
    fn jq_special_literals_match_host_jq() {
        let accepted = [
            "nan",
            "NaN",
            "NAN",
            "-NaN",
            "+NaN",
            "nan1",
            "NAN123",
            "+nan1",
            "-NaN9",
            "nan01",
            "inf",
            "-inf",
            "+inf",
            "Infinity",
            "INFINITY",
            "+Infinity",
            "-Infinity",
            "+infinity",
            "infinity",
        ];
        for literal in accepted {
            let nested = format!("{{\"a\":{literal}}}\n");
            assert_parity("jq -r '.a'", nested.as_bytes());
            let root = format!("{literal}\n");
            assert_parity("jq -r '.a'", root.as_bytes());
        }
        for input in [
            b"{\"a\":{\"b\":NaN}}\n".as_slice(),
            b"{\"a\":{\"b\":Infinity}}\n".as_slice(),
            b"{\"a\":{\"b\":-Infinity}}\n".as_slice(),
            b"{\"a\":[NaN,Infinity,-Infinity]}\n".as_slice(),
            b"{\"a\":NaN}\n".as_slice(),
        ] {
            assert_parity("jq -r '.a'", input);
        }
        assert_parity("jq -r '.a.b'", b"{\"a\":NaN}\n");
        for rejected in [
            "nanx",
            "nan-1",
            "nan.5",
            "inf1",
            "infinity1",
            "+inf1",
            "-inf9",
        ] {
            let nested = format!("{{\"a\":{rejected}}}\n");
            assert_parity("jq -r '.a'", nested.as_bytes());
        }
        for input in [
            b"{\"a\":NaN,}\n".as_slice(),
            b"{\"a\":Infinity \"b\":1}\n".as_slice(),
        ] {
            assert_parity("jq -r '.a'", input);
        }
    }

    #[test]
    fn jq_parse_errors_match_host_stdout_and_status() {
        let cases: &[(&str, &[u8])] = &[
            ("jq -r '.a'", b"{\"a\":}\n"),
            ("jq -r '.a'", b"{\"a\":1}\n{\"a\":}\n{\"a\":3}\n"),
            ("jq -r '.a'", b"{\"a\":1}\nxyz\n{\"a\":3}\n"),
            ("jq -r '.a'", b"{\"a\":1}\n{\"a\":"),
            ("jq -r '.a'", b"tru\n"),
            ("jq -r '.a'", b"{\"a\":1} xyz\n"),
            ("jq -r '.a'", b"{\"a\":1}x"),
            ("jq -r '.a'", b"truefalse"),
            ("jq -r '.a'", b"nullnull"),
            ("jq -r '.a'", b"{\"a\":1,}\n"),
            ("jq -r '.a'", b"{a:1}\n"),
            ("jq -r '.a'", b"{\"a\" 1}\n"),
            ("jq -r '.a'", b"{\"a\":tru}\n"),
            ("jq -r '.a'", b"{\"a\":\"\\q\"}\n"),
            ("jq -r '.a'", b"{\"a\":\"unterminated}\n"),
            ("jq -r '.a'", b"{\"a\":1e}\n"),
            ("jq -r '.a'", b"{\"a\":1e+}\n"),
            ("jq -r '.a'", b"{\"a\":\"\\ud800\"}\n"),
            ("jq -r '.a'", b"{\"a\":\"\\ud83d\"}\n"),
            ("jq -r '.a'", b"{\"a\":-}\n"),
            ("jq -r '.a'", b"{}{\n"),
            ("jq -r '.a'", b"{\"a\":1}\x0b{\"a\":2}"),
            ("jq -r '.a'", b"{\"a\":1}\x0c"),
        ];
        for (pipeline, input) in cases {
            assert_parity(pipeline, input);
        }
    }

    #[test]
    fn jq_strings_unicode_and_nul_parity() {
        let cases: &[(&str, &[u8])] = &[
            ("jq -r '.a'", b"{\"a\":\"x\\ny\\tz\\r\\b\\f\\/\\\\\\\"\\u0041\\u00e9\\u0000\\ud83d\\ude00\"}\n"),
            ("jq -r '.a'", b"{\"a\":\"\"}\n"),
            ("jq -r '.a'", b"{\"a\":\"x\\ny\"}\n"),
            ("jq -r '.a'", b"{\"a\":\"\\u0000\\u001f\"}\n"),
            ("jq -r '.a'", b"{\"a\":\"x\\u007fy\\u0085z\"}\n"),
            ("jq -r '.a'", b"{\"a\":\"\\udc00\"}\n"),
            ("jq -r '.a'", b"{\"a\":\"x\\ny\"}\n{\"a\":\"z\"}\n"),
            ("jq -r '.a'", b"{\"a\":{\"s\":\"a\\u0001b\\u001fc\\bd\\fe\\u007ff\\u0000g\\/h\\\"i\\\\j\\u00e9k\"}}\n"),
            ("jq -r '.a'", b"{\"a\":{\"k\\u00e9y\":\"v\\u00e9\",\"emoji\":\"\\ud83d\\ude00\"}}\n"),
            ("jq -r '.a'", b"{\"a\":[\"\\u0000\",\"x\\ny\",\"\\u007f\"]}\n"),
            ("jq -r '.a'", b"{\"a\":{}}\n"),
            ("jq -r '.a'", b"{\"a\":[]}\n"),
            ("jq -r '.a'", b"{\"a\":{\"b\":{},\"c\":[]}}\n"),
        ];
        for (pipeline, input) in cases {
            assert_parity(pipeline, input);
        }
    }

    #[test]
    fn jq_number_formatting_parity() {
        let numbers = [
            "1.00",
            "1e3",
            "1E+3",
            "1e+03",
            "1e-3",
            "1.0e3",
            "1.0e-3",
            "123.45e2",
            "12300e-2",
            "0.0010",
            "0.000001",
            "0.0000001",
            "0.0000000",
            "0.00000000",
            "0e0",
            "0e-7",
            "0.00e-7",
            "-0e0",
            "-0.00",
            "10.00e-2",
            "100e-2",
            "100e+0",
            "1e0",
            "1e1",
            "1e-1",
            "1e-5",
            "1e-6",
            "1e-7",
            "123456789012345678901234567890e-5",
            "9.999999999999999999e10",
            "-1e3",
            "1e+308",
            "1e309",
            "1e-400",
            "1.234567890123456789",
            "1e999999999",
            "0.1",
            "0.10",
            "1.2e+3",
            "1.20e+3",
            "120e-2",
            "120e-3",
            "12345e2",
            "10e1",
            "0.000000",
            "-0.0000000",
        ];
        for number in numbers {
            let data = format!("{{\"a\":{number}}}\n");
            assert_parity("jq -r '.a'", data.as_bytes());
        }
        assert_parity(
            "jq -r '.a'",
            b"{\"a\":{\"n\":[1.00,1e3,1e-3,0.0000001,-0,1e309]}}\n",
        );
        assert_parity("jq -r '.a'", b"{\"a\":123456789012345678901234567890}\n");
    }

    #[test]
    fn jq_pipeline_and_lowering_behavior() {
        assert_parity("jq -r '.a' | grep -a x", b"{\"a\":\"x\\u0000y\"}\n");
        assert_parity(
            "jq -r '.a' | grep -a x",
            b"{\"a\":\"line1\\nx\\nline2\"}\n{\"a\":\"nope\"}\n",
        );
        assert_parity(
            "jq -r '.a' | sort",
            b"{\"a\":\"b\"}\n{\"a\":\"a\"}\n{\"a\":\"c\"}\n",
        );
        assert_parity("jq -r '.a' | wc -l", b"{\"a\":\"x\\ny\"}\n{\"a\":\"z\"}\n");
        assert_parity(
            "jq -r '.a' | head -n 1",
            b"{\"a\":1}\n{\"a\":2}\n{\"a\":3}\n",
        );
        assert_parity(
            "jq -r '.a' | jq -r '.b'",
            b"{\"a\":{\"b\":1}}\n{\"a\":{\"b\":2}}\n",
        );
        assert_parity("jq -r '.a' | grep -a b", b"{\"a\":{\"b\":1,\"c\":2}}\n");

        let planned = planned_pipeline("jq -r '.a' | grep x", b"{\"a\":1}\n");
        assert_eq!(planned.rows[0].status, RowStatus::Supported);
        assert_eq!(planned.rows[1].status, RowStatus::Opaque);
        assert_eq!(
            planned.rows[1].fallback_note.as_deref(),
            Some("profile fallback")
        );
        let planned_awk = planned_pipeline("jq -r '.a' | awk '{print $1}'", b"{\"a\":1}\n");
        assert_eq!(planned_awk.rows[1].status, RowStatus::Opaque);
        let planned_a = planned_pipeline("jq -r '.a' | grep -a x", b"{\"a\":1}\n");
        assert!(
            planned_a
                .rows
                .iter()
                .all(|row| row.status != RowStatus::Opaque)
        );
        let planned_sort = planned_pipeline("jq -r '.a' | sort", b"{\"a\":1}\n");
        assert!(
            planned_sort
                .rows
                .iter()
                .all(|row| row.status != RowStatus::Opaque)
        );
    }

    #[test]
    fn jq_unsupported_filter_forms_fall_back() {
        for pipe in [
            "jq '.a'",
            "jq -rc '.a'",
            "jq --raw-output '.a'",
            "jq -r -- '.a'",
            "jq -r '.'",
            "jq -r '..a'",
            "jq -r '.a.'",
            "jq -r '.a-b'",
            "jq -r '.a[0]'",
            "jq -r '.a[]'",
            "jq -r '.a | .b'",
            "jq -r '.a?'",
            "jq -r '.a,.b'",
            "jq -r '$x'",
            "jq -r '.a' file",
            "jq -r '.a' '.b'",
            "jq -r '.1a'",
            "jq -r '.a b'",
        ] {
            assert_eq!(
                planned_pipeline(pipe, b"{\"a\":1}\n").rows[0].status,
                RowStatus::Opaque,
                "expected fallback for {pipe}"
            );
        }
        for pipe in [
            "jq -r '.a'",
            "jq -r '.a.b'",
            "jq -r '._x'",
            "jq -r '.A1_b'",
            "jq -r .a.b",
        ] {
            assert_eq!(
                planned_pipeline(pipe, b"{\"a\":{\"b\":1}}\n").rows[0].status,
                RowStatus::Supported,
                "expected supported for {pipe}"
            );
        }
        let (out, status) = run_candidate("jq -r '.a'", b"").expect("supported");
        assert_eq!(out, b"");
        assert_eq!(status, 0);
    }
}
