//! Differential parity harness: live host oracle, seeded fuzzing, jobs matrix, explain paths.

use std::fmt::Write as _;
use std::io::Write as _;
use std::os::unix::fs::symlink;
use std::os::unix::process::ExitStatusExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

mod support;

#[cfg_attr(not(feature = "parity-corpus"), allow(dead_code))]
#[path = "parity_corpus/mod.rs"]
mod parity_corpus;

use support::{BoundedOutput, run_bounded, run_bounded_closing_fds, spawn_fifo_writer};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

const LOCALE_KEYS: [&str; 5] = ["LC_ALL", "LC_CTYPE", "LC_COLLATE", "LC_NUMERIC", "LANG"];
const CLEAR_ENV: [&str; 4] = [
    "PJ_DISABLE",
    "PIPEJOIN_JIT_FORCE_FAIL",
    "BASH_ENV",
    "SHELLOPTS",
];
const DEFAULT_SEED: u64 = 0x504A_5041_5249_5459;
const DEFAULT_CASES: usize = 16;
const PARALLEL_THRESHOLD_BYTES: usize = 8 * 1024 * 1024;

fn temp_dir(tag: &str) -> PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("pj-parity-{tag}-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mk dir");
    dir
}

fn shell_quote_path(path: &Path) -> String {
    pipejoin_cli::shell_single_quote(path.to_str().expect("utf8 path"))
}

fn env_usize(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

fn parity_seed() -> u64 {
    let Some(raw) = std::env::var("PJ_PARITY_SEED").ok() else {
        return DEFAULT_SEED;
    };
    let trimmed = raw.trim();
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        u64::from_str_radix(hex, 16).unwrap_or(DEFAULT_SEED)
    } else {
        trimmed.parse().unwrap_or(DEFAULT_SEED)
    }
}

struct Ctx {
    dir: PathBuf,
    cache: PathBuf,
    pj: PathBuf,
    pj_sh: PathBuf,
    pj_bash: PathBuf,
    seed: u64,
}

impl Ctx {
    fn new(tag: &str) -> Self {
        let dir = temp_dir(tag);
        let cache = dir.join("cache");
        std::fs::create_dir_all(&cache).expect("cache");
        let pj = PathBuf::from(env!("CARGO_BIN_EXE_pj"));
        let pj_sh = dir.join("pj-sh");
        let pj_bash = dir.join("pj-bash");
        symlink(&pj, &pj_sh).expect("symlink pj-sh");
        symlink(&pj, &pj_bash).expect("symlink pj-bash");
        Self {
            dir,
            cache,
            pj,
            pj_sh,
            pj_bash,
            seed: parity_seed(),
        }
    }
}

impl Drop for Ctx {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn apply_env(command: &mut Command, cache: &Path, envs: &[(&str, &str)]) {
    for key in LOCALE_KEYS {
        command.env_remove(key);
    }
    for key in CLEAR_ENV {
        command.env_remove(key);
    }
    command.env("LC_ALL", "C");
    command.env("PIPEJOIN_CACHE_DIR", cache);
    for (key, value) in envs {
        command.env(key, value);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Jobs {
    Default,
    One,
    Four,
}

impl Jobs {
    fn apply(self, command: &mut Command) {
        match self {
            Self::Default => {}
            Self::One => {
                command.args(["--jobs", "1"]);
            }
            Self::Four => {
                command.args(["--jobs", "4"]);
            }
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::One => "jobs=1",
            Self::Four => "jobs=4",
        }
    }
}

fn run_file_command(mut command: Command, stdin: Option<&[u8]>) -> Output {
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(data) = stdin {
        command.stdin(Stdio::piped());
        let mut child = command.spawn().expect("spawn");
        let pipe = child.stdin.take().expect("stdin");
        let owned = data.to_vec();
        let writer = std::thread::spawn(move || {
            let mut pipe = pipe;
            let _ = pipe.write_all(&owned);
        });
        let output = child.wait_with_output().expect("wait");
        let _ = writer.join();
        return output;
    }
    command.stdin(Stdio::null());
    command.output().expect("output")
}

fn candidate_command(ctx: &Ctx, pipeline: &str, jobs: Jobs, envs: &[(&str, &str)]) -> Command {
    let mut command = Command::new(&ctx.pj);
    jobs.apply(&mut command);
    command.arg("--").arg(pipeline);
    apply_env(&mut command, &ctx.cache, envs);
    command
}

fn host_command(pipeline: &str, cache: &Path, envs: &[(&str, &str)]) -> Command {
    let mut command = Command::new("/bin/sh");
    command.arg("-c").arg(pipeline);
    apply_env(&mut command, cache, envs);
    command
}

fn candidate_file(ctx: &Ctx, pipeline: &str, jobs: Jobs, envs: &[(&str, &str)]) -> Output {
    run_file_command(candidate_command(ctx, pipeline, jobs, envs), None)
}

fn host_file(pipeline: &str, cache: &Path, envs: &[(&str, &str)]) -> Output {
    run_file_command(host_command(pipeline, cache, envs), None)
}

fn candidate_pipe(
    ctx: &Ctx,
    pipeline: &str,
    jobs: Jobs,
    input: &[u8],
    envs: &[(&str, &str)],
) -> Output {
    run_file_command(candidate_command(ctx, pipeline, jobs, envs), Some(input))
}

fn host_pipe(pipeline: &str, cache: &Path, input: &[u8], envs: &[(&str, &str)]) -> Output {
    run_file_command(host_command(pipeline, cache, envs), Some(input))
}

fn program_pipe(
    program: &Path,
    args: &[&str],
    cache: &Path,
    input: &[u8],
    envs: &[(&str, &str)],
) -> Output {
    let mut command = Command::new(program);
    command.args(args);
    apply_env(&mut command, cache, envs);
    run_file_command(command, Some(input))
}

fn exit_code(output: &Output) -> i32 {
    output
        .status
        .code()
        .or_else(|| output.status.signal().map(|signal| 128 + signal))
        .unwrap_or(1)
}

fn escape_bytes(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    for &byte in bytes {
        match byte {
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            b'\\' => out.push_str("\\\\"),
            0x20..=0x7e => out.push(char::from(byte)),
            other => {
                let _ = write!(out, "\\x{other:02x}");
            }
        }
    }
    out
}

fn diff_window(candidate: &[u8], host: &[u8]) -> String {
    let common = candidate.len().min(host.len());
    let first = (0..common)
        .find(|&index| candidate[index] != host[index])
        .unwrap_or(common);
    let start = first.saturating_sub(16);
    let cand_end = (first + 48).min(candidate.len());
    let host_end = (first + 48).min(host.len());
    format!(
        "first_diff={first} candidate_len={} host_len={}\ncandidate[{}..{}]={}\nhost[{}..{}]={}",
        candidate.len(),
        host.len(),
        start,
        cand_end,
        escape_bytes(&candidate[start..cand_end]),
        start,
        host_end,
        escape_bytes(&host[start..host_end])
    )
}

struct CaseInfo<'a> {
    id: &'a str,
    mode: &'a str,
    pipeline: &'a str,
    input: &'a str,
    seed: u64,
}

fn mismatch_message(candidate: &Output, host: &Output, case: &CaseInfo<'_>) -> Option<String> {
    let cand_status = exit_code(candidate);
    let host_status = exit_code(host);
    if candidate.stdout == host.stdout && cand_status == host_status {
        return None;
    }
    Some(format!(
        "PARITY MISMATCH\nseed={}\ncase={}\nmode={}\npipeline={}\ninput={}\ncandidate_status={}\nhost_status={}\n{}",
        case.seed,
        case.id,
        case.mode,
        case.pipeline,
        case.input,
        cand_status,
        host_status,
        diff_window(&candidate.stdout, &host.stdout)
    ))
}

fn assert_match(candidate: &Output, host: &Output, case: &CaseInfo<'_>) {
    if let Some(message) = mismatch_message(candidate, host, case) {
        panic!("{message}");
    }
}

struct Rng {
    state: u64,
}

impl Rng {
    fn new(seed: u64) -> Self {
        Self {
            state: seed ^ 0x9E37_79B9_7F4A_7C15,
        }
    }

    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.state;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }

    fn below(&mut self, bound: usize) -> usize {
        if bound == 0 {
            return 0;
        }
        let modulus = u64::try_from(bound).unwrap_or(u64::MAX);
        usize::try_from(self.next() % modulus).unwrap_or(0)
    }

    fn range(&mut self, low: usize, high: usize) -> usize {
        low + self.below(high.saturating_sub(low).max(1))
    }

    fn choose<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

#[derive(Clone)]
struct InputFixture {
    id: String,
    files: Vec<Vec<u8>>,
}

impl InputFixture {
    fn single(id: &str, bytes: &[u8]) -> Self {
        Self {
            id: id.to_owned(),
            files: vec![bytes.to_vec()],
        }
    }

    fn combined(&self) -> Vec<u8> {
        let total: usize = self.files.iter().map(Vec::len).sum();
        let mut out = Vec::with_capacity(total);
        for file in &self.files {
            out.extend_from_slice(file);
        }
        out
    }
}

#[derive(Clone)]
enum Forms {
    Core(String),
    Explicit { file: String, pipe: String },
}

#[derive(Clone)]
struct Case {
    id: String,
    input: InputFixture,
    forms: Forms,
    wrapper_smoke: bool,
}

fn core_case(id: &str, input: &InputFixture, core: &str) -> Case {
    Case {
        id: id.to_owned(),
        input: input.clone(),
        forms: Forms::Core(core.to_owned()),
        wrapper_smoke: false,
    }
}

fn smoke_case(id: &str, input: &InputFixture, core: &str) -> Case {
    Case {
        id: id.to_owned(),
        input: input.clone(),
        forms: Forms::Core(core.to_owned()),
        wrapper_smoke: true,
    }
}

fn explicit_case(id: &str, input: &InputFixture, file: &str, pipe: &str) -> Case {
    Case {
        id: id.to_owned(),
        input: input.clone(),
        forms: Forms::Explicit {
            file: file.to_owned(),
            pipe: pipe.to_owned(),
        },
        wrapper_smoke: false,
    }
}

fn write_case_files(case_dir: &Path, files: &[Vec<u8>]) -> String {
    std::fs::create_dir_all(case_dir).expect("case dir");
    let mut quoted = Vec::with_capacity(files.len());
    for (index, bytes) in files.iter().enumerate() {
        let path = case_dir.join(format!("input-{index}"));
        std::fs::write(&path, bytes).expect("write input file");
        quoted.push(shell_quote_path(&path));
    }
    quoted.join(" ")
}

fn sanitize_id(id: &str) -> String {
    id.chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

fn forms_for_case(ctx: &Ctx, case: &Case) -> (String, String, Vec<u8>) {
    let quoted_files = write_case_files(
        &ctx.dir.join("cases").join(sanitize_id(&case.id)),
        &case.input.files,
    );
    match &case.forms {
        Forms::Core(core) => (
            format!("cat {quoted_files} | {core}"),
            core.clone(),
            case.input.combined(),
        ),
        Forms::Explicit { file, pipe } => (
            file.replace("{FILES}", &quoted_files),
            pipe.clone(),
            case.input.combined(),
        ),
    }
}

fn run_case(ctx: &Ctx, case: &Case) {
    let (file_pipeline, pipe_pipeline, pipe_bytes) = forms_for_case(ctx, case);
    let host_file_out = host_file(&file_pipeline, &ctx.cache, &[]);
    let cand_file_out = candidate_file(ctx, &file_pipeline, Jobs::Default, &[]);
    let file_info = CaseInfo {
        id: &case.id,
        mode: "regular-file",
        pipeline: &file_pipeline,
        input: &case.input.id,
        seed: ctx.seed,
    };
    assert_match(&cand_file_out, &host_file_out, &file_info);
    let host_pipe_out = host_pipe(&pipe_pipeline, &ctx.cache, &pipe_bytes, &[]);
    let cand_pipe_out = candidate_pipe(ctx, &pipe_pipeline, Jobs::Default, &pipe_bytes, &[]);
    let pipe_info = CaseInfo {
        id: &case.id,
        mode: "pipe",
        pipeline: &pipe_pipeline,
        input: &case.input.id,
        seed: ctx.seed,
    };
    assert_match(&cand_pipe_out, &host_pipe_out, &pipe_info);
    if case.wrapper_smoke {
        for (label, wrapper) in [("pj-sh", &ctx.pj_sh), ("pj-bash", &ctx.pj_bash)] {
            let output = program_pipe(wrapper, &["-c", &file_pipeline], &ctx.cache, b"", &[]);
            let info = CaseInfo {
                id: &format!("{label}:{}", case.id),
                mode: "wrapper-file",
                pipeline: &file_pipeline,
                input: &case.input.id,
                seed: ctx.seed,
            };
            assert_match(&output, &host_file_out, &info);
            let output = program_pipe(
                wrapper,
                &["-c", &pipe_pipeline],
                &ctx.cache,
                &pipe_bytes,
                &[],
            );
            let info = CaseInfo {
                id: &format!("{label}:{}", case.id),
                mode: "wrapper-pipe",
                pipeline: &pipe_pipeline,
                input: &case.input.id,
                seed: ctx.seed,
            };
            assert_match(&output, &host_pipe_out, &info);
        }
    }
}

fn fixed_input(id: &str, bytes: &[u8]) -> InputFixture {
    InputFixture::single(id, bytes)
}

fn order_sensitive_awk_input() -> Vec<u8> {
    let mut input = Vec::new();
    for _ in 0..4095 {
        input.extend_from_slice(b"0\n");
    }
    input.extend_from_slice(b"1\n1e16\n1\n-1e16\n");
    input
}

fn parity_nested_arrays(depth: usize) -> Vec<u8> {
    let mut out = vec![b'['; depth];
    out.push(b'1');
    out.extend(std::iter::repeat_n(b']', depth));
    out
}

fn parity_object_arrays(depth: usize) -> Vec<u8> {
    let mut out = b"{\"a\":".to_vec();
    out.extend_from_slice(&parity_nested_arrays(depth));
    out.push(b'}');
    out
}

fn parity_nested_objects(depth: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for _ in 0..depth {
        out.extend_from_slice(b"{\"a\":");
    }
    out.push(b'1');
    out.extend(std::iter::repeat_n(b'}', depth));
    out
}

fn parity_arrays_empty_object(depth: usize) -> Vec<u8> {
    let mut out = vec![b'['; depth];
    out.extend_from_slice(b"{}");
    out.extend(std::iter::repeat_n(b']', depth));
    out
}

fn fixed_inputs() -> Vec<InputFixture> {
    let long_line = format!("{}:needle\nshort\n", "x".repeat(20_000));
    let mut tail_lines = String::new();
    for index in 0..30 {
        let _ = writeln!(tail_lines, "line{index}");
    }
    let jq_bom = b"\xef\xbb\xbf{\"a\":1}\n".to_vec();
    let jq_bom_only = b"\xef\xbb\xbf".to_vec();
    let jq_invalid_utf8 = b"{\"a\":\"\xff\xe2\x82\xe0\x80\x80\xc0\xaf\"}\n".to_vec();
    let jq_special = b"{\"a\":NaN}\n{\"a\":Infinity}\n{\"a\":-Infinity}\n{\"a\":nan123}\n".to_vec();
    let jq_prefix = {
        let mut out = b"{\"a\":1}\n".to_vec();
        out.extend_from_slice(&parity_nested_arrays(257));
        out
    };
    vec![
        fixed_input(
            "text-basic",
            b"foo bar\nbaz qux\nfoo line\n1 2\n10 20\n-3 4\n",
        ),
        fixed_input("text-empty", b""),
        fixed_input("text-no-newline", b"alpha\nbeta\ngamma"),
        fixed_input("text-crlf", b"a:1\r\nb:2\r\nc:3\r\n"),
        fixed_input("text-nul", b"foo\0bar\nbaz\nfoo\n"),
        fixed_input("text-invalid-utf8", b"a\xffb\nfoo\n\xfe\xfd\n"),
        fixed_input("text-long-line", long_line.as_bytes()),
        fixed_input(
            "text-whitespace",
            b"   \n\t\t\n  leading\n trailing \nfoo  bar   baz\n",
        ),
        fixed_input(
            "numeric",
            b"10\n2\n-3\n2.5\n1e3\n0.1\n0.2\n1000000\n008\n-0\n",
        ),
        fixed_input("awk-order-sensitive", &order_sensitive_awk_input()),
        fixed_input(
            "json-jsonl",
            b"{\"a\":{\"b\":\"v1\"},\"name\":\"foo\"}\n{\"a\":{\"b\":\"v2\"},\"name\":\"bar\"}\n",
        ),
        fixed_input(
            "json-concatenated",
            b"{\"a\":\"one\"}{\"a\":\"two\"}{\"a\":\"three\"}",
        ),
        fixed_input(
            "json-pretty",
            b"{\n  \"a\": {\"b\": \"pretty\"},\n  \"name\": \"p\"\n}\n",
        ),
        fixed_input("json-malformed", b"{\"a\": }\nnot json\n"),
        fixed_input("json-nul", b"{\"a\":\"x\\u0000y\",\"name\":\"nul\"}\n"),
        fixed_input("duplicates", b"b\na\nb\na\nc\n"),
        fixed_input("tr-edge", b"a  b   c\nxxyxx\nyy\n"),
        fixed_input("tail-sed-lines", tail_lines.as_bytes()),
        fixed_input("jq-edge-bom", &jq_bom),
        fixed_input("jq-edge-bom-only", &jq_bom_only),
        fixed_input("jq-edge-invalid-utf8", &jq_invalid_utf8),
        fixed_input("jq-edge-special", &jq_special),
        fixed_input("jq-edge-arrays-254", &parity_object_arrays(254)),
        fixed_input("jq-edge-arrays-255", &parity_object_arrays(255)),
        fixed_input("jq-edge-objects-128", &parity_nested_objects(128)),
        fixed_input("jq-edge-objects-129", &parity_nested_objects(129)),
        fixed_input("jq-edge-empty-object-255", &parity_arrays_empty_object(255)),
        fixed_input("jq-edge-empty-object-256", &parity_arrays_empty_object(256)),
        fixed_input("jq-edge-depth-prefix", &jq_prefix),
        InputFixture {
            id: "multi-files".to_owned(),
            files: vec![b"foo1\nbar1".to_vec(), b"foo2\nbaz2\n".to_vec()],
        },
    ]
}

fn fixed_cases() -> Vec<Case> {
    let inputs = fixed_inputs();
    let find = |id: &str| -> InputFixture {
        inputs
            .iter()
            .find(|input| input.id == id)
            .unwrap_or_else(|| panic!("missing fixed input {id}"))
            .clone()
    };
    let text = find("text-basic");
    let empty = find("text-empty");
    let no_nl = find("text-no-newline");
    let crlf = find("text-crlf");
    let nul = find("text-nul");
    let invalid = find("text-invalid-utf8");
    let long = find("text-long-line");
    let ws = find("text-whitespace");
    let numeric = find("numeric");
    let order = find("awk-order-sensitive");
    let jsonl = find("json-jsonl");
    let json_concat = find("json-concatenated");
    let json_pretty = find("json-pretty");
    let json_malformed = find("json-malformed");
    let json_nul = find("json-nul");
    let dups = find("duplicates");
    let tr_edge = find("tr-edge");
    let lines = find("tail-sed-lines");
    let multi = find("multi-files");
    let cases = vec![
        smoke_case("cat-source", &text, "wc -l"),
        smoke_case("cat-identity-stream", &text, "cat | wc -l"),
        smoke_case("fused-grep-cut-wc", &text, "grep foo | cut -d: -f1 | wc -l"),
        core_case("grep-plain-empty", &empty, "grep foo | wc -l"),
        core_case("grep-plain-no-nl", &no_nl, "grep a | wc -l"),
        core_case("grep-plain-nul", &nul, "grep foo | wc -l"),
        core_case("grep-a-nul", &nul, "grep -a foo | wc -l"),
        core_case("grep-v-sort", &text, "grep -v foo | sort"),
        core_case("grep-F-dot", &text, "grep -F a.b | wc -l"),
        core_case("grep-a-invalid", &invalid, "grep -a foo | wc -l"),
        core_case("cut-colon", &text, "cut -d: -f1 | wc -l"),
        core_case("cut-range", &text, "cut -d: -f2-3"),
        core_case("cut-comma", &tr_edge, "cut -d, -f2"),
        core_case("cut-tab", &ws, "cut -f2"),
        core_case("cut-crlf", &crlf, "cut -d: -f1"),
        core_case("cut-long", &long, "cut -d: -f2"),
        core_case("cut-nul", &nul, "cut -d: -f1"),
        core_case("awk-print-text", &text, "awk '{print $1}'"),
        core_case("awk-print-ws", &ws, "awk '{print $2, $1}'"),
        core_case("awk-print-no-nl", &no_nl, "awk '{print $2}'"),
        core_case("awk-print-nul", &nul, "awk '{print $1}'"),
        core_case("awk-print-invalid", &invalid, "awk '{print $1}'"),
        core_case("awk-sum-order", &order, "awk '{s += $1} END {print s}'"),
        core_case("awk-sum-numeric", &numeric, "awk '{s += $1} END {print s}'"),
        core_case("awk-sum-binary", &nul, "awk '{s += $1} END {print s}'"),
        core_case("awk-sum-empty", &empty, "awk '{s += $1} END {print s}'"),
        core_case("awk-sum-no-nl", &no_nl, "awk '{s += $1} END {print s}'"),
        core_case(
            "awk-sum-text",
            &text,
            "awk '{total += $2} END {print total}'",
        ),
        core_case("jq-name-jsonl", &jsonl, "jq -r '.name' | wc -l"),
        core_case("jq-nested-pretty", &json_pretty, "jq -r '.a.b'"),
        core_case("jq-concat", &json_concat, "jq -r '.a'"),
        core_case("jq-jsonl-object", &jsonl, "jq -r '.a' | wc -l"),
        core_case("jq-malformed", &json_malformed, "jq -r '.a'"),
        core_case("jq-nul-value", &json_nul, "jq -r '.name'"),
        core_case(
            "jq-nul-downstream-grep",
            &json_nul,
            "jq -r '.a' | grep x | wc -l",
        ),
        core_case("jq-empty", &empty, "jq -r '.a'"),
        core_case("jq-edge-bom", &find("jq-edge-bom"), "jq -r '.a'"),
        core_case("jq-edge-bom-only", &find("jq-edge-bom-only"), "jq -r '.a'"),
        core_case(
            "jq-edge-invalid-utf8",
            &find("jq-edge-invalid-utf8"),
            "jq -r '.a'",
        ),
        core_case("jq-edge-special", &find("jq-edge-special"), "jq -r '.a'"),
        core_case(
            "jq-edge-arrays-254",
            &find("jq-edge-arrays-254"),
            "jq -r '.a'",
        ),
        core_case(
            "jq-edge-arrays-255",
            &find("jq-edge-arrays-255"),
            "jq -r '.a'",
        ),
        core_case(
            "jq-edge-objects-128",
            &find("jq-edge-objects-128"),
            "jq -r '.a'",
        ),
        core_case(
            "jq-edge-objects-129",
            &find("jq-edge-objects-129"),
            "jq -r '.a'",
        ),
        core_case(
            "jq-edge-empty-object-255",
            &find("jq-edge-empty-object-255"),
            "jq -r '.a'",
        ),
        core_case(
            "jq-edge-empty-object-256",
            &find("jq-edge-empty-object-256"),
            "jq -r '.a'",
        ),
        core_case(
            "jq-edge-depth-prefix",
            &find("jq-edge-depth-prefix"),
            "jq -r '.a'",
        ),
        core_case("sort-text", &dups, "sort"),
        core_case("sort-reverse-numeric", &numeric, "sort -nr"),
        core_case("sort-numeric", &numeric, "sort -n"),
        core_case("sort-unique", &dups, "sort -u"),
        core_case("sort-numeric-unique", &numeric, "sort -nu"),
        core_case("sort-no-nl", &no_nl, "sort"),
        core_case("sort-nul", &nul, "sort"),
        core_case("uniq-dups", &dups, "uniq | wc -l"),
        core_case("uniq-count", &dups, "uniq -c"),
        core_case("uniq-no-nl", &no_nl, "uniq"),
        core_case("uniq-empty", &empty, "uniq -c"),
        core_case("wc-empty", &empty, "wc -l"),
        core_case("wc-no-nl", &no_nl, "wc -l"),
        core_case("wc-nul", &nul, "wc -l"),
        core_case("head-default", &lines, "head"),
        core_case("head-n2", &lines, "head -n 2"),
        core_case("head-zero", &lines, "head -n 0"),
        core_case("head-n1", &no_nl, "head -n1"),
        core_case("head-empty", &empty, "head -n 2"),
        core_case("tail-default", &lines, "tail"),
        core_case("tail-n2", &lines, "tail -n 2"),
        core_case("tail-n1", &no_nl, "tail -n1"),
        core_case("tail-empty", &empty, "tail -n 2"),
        core_case("tr-upper", &text, "tr a-z A-Z"),
        core_case("tr-delete", &tr_edge, "tr -d x"),
        core_case("tr-squeeze", &ws, "tr -s ' '"),
        core_case("tr-newline-space", &lines, "tr '\\n' ' '"),
        core_case("tr-nul-output", &text, "tr a '\\000' | wc -l"),
        core_case(
            "tr-nul-downstream",
            &text,
            "tr a '\\000' | grep foo | wc -l",
        ),
        core_case("sed-1p", &lines, "sed -n '1p'"),
        core_case("sed-2p", &lines, "sed -n '2p'"),
        core_case("sed-range", &lines, "sed -n '3,6p'"),
        core_case("sed-no-nl", &no_nl, "sed -n '2,4p'"),
        core_case("sed-empty", &empty, "sed -n '1p'"),
        core_case(
            "chain-grep-cut-sort-uniq",
            &text,
            "grep foo | cut -d' ' -f1 | sort -u | wc -l",
        ),
        core_case(
            "chain-tr-grep-head",
            &text,
            "tr a-z A-Z | grep FOO | head -n 1",
        ),
        core_case("chain-awk-sort", &text, "awk '{print $1}' | sort -u"),
        core_case(
            "chain-head-tail-wc",
            &lines,
            "head -n 10 | tail -n 3 | wc -l",
        ),
        core_case(
            "partial-sed-fallback",
            &text,
            "grep foo | sed 's/foo/FOO/' | wc -l",
        ),
        core_case(
            "partial-awk-expr-fallback",
            &text,
            "awk '{print $1 + 1}' | sort",
        ),
        core_case("partial-grep-n-fallback", &text, "grep -n foo | wc -l"),
        core_case("multi-file-grep", &multi, "grep foo | wc -l"),
        core_case("multi-file-wc", &multi, "wc -l"),
        core_case("grep-no-match-trailing-cat", &text, "grep nomatch | cat"),
        core_case(
            "grep-no-match-trailing-cat-double",
            &text,
            "grep nomatch | cat | cat",
        ),
        explicit_case(
            "missing-file-trailing-cat",
            &text,
            "cat '/definitely/missing/pj-parity-missing' | cat",
            "cat '/definitely/missing/pj-parity-missing' | cat",
        ),
        explicit_case(
            "whole-fallback-and",
            &text,
            "cat {FILES} && printf 'done\\n'",
            "cat && printf 'done\\n'",
        ),
        explicit_case(
            "whole-fallback-redirect",
            &text,
            "cat {FILES} | sort > /dev/null && printf 'ok\\n'",
            "cat | sort > /dev/null && printf 'ok\\n'",
        ),
        explicit_case(
            "whole-fallback-semicolon",
            &text,
            "printf 'b\\na\\n' | sort; printf 'after\\n'",
            "printf 'b\\na\\n' | sort; printf 'after\\n'",
        ),
        explicit_case(
            "whole-fallback-var",
            &text,
            "printf '%s\\n' \"$((1+2))\"",
            "printf '%s\\n' \"$((1+2))\"",
        ),
        explicit_case(
            "whole-fallback-malformed",
            &text,
            "printf 'unterminated",
            "printf 'unterminated",
        ),
        explicit_case(
            "whole-fallback-or",
            &text,
            "printf 'a\\n' | grep z || printf 'none\\n'",
            "printf 'a\\n' | grep z || printf 'none\\n'",
        ),
    ];
    cases
}

const FAMILIES: &[&[&str]] = &[
    &["cat"],
    &[
        "grep foo",
        "grep -a foo",
        "grep -F a.b",
        "grep -v x",
        "grep -av foo",
    ],
    &["cut -d: -f1", "cut -d: -f2-3", "cut -d, -f2", "cut -f1"],
    &["awk '{print $1}'", "awk '{print $2, $1}'"],
    &["jq -r '.a'", "jq -r '.name'", "jq -r '.a.b'"],
    &[
        "sort", "sort -n", "sort -r", "sort -u", "sort -nu", "sort -nr",
    ],
    &["uniq", "uniq -c"],
    &["wc -l"],
    &["head", "head -n 2", "head -n 0", "head -n1"],
    &["tail", "tail -n 2", "tail -n1"],
    &[
        "tr a-z A-Z",
        "tr -d x",
        "tr -s ' '",
        "tr a '\\000'",
        "tr '\\n' ' '",
    ],
    &["sed -n '1p'", "sed -n '2p'", "sed -n '3,5p'"],
    &[
        "awk '{s += $1} END {print s}'",
        "awk '{total += $2} END {print total}'",
    ],
];

const OPAQUE_STAGES: &[&str] = &[
    "sed 's/a/A/'",
    "sed 's/foo/FOO/g'",
    "awk '{print $1 + 1}'",
    "grep -n foo",
    "head -c 4",
    "tr -c a b",
];

const WHOLE_RANDOM: &[(&str, &str)] = &[
    (
        "printf 'b\\na\\n' | sort && printf 'done\\n'",
        "printf 'b\\na\\n' | sort && printf 'done\\n'",
    ),
    (
        "printf 'x\\ny\\n' | wc -l; printf 'after\\n'",
        "printf 'x\\ny\\n' | wc -l; printf 'after\\n'",
    ),
    (
        "if true; then printf 'ok\\n'; fi",
        "if true; then printf 'ok\\n'; fi",
    ),
    ("printf '%s\\n' \"$((1+2))\"", "printf '%s\\n' \"$((1+2))\""),
    ("cat {FILES} && printf 'done\\n'", "cat && printf 'done\\n'"),
    (
        "cat {FILES} | sort > /dev/null && printf 'ok\\n'",
        "cat | sort > /dev/null && printf 'ok\\n'",
    ),
];

fn random_words(rng: &mut Rng, count: usize) -> String {
    const WORDS: &[&str] = &[
        "foo", "bar", "baz", "line", "a:b:c", "1 2", "x,y", "NEEDLE", "value", "10", "-3",
    ];
    let mut out = String::new();
    for index in 0..count {
        if index > 0 {
            out.push(' ');
        }
        let word = rng.choose(WORDS);
        out.push_str(word);
    }
    out
}

fn random_kind_text(rng: &mut Rng, index: usize) -> InputFixture {
    let lines = rng.range(0, 6);
    let mut out = Vec::new();
    for _ in 0..lines {
        let words = rng.range(1, 4);
        out.extend_from_slice(random_words(rng, words).as_bytes());
        out.push(b'\n');
    }
    InputFixture::single(&format!("random-{index}-text"), &out)
}

fn random_kind_numeric(rng: &mut Rng, index: usize) -> InputFixture {
    let count = rng.range(1, 12);
    let mut out = String::new();
    for _ in 0..count {
        let value = rng.range(0, 2000);
        let sign = rng.choose(&["", "-"]);
        let suffix = rng.choose(&["", ".5", "e2"]);
        let _ = writeln!(out, "{sign}{value}{suffix}");
    }
    InputFixture::single(&format!("random-{index}-numeric"), out.as_bytes())
}

fn random_kind_binary(rng: &mut Rng, index: usize) -> InputFixture {
    let mut out = Vec::new();
    for _ in 0..rng.range(2, 8) {
        let words = rng.range(1, 3);
        out.extend_from_slice(random_words(rng, words).as_bytes());
        if rng.below(2) == 0 {
            out.push(0);
        }
        out.push(if rng.below(3) == 0 { b'\r' } else { b' ' });
    }
    out.push(b'\n');
    InputFixture::single(&format!("random-{index}-binary"), &out)
}

fn random_kind_invalid_utf8(rng: &mut Rng, index: usize) -> InputFixture {
    let mut out = b"foo\n".to_vec();
    for _ in 0..rng.range(1, 5) {
        out.extend_from_slice(random_words(rng, 1).as_bytes());
        out.push(0xff);
        out.push(b'\n');
    }
    InputFixture::single(&format!("random-{index}-invalid-utf8"), &out)
}

fn random_kind_crlf(rng: &mut Rng, index: usize) -> InputFixture {
    let mut out = String::new();
    for _ in 0..rng.range(1, 5) {
        let words = rng.range(1, 3);
        out.push_str(&random_words(rng, words));
        out.push_str("\r\n");
    }
    InputFixture::single(&format!("random-{index}-crlf"), out.as_bytes())
}

fn random_kind_no_newline(rng: &mut Rng, index: usize) -> InputFixture {
    let mut out = String::new();
    for line in 0..rng.range(1, 4) {
        if line > 0 {
            out.push('\n');
        }
        let words = rng.range(1, 3);
        out.push_str(&random_words(rng, words));
    }
    InputFixture::single(&format!("random-{index}-no-newline"), out.as_bytes())
}

fn random_kind_long_line(rng: &mut Rng, index: usize) -> InputFixture {
    let width = rng.range(4000, 8000);
    let mut out = "x".repeat(width);
    out.push_str(":needle\nshort\n");
    InputFixture::single(&format!("random-{index}-long-line"), out.as_bytes())
}

fn random_kind_whitespace(rng: &mut Rng, index: usize) -> InputFixture {
    let first = rng.range(1, 3);
    let second = rng.range(1, 4);
    let out = format!(
        "  \n\t\n{}  {}\nxxyxx\n",
        random_words(rng, first),
        random_words(rng, second)
    );
    InputFixture::single(&format!("random-{index}-whitespace"), out.as_bytes())
}

const JQ_EDGE_FILTERS: &[&str] = &["jq -r '.a'", "jq -r '.a.b'"];

fn random_kind_jq_edge(rng: &mut Rng, index: usize) -> InputFixture {
    let variant = rng.below(5);
    let bytes = match variant {
        0 => {
            let mut out = b"\xef\xbb\xbf{\"a\":1}\n".to_vec();
            if rng.below(2) == 0 {
                out.extend_from_slice(b"{\"a\":2}\n");
            }
            out
        }
        1 => {
            let vectors: &[&[u8]] = &[
                b"\xff",
                b"\xe2\x82",
                b"\xc0\xaf",
                b"\xe0\x80\x80",
                b"\xed\xa0\x80",
                b"\xf0\x9f\x41\x42",
            ];
            let raw = rng.choose(vectors);
            let mut out = b"{\"a\":\"".to_vec();
            out.extend_from_slice(raw);
            out.extend_from_slice(b"\"}\n");
            out
        }
        2 => {
            let literals = [
                "nan",
                "NaN",
                "-NaN",
                "+nan1",
                "nan01",
                "inf",
                "-inf",
                "+Infinity",
                "infinity",
            ];
            format!("{{\"a\":{}}}\n", rng.choose(&literals)).into_bytes()
        }
        3 => {
            let depth = rng.range(253, 256);
            let mut out = b"{\"a\":".to_vec();
            out.extend(std::iter::repeat_n(b'[', depth));
            out.push(b'1');
            out.extend(std::iter::repeat_n(b']', depth));
            out.push(b'}');
            out.push(b'\n');
            out
        }
        _ => {
            let depth = rng.range(127, 130);
            let mut out = Vec::new();
            for _ in 0..depth {
                out.extend_from_slice(b"{\"a\":");
            }
            out.push(b'1');
            out.extend(std::iter::repeat_n(b'}', depth));
            out.push(b'\n');
            out
        }
    };
    InputFixture::single(&format!("random-{index}-jq-edge-{variant}"), &bytes)
}

fn random_kind_json(rng: &mut Rng, index: usize) -> InputFixture {
    let mode = rng.below(4);
    let bytes: &[u8] = match mode {
        0 => b"{\"a\":{\"b\":\"v1\"},\"name\":\"foo\"}\n{\"a\":\"two\",\"name\":\"bar\"}\n",
        1 => b"{\"a\":\"one\"}{\"a\":\"two\"}",
        2 => b"{\n  \"a\": {\"b\": \"pretty\"},\n  \"name\": \"p\"\n}\n",
        _ => b"{\"a\": }\nnot json\n",
    };
    InputFixture::single(&format!("random-{index}-json-{mode}"), bytes)
}

fn random_kind_multi_files(rng: &mut Rng, index: usize) -> InputFixture {
    let file_count = rng.range(2, 4);
    let mut files = Vec::new();
    for file in 0..file_count {
        let first = rng.range(1, 4);
        let mut bytes = random_words(rng, first).into_bytes();
        for _ in 0..rng.range(1, 4) {
            bytes.push(b'\n');
            let words = rng.range(1, 3);
            bytes.extend_from_slice(random_words(rng, words).as_bytes());
        }
        if file + 1 < file_count && rng.below(2) == 0 {
            bytes.push(b'\n');
        }
        files.push(bytes);
    }
    InputFixture {
        id: format!("random-{index}-multi-files"),
        files,
    }
}

fn random_kind_lines(rng: &mut Rng, index: usize) -> InputFixture {
    let mut out = String::new();
    for line in 0..rng.range(5, 20) {
        let _ = writeln!(out, "line{line}");
    }
    InputFixture::single(&format!("random-{index}-lines"), out.as_bytes())
}

fn random_text_input(rng: &mut Rng, index: usize, kind: usize) -> InputFixture {
    match kind {
        0 => random_kind_text(rng, index),
        1 => random_kind_numeric(rng, index),
        2 => random_kind_binary(rng, index),
        3 => random_kind_invalid_utf8(rng, index),
        4 => random_kind_crlf(rng, index),
        5 => random_kind_no_newline(rng, index),
        6 => random_kind_long_line(rng, index),
        7 => InputFixture::single(&format!("random-{index}-empty"), b""),
        8 => random_kind_whitespace(rng, index),
        9 => random_kind_json(rng, index),
        10 => random_kind_multi_files(rng, index),
        _ => random_kind_lines(rng, index),
    }
}

fn all_family_stages() -> Vec<&'static str> {
    FAMILIES
        .iter()
        .flat_map(|family| family.iter().copied())
        .collect()
}

fn random_core(rng: &mut Rng, index: usize, all_stages: &[&'static str]) -> String {
    let mut stages: Vec<String> = Vec::new();
    if index < FAMILIES.len() {
        stages.push((*rng.choose(FAMILIES[index])).to_owned());
    } else {
        stages.push((*rng.choose(all_stages)).to_owned());
    }
    let extra = rng.below(4);
    for _ in 0..extra {
        if rng.below(5) == 0 {
            stages.push((*rng.choose(OPAQUE_STAGES)).to_owned());
        } else {
            stages.push((*rng.choose(all_stages)).to_owned());
        }
    }
    stages.join(" | ")
}

fn random_cases(seed: u64, count: usize) -> Vec<Case> {
    let mut rng = Rng::new(seed);
    let all_stages = all_family_stages();
    let mut cases = Vec::with_capacity(count);
    for index in 0..count {
        if index % 4 == 3 {
            let input = random_kind_jq_edge(&mut rng, index);
            let pipeline = *rng.choose(JQ_EDGE_FILTERS);
            cases.push(core_case(
                &format!("random-{index}-jq-edge"),
                &input,
                pipeline,
            ));
            continue;
        }
        let input = random_text_input(&mut rng, index, index % 12);
        if rng.below(8) == 0 {
            let (file, pipe) = WHOLE_RANDOM[rng.below(WHOLE_RANDOM.len())];
            cases.push(explicit_case(
                &format!("random-{index}-whole"),
                &input,
                file,
                pipe,
            ));
        } else {
            let core = random_core(&mut rng, index, &all_stages);
            cases.push(core_case(&format!("random-{index}"), &input, &core));
        }
    }
    cases
}

#[test]
fn differential_parity_seeded_suite() {
    let ctx = Ctx::new("diff");
    let cases_count = env_usize("PJ_PARITY_CASES", DEFAULT_CASES);
    eprintln!(
        "parity: seed={} fixed={} random={} host=/bin/sh",
        ctx.seed,
        fixed_cases().len(),
        cases_count
    );
    for case in fixed_cases() {
        run_case(&ctx, &case);
    }
    for case in random_cases(ctx.seed, cases_count) {
        run_case(&ctx, &case);
    }
}

#[test]
fn harness_detects_deliberate_mismatch() {
    let host = Output {
        status: std::process::ExitStatus::from_raw(0),
        stdout: b"expected-line\n".to_vec(),
        stderr: Vec::new(),
    };
    let candidate = Output {
        status: std::process::ExitStatus::from_raw(1 << 8),
        stdout: b"expected-lIne\n".to_vec(),
        stderr: Vec::new(),
    };
    let info = CaseInfo {
        id: "self-check",
        mode: "regular-file",
        pipeline: "grep needle | wc -l",
        input: "self-check-input",
        seed: 42,
    };
    let message = mismatch_message(&candidate, &host, &info)
        .expect("mismatch must be reported by the harness");
    assert!(mismatch_message(&host, &host, &info).is_none());
    for needle in [
        "PARITY MISMATCH",
        "seed=42",
        "pipeline=grep needle | wc -l",
        "input=self-check-input",
        "candidate_status=1",
        "host_status=0",
        "candidate_len=14 host_len=14",
        "\\n",
    ] {
        assert!(message.contains(needle), "missing {needle:?} in {message}");
    }
}

struct LargeFixtures {
    text: PathBuf,
    json: PathBuf,
    binary: PathBuf,
    small: PathBuf,
    small2: PathBuf,
    small_bin: PathBuf,
}

fn write_large_fixtures(dir: &Path) -> LargeFixtures {
    std::fs::create_dir_all(dir).expect("jobs dir");
    let text = dir.join("large.txt");
    let mut file = std::io::BufWriter::new(std::fs::File::create(&text).expect("create"));
    let base = b"alpha:beta:gamma:NEEDLE x 12345\n";
    let alt = b"alpha:beta:gamma:other x 12345\n";
    let mut written = 0_usize;
    let mut index = 0_usize;
    while written < PARALLEL_THRESHOLD_BYTES + 4096 {
        let line: &[u8] = if index.is_multiple_of(5) { alt } else { base };
        file.write_all(line).expect("write line");
        written += line.len();
        index += 1;
    }
    file.flush().expect("flush");
    let json = dir.join("large.jsonl");
    let mut file = std::io::BufWriter::new(std::fs::File::create(&json).expect("create"));
    let json_line = b"{\"a\":{\"b\":\"value\"},\"name\":\"item\"}\n";
    let mut written = 0_usize;
    while written < PARALLEL_THRESHOLD_BYTES + 4096 {
        file.write_all(json_line).expect("write json");
        written += json_line.len();
    }
    file.flush().expect("flush");
    let binary = dir.join("large.bin");
    let mut file = std::io::BufWriter::new(std::fs::File::create(&binary).expect("create"));
    file.write_all(&[0_u8]).expect("write nul");
    let mut written = 0_usize;
    while written < PARALLEL_THRESHOLD_BYTES + 4096 {
        file.write_all(base).expect("write binary");
        written += base.len();
    }
    file.flush().expect("flush");
    let small = dir.join("small.txt");
    std::fs::write(&small, b"foo:1\nbar:2\n").expect("small");
    let small2 = dir.join("small2.txt");
    std::fs::write(&small2, b"foo:3\n").expect("small2");
    let small_bin = dir.join("small.bin");
    std::fs::write(&small_bin, b"foo\0bar\n").expect("small bin");
    LargeFixtures {
        text,
        json,
        binary,
        small,
        small2,
        small_bin,
    }
}

fn assert_jobs_matrix(ctx: &Ctx, pipeline: &str) {
    let host = host_file(pipeline, &ctx.cache, &[]);
    for jobs in [Jobs::One, Jobs::Default, Jobs::Four] {
        let candidate = candidate_file(ctx, pipeline, jobs, &[]);
        let info = CaseInfo {
            id: &format!("jobs:{}:{pipeline}", jobs.label()),
            mode: jobs.label(),
            pipeline,
            input: "large-fixtures",
            seed: ctx.seed,
        };
        assert_match(&candidate, &host, &info);
    }
}

fn large_jobs_pipelines(fixtures: &LargeFixtures) -> Vec<String> {
    let text = shell_quote_path(&fixtures.text);
    let json = shell_quote_path(&fixtures.json);
    vec![
        format!("cat {text} | grep NEEDLE | wc -l"),
        format!("cat {text} | grep -a NEEDLE | wc -l"),
        format!("cat {text} | cut -d: -f1 | wc -l"),
        format!("cat {text} | awk '{{print $1}}' | wc -l"),
        format!("cat {text} | tr a-z A-Z | wc -l"),
        format!("cat {text} | tr -d x | wc -l"),
        format!("cat {text} | sort | uniq -c"),
        format!("cat {text} | sort | head -n 1"),
        format!("cat {json} | jq -r '.name' | wc -l"),
        format!("cat {json} | grep value | jq -r '.a.b' | wc -l"),
    ]
}

fn explain_command(ctx: &Ctx, pipeline: &str, jobs: &str, envs: &[(&str, &str)]) -> Command {
    let mut command = Command::new(&ctx.pj);
    command.args(["--explain", "--jobs", jobs, "--", pipeline]);
    apply_env(&mut command, &ctx.cache, envs);
    command.stdin(Stdio::null());
    command
}

fn explain_text(ctx: &Ctx, pipeline: &str, jobs: &str, envs: &[(&str, &str)]) -> String {
    let output = explain_command(ctx, pipeline, jobs, envs)
        .output()
        .expect("explain");
    assert!(
        output.status.success(),
        "explain failed for {pipeline}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("utf8 explain")
}

fn explain_violations(text: &str, expected: &[&str], forbidden: &[&str]) -> Vec<String> {
    let mut violations = Vec::new();
    for item in expected {
        if !text.contains(item) {
            violations.push(format!("missing {item:?}"));
        }
    }
    for item in forbidden {
        if text.contains(item) {
            violations.push(format!("forbidden {item:?}"));
        }
    }
    violations
}

fn assert_explain(
    ctx: &Ctx,
    pipeline: &str,
    jobs: &str,
    envs: &[(&str, &str)],
    expected: &[&str],
    forbidden: &[&str],
) -> String {
    let text = explain_text(ctx, pipeline, jobs, envs);
    let violations = explain_violations(&text, expected, forbidden);
    assert!(
        violations.is_empty(),
        "explain mismatch for {pipeline} jobs={jobs}: {violations:?}\n{text}"
    );
    text
}

#[test]
fn explain_assertions_detect_silent_fallback() {
    let fake = "Pipeline: cat a | grep x\nStage 2: supported | grep x | op=grep | Tier 1 | group=1\nFallback boundaries: 0\n";
    let violations = explain_violations(
        fake,
        &["fallback=profile fallback", "Fallback boundaries: 1"],
        &[],
    );
    assert_eq!(violations.len(), 2, "{violations:?}");
    assert!(explain_violations(fake, &["Stage 2: supported"], &[]).is_empty());
}

fn check_explain_fused_and_parallel(ctx: &Ctx, fixtures: &LargeFixtures) {
    let text = shell_quote_path(&fixtures.text);
    let fused = format!("cat {text} | grep NEEDLE | cut -d: -f1 | wc -l");
    assert_explain(
        ctx,
        &fused,
        "4",
        &[],
        &[
            "Stage 1: source | cat",
            "Stage 2: supported | grep NEEDLE | op=grep | Tier 1 | group=1\n",
            "Stage 3: supported | cut -d: -f1 | op=cut | Tier 1 | group=1\n",
            "Stage 4: supported | wc -l | op=wc-l | Tier 1 | group=1\n",
            "  Supported stages: 3\n",
            "  Fusion groups: 1\n",
            "  Tier 1 stages: 3\n",
            "  Tier 2 stages: 0\n",
            "  Opaque runs: 0\n",
            "  Processes spawned by Pipejoin: 1\n",
            "  Forks eliminated: 3\n",
            "  OS-pipe copies eliminated: 3\n",
            "  Fallback boundaries: 0\n",
            "Parallel: enabled (jobs=4, prefix=stages 2-3, parallel_sort=none, thresholds=prefix>=8388608,sort>=8388608)\n",
        ],
        &["Whole-pipeline fallback"],
    );
    let prefix_sort = format!("cat {text} | grep -a NEEDLE | sort | uniq -c");
    assert_explain(
        ctx,
        &prefix_sort,
        "4",
        &[],
        &[
            "Stage 2: supported | grep -a NEEDLE | op=grep | Tier 1 | group=1\n",
            "Stage 3: supported | sort | op=sort | Tier 1 | group=2 | barrier\n",
            "Stage 4: supported | uniq -c | op=uniq | Tier 1 | group=3\n",
            "  Supported stages: 3\n",
            "  Fusion groups: 3\n",
            "  Opaque runs: 0\n",
            "  Fallback boundaries: 0\n",
            "Parallel: enabled (jobs=4, prefix=stages 2-2, parallel_sort=stages 3, thresholds=prefix>=8388608,sort>=8388608)\n",
        ],
        &[],
    );
    let prefix_none = format!("cat {text} | sort | head -n 1");
    assert_explain(
        ctx,
        &prefix_none,
        "4",
        &[],
        &[
            "Stage 2: supported | sort | op=sort | Tier 1 | group=1 | barrier\n",
            "Parallel: enabled (jobs=4, prefix=none, parallel_sort=stages 2, thresholds=prefix>=8388608,sort>=8388608)\n",
        ],
        &[],
    );
}

fn check_explain_profile_fallback_and_tier2(ctx: &Ctx, fixtures: &LargeFixtures) {
    let binary = shell_quote_path(&fixtures.binary);
    let fallback = format!("cat {binary} | grep foo | wc -l");
    assert_explain(
        ctx,
        &fallback,
        "4",
        &[],
        &[
            "Stage 2: opaque | grep foo | op=grep | Tier 1 | group=none | fallback=profile fallback\n",
            "Stage 3: supported | wc -l | op=wc-l | Tier 1 | group=1\n",
            "  Supported stages: 1\n",
            "  Opaque runs: 1\n",
            "  Processes spawned by Pipejoin: 2\n",
            "  Fallback boundaries: 2\n",
            "Parallel: serial (reason=fallback present)\n",
        ],
        &["Parallel: enabled"],
    );
    let large_text = shell_quote_path(&fixtures.text);
    let sum = format!("cat {large_text} | awk '{{s += $1}} END {{print s}}'");
    assert_explain(
        ctx,
        &sum,
        "4",
        &[],
        &[
            "Stage 2: supported | awk '{s += $1} END {print s}' | op=awk-sum | Tier 2 (Cranelift) | group=1\n",
            "  Supported stages: 1\n",
            "  Fusion groups: 1\n",
            "  Tier 1 stages: 0\n",
            "  Tier 2 stages: 1\n",
            "  Opaque runs: 0\n",
            "  Fallback boundaries: 0\n",
            "Parallel: serial (reason=no chunk-safe leading stage or sort stage)\n",
        ],
        &["Parallel: enabled"],
    );
    let small = shell_quote_path(&fixtures.small);
    let partial = format!("cat {small} | unknowncmd | wc -l");
    assert_explain(
        ctx,
        &partial,
        "4",
        &[],
        &[
            "Stage 2: opaque | unknowncmd | op=opaque | Tier 1 | group=none | fallback=unsupported\n",
            "  Supported stages: 1\n",
            "  Opaque runs: 1\n",
            "  Processes spawned by Pipejoin: 2\n",
            "  Fallback boundaries: 2\n",
            "Parallel: serial (reason=fallback present)\n",
        ],
        &[],
    );
    assert_explain(
        ctx,
        "cat a && grep b",
        "4",
        &[],
        &[
            "Whole-pipeline fallback\n",
            "Parallel: serial (reason=fallback present)\n",
        ],
        &["Stage 1:"],
    );
}

fn check_explain_serial_reasons(ctx: &Ctx, fixtures: &LargeFixtures) {
    let text = shell_quote_path(&fixtures.text);
    let small = shell_quote_path(&fixtures.small);
    let small2 = shell_quote_path(&fixtures.small2);
    let small_bin = shell_quote_path(&fixtures.small_bin);
    let binary = shell_quote_path(&fixtures.binary);
    let fused_small = format!("cat {small} | grep -a foo | wc -l");
    assert_explain(
        ctx,
        &fused_small,
        "1",
        &[],
        &["Parallel: serial (reason=jobs=1)\n"],
        &[],
    );
    assert_explain(
        ctx,
        &fused_small,
        "4",
        &[],
        &["Parallel: serial (reason=small input)\n"],
        &[],
    );
    let small_bin_pipeline = format!("cat {small_bin} | grep -a foo | wc -l");
    assert_explain(
        ctx,
        &small_bin_pipeline,
        "4",
        &[],
        &["Parallel: serial (reason=small input)\n"],
        &[],
    );
    let multi = format!("cat {small} {small2} | grep -a foo | wc -l");
    assert_explain(
        ctx,
        &multi,
        "4",
        &[],
        &["Parallel: serial (reason=multiple files)\n"],
        &[],
    );
    let streamed_core = "grep -a foo | wc -l";
    assert_explain(
        ctx,
        streamed_core,
        "4",
        &[],
        &["Parallel: serial (reason=streamed input)\n"],
        &[],
    );
    assert_explain(
        ctx,
        streamed_core,
        "1",
        &[],
        &["Parallel: serial (reason=jobs=1)\n"],
        &[],
    );
    let binary_pipeline = format!("cat {binary} | grep -a NEEDLE | wc -l");
    assert_explain(
        ctx,
        &binary_pipeline,
        "4",
        &[],
        &["Parallel: serial (reason=binary input)\n"],
        &[],
    );
    let fallback_whole = "cat a && grep b";
    assert_explain(
        ctx,
        fallback_whole,
        "1",
        &[],
        &["Parallel: serial (reason=fallback present)\n"],
        &[],
    );
    assert_explain(
        ctx,
        &multi,
        "1",
        &[],
        &["Parallel: serial (reason=jobs=1)\n"],
        &[],
    );
    let partial = format!("cat {small} | unknowncmd | wc -l");
    assert_explain(
        ctx,
        &partial,
        "1",
        &[],
        &["Parallel: serial (reason=fallback present)\n"],
        &[],
    );
    let text_large = format!("cat {text} | awk '{{s += $1}} END {{print s}}'");
    assert_explain(
        ctx,
        &text_large,
        "4",
        &[],
        &["Parallel: serial (reason=no chunk-safe leading stage or sort stage)\n"],
        &[],
    );
}

fn assert_locale_case(ctx: &Ctx, pipeline: &str, envs: &[(&str, &str)]) {
    let text = explain_text(ctx, pipeline, "4", envs);
    let expected_explain = format!(
        "Pipeline: {pipeline}\nWhole-pipeline fallback (non-C locale; hint: export LC_ALL=C to fuse)\nParallel: serial (reason=fallback present)\n"
    );
    assert_eq!(text, expected_explain, "envs {envs:?}");
    let candidate = candidate_file(ctx, pipeline, Jobs::Default, envs);
    let host = host_file(pipeline, &ctx.cache, envs);
    let info = CaseInfo {
        id: "locale-fallback",
        mode: "regular-file",
        pipeline,
        input: "locale",
        seed: ctx.seed,
    };
    assert_match(&candidate, &host, &info);
}

fn check_explain_locale_gate(ctx: &Ctx, fixtures: &LargeFixtures) {
    let small = shell_quote_path(&fixtures.small);
    let pipeline = format!("cat {small} | grep foo | wc -l");
    let cases: &[&[(&str, &str)]] = &[
        &[("LC_ALL", "C.UTF-8")],
        &[("LC_ALL", ""), ("LANG", "en_US.UTF-8")],
        &[("LC_ALL", ""), ("LC_COLLATE", "en_US.UTF-8")],
        &[("LC_ALL", ""), ("LC_NUMERIC", "de_DE.UTF-8")],
    ];
    for envs in cases {
        assert_locale_case(ctx, &pipeline, envs);
    }
    let override_env = [("LC_ALL", "C"), ("LANG", "en_US.UTF-8")];
    let text = explain_text(ctx, &pipeline, "4", &override_env);
    let violations = explain_violations(
        &text,
        &[
            "Stage 2: supported",
            "Parallel: serial (reason=small input)\n",
        ],
        &["Whole-pipeline fallback"],
    );
    assert!(violations.is_empty(), "{violations:?}\n{text}");
    let candidate = candidate_file(ctx, &pipeline, Jobs::Default, &override_env);
    let host = host_file(&pipeline, &ctx.cache, &override_env);
    let info = CaseInfo {
        id: "locale-c-override",
        mode: "regular-file",
        pipeline: &pipeline,
        input: "locale",
        seed: ctx.seed,
    };
    assert_match(&candidate, &host, &info);
}

#[test]
fn jobs_matrix_and_explain_paths() {
    let ctx = Ctx::new("jobs");
    let fixtures = write_large_fixtures(&ctx.dir.join("jobs"));
    for pipeline in large_jobs_pipelines(&fixtures) {
        assert_jobs_matrix(&ctx, &pipeline);
    }
    check_explain_fused_and_parallel(&ctx, &fixtures);
    check_explain_profile_fallback_and_tier2(&ctx, &fixtures);
    check_explain_serial_reasons(&ctx, &fixtures);
    check_explain_locale_gate(&ctx, &fixtures);
}

#[cfg(feature = "parity-corpus")]
#[test]
fn upstream_corpus_adaptation() {
    let dir = std::env::var_os("PJ_PARITY_CORPUS_DIR")
        .expect("parity-corpus feature requires PJ_PARITY_CORPUS_DIR");
    let ctx = Ctx::new("corpus");
    let (cases, reports) = parity_corpus::adapt_corpus(Path::new(&dir))
        .unwrap_or_else(|error| panic!("corpus adaptation failed: {error}"));
    let mut total = 0_usize;
    for report in &reports {
        eprintln!(
            "corpus suite={} cases={} skipped={}",
            report.suite, report.cases, report.skipped
        );
        for note in &report.notes {
            eprintln!("corpus note [{}]: {note}", report.suite);
        }
        assert!(
            report.cases > 0,
            "suite {} produced no adapted cases",
            report.suite
        );
        total += report.cases;
    }
    assert!(total > 0, "no corpus cases adapted");
    for (index, corpus_case) in cases.iter().enumerate() {
        let provenance = format!(
            "{}:{}:{}#{}",
            corpus_case.suite, corpus_case.reference, corpus_case.file, corpus_case.case_id
        );
        let input_id = format!("corpus:{provenance}");
        let case = Case {
            id: format!("corpus-{index}-{provenance}"),
            input: InputFixture::single(&input_id, &corpus_case.input),
            forms: Forms::Core(corpus_case.pipeline.clone()),
            wrapper_smoke: false,
        };
        run_case(&ctx, &case);
    }
    eprintln!("corpus: total cases={total} suites={}", reports.len());
}

fn run_fetch(script: &Path, manifest: &Path, dest: &Path) -> Output {
    Command::new("/bin/sh")
        .arg(script)
        .arg(manifest)
        .arg(dest)
        .output()
        .expect("run fetch script")
}

fn assert_fetch_failed(output: &Output, needle: &str) {
    assert!(!output.status.success(), "fetch must fail closed");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(needle),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn corpus_fetch_script_fails_closed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let script = root.join("scripts/fetch-parity-corpus.sh");
    let temp = temp_dir("fetch-script");
    let source = temp.join("source.bin");
    std::fs::write(&source, b"corpus bytes\n").expect("write source");
    let url = format!("file://{}", source.display());
    let good_sha = "60768129b0e7f7e33f71726ab611e176ff39af88e6946e889e305b4043338ee2";

    let bad_manifest = temp.join("bad.manifest");
    std::fs::write(
        &bad_manifest,
        format!("testsuite|file|ref|{url}|0000000000000000000000000000000000000000000000000000000000000000|raw/x|MIT\n"),
    )
    .expect("write bad manifest");
    let bad_dest = temp.join("bad-dest");
    let bad = run_fetch(&script, &bad_manifest, &bad_dest);
    assert_fetch_failed(&bad, "checksum mismatch");
    assert!(!bad_dest.join("raw/x").exists());

    let good_manifest = temp.join("good.manifest");
    std::fs::write(
        &good_manifest,
        format!("testsuite|file|ref|{url}|{good_sha}|raw/x|MIT\n"),
    )
    .expect("write good manifest");
    let good_dest = temp.join("good-dest");
    let good = run_fetch(&script, &good_manifest, &good_dest);
    assert!(good.status.success(), "good fetch failed");
    assert_eq!(
        std::fs::read(good_dest.join("raw/x")).expect("fetched file"),
        b"corpus bytes\n"
    );
    std::fs::write(good_dest.join("raw/x"), b"corrupted cache").expect("corrupt cached file");
    let cached_bad = run_fetch(&script, &good_manifest, &good_dest);
    assert_fetch_failed(&cached_bad, "checksum mismatch for cached");

    let missing_manifest = temp.join("missing.manifest");
    std::fs::write(
        &missing_manifest,
        format!(
            "testsuite|file|ref|file://{}/missing.bin|{good_sha}|raw/y|MIT\n",
            temp.display()
        ),
    )
    .expect("write missing manifest");
    let missing_dest = temp.join("missing-dest");
    let missing = run_fetch(&script, &missing_manifest, &missing_dest);
    assert_fetch_failed(&missing, "download failed");
    let _ = std::fs::remove_dir_all(&temp);
}

fn bounded_pair(
    ctx: &Ctx,
    pipeline: &str,
    close_fds: &[i32],
    stdin_path: Option<&Path>,
) -> (BoundedOutput, BoundedOutput) {
    let mut candidate = candidate_command(ctx, pipeline, Jobs::Default, &[]);
    let mut host = host_command(pipeline, &ctx.cache, &[]);
    for command in [&mut candidate, &mut host] {
        if let Some(path) = stdin_path {
            command.stdin(Stdio::from(
                std::fs::File::open(path).expect("open stdin path"),
            ));
        } else {
            command.stdin(Stdio::null());
        }
    }
    let candidate_out = run_bounded_closing_fds(&mut candidate, Duration::from_secs(10), close_fds);
    let host_out = run_bounded_closing_fds(&mut host, Duration::from_secs(10), close_fds);
    (candidate_out, host_out)
}

fn assert_parity_bounded(candidate: &BoundedOutput, host: &BoundedOutput, label: &str) {
    assert!(!candidate.timed_out, "pj timed out: {label}");
    assert!(!host.timed_out, "host timed out: {label}");
    assert_eq!(candidate.stdout, host.stdout, "stdout mismatch: {label}");
    assert_eq!(candidate.code(), host.code(), "status mismatch: {label}");
}

fn make_fifo(path: &Path) {
    let status = Command::new("mkfifo")
        .arg(path)
        .status()
        .expect("run mkfifo");
    assert!(status.success(), "mkfifo failed for {}", path.display());
}

fn write_parity_lines(path: &Path, min_bytes: usize) {
    let mut file = std::io::BufWriter::new(std::fs::File::create(path).expect("create file"));
    let line = b"alpha beta gamma\n";
    let mut written = 0;
    while written < min_bytes {
        file.write_all(line).expect("write line");
        written += line.len();
    }
    file.flush().expect("flush file");
}

#[test]
fn feedback_directory_and_stdin_directory_match_host() {
    let ctx = Ctx::new("fb-dir");
    let dir = ctx.dir.join("input-dir");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let pipeline = format!("cat {} | wc -l", shell_quote_path(&dir));
    let (candidate, host) = bounded_pair(&ctx, &pipeline, &[], None);
    assert_parity_bounded(&candidate, &host, &pipeline);
    let explain = assert_explain(
        &ctx,
        &pipeline,
        "4",
        &[],
        &["Whole-pipeline fallback (non-regular input)\n"],
        &["Stage 1: source"],
    );
    assert!(explain.contains("Parallel: serial (reason=fallback present)\n"));
    for stdin_pipeline in ["wc -l", "wc -l | cat"] {
        let (candidate, host) = bounded_pair(&ctx, stdin_pipeline, &[], Some(&dir));
        assert_parity_bounded(&candidate, &host, stdin_pipeline);
    }
}

#[test]
fn feedback_fifo_explain_and_one_shot_input_match_host() {
    let ctx = Ctx::new("fb-fifo");
    let fifo = ctx.dir.join("input.fifo");
    make_fifo(&fifo);
    let pipeline = format!("cat {} | wc -l", shell_quote_path(&fifo));
    let mut explain_command = explain_command(&ctx, &pipeline, "4", &[]);
    let explain = run_bounded(&mut explain_command, Duration::from_secs(3));
    assert!(!explain.timed_out);
    assert_eq!(explain.code(), 0);
    assert!(
        String::from_utf8_lossy(&explain.stdout)
            .contains("Whole-pipeline fallback (non-regular input)\n")
    );
    let pj_fifo = ctx.dir.join("pj-input.fifo");
    let host_fifo = ctx.dir.join("host-input.fifo");
    make_fifo(&pj_fifo);
    make_fifo(&host_fifo);
    let pj_pipeline = format!("cat {} | wc -l", shell_quote_path(&pj_fifo));
    let host_pipeline = format!("cat {} | wc -l", shell_quote_path(&host_fifo));
    let writer = spawn_fifo_writer(&pj_fifo, b"one\ntwo\n");
    let mut candidate = candidate_command(&ctx, &pj_pipeline, Jobs::Default, &[]);
    candidate.stdin(Stdio::null());
    let candidate_out = run_bounded_closing_fds(&mut candidate, Duration::from_secs(10), &[]);
    writer.join().expect("fifo writer");
    let writer = spawn_fifo_writer(&host_fifo, b"one\ntwo\n");
    let mut host = host_command(&host_pipeline, &ctx.cache, &[]);
    host.stdin(Stdio::null());
    let host_out = run_bounded_closing_fds(&mut host, Duration::from_secs(10), &[]);
    writer.join().expect("host fifo writer");
    assert_parity_bounded(&candidate_out, &host_out, &pj_pipeline);
}

#[test]
fn feedback_closed_stdin_matches_host() {
    let ctx = Ctx::new("fb-stdin-closed");
    let data = ctx.dir.join("data.txt");
    std::fs::write(&data, b"a\nb\nc\n").expect("write data");
    for pipeline in ["wc -l", "wc -l | cat"] {
        let (candidate, host) = bounded_pair(&ctx, pipeline, &[0], None);
        assert_parity_bounded(&candidate, &host, pipeline);
    }
    let file_pipeline = format!("cat {} | wc -l", shell_quote_path(&data));
    let (candidate, host) = bounded_pair(&ctx, &file_pipeline, &[0], None);
    assert_parity_bounded(&candidate, &host, &file_pipeline);
    assert_eq!(candidate.code(), 0);
    assert!(candidate.stderr.is_empty());
}

#[test]
fn feedback_closed_stdout_empty_and_nonempty_match_host() {
    let ctx = Ctx::new("fb-stdout-closed");
    let empty = ctx.dir.join("empty.txt");
    std::fs::write(&empty, b"").expect("write empty");
    let data = ctx.dir.join("data.txt");
    std::fs::write(&data, b"a\nb\nc\n").expect("write data");
    let empty_pipeline = format!("cat {} | tr a-z A-Z", shell_quote_path(&empty));
    let (candidate, host) = bounded_pair(&ctx, &empty_pipeline, &[1], None);
    assert_parity_bounded(&candidate, &host, &empty_pipeline);
    assert_eq!(candidate.code(), 0);
    let nonempty_pipeline = format!("cat {} | wc -l", shell_quote_path(&data));
    let (candidate, host) = bounded_pair(&ctx, &nonempty_pipeline, &[1], None);
    assert_parity_bounded(&candidate, &host, &nonempty_pipeline);
    assert_eq!(candidate.code(), 1);
    assert!(String::from_utf8_lossy(&candidate.stderr).contains("Bad file descriptor"));
    assert_eq!(std::fs::read(&data).expect("read data"), b"a\nb\nc\n");
    let hybrid_pipeline = format!("cat {} | sed 's/a/A/' | wc -l", shell_quote_path(&data));
    let (candidate, host) = bounded_pair(&ctx, &hybrid_pipeline, &[1], None);
    assert_parity_bounded(&candidate, &host, &hybrid_pipeline);
    assert_eq!(candidate.code(), 1);
}

#[test]
fn feedback_closed_stderr_matches_host() {
    let ctx = Ctx::new("fb-stderr-closed");
    let missing = ctx.dir.join("missing.txt");
    let missing_pipeline = format!("cat {} | wc -l", shell_quote_path(&missing));
    let (candidate, host) = bounded_pair(&ctx, &missing_pipeline, &[2], None);
    assert_parity_bounded(&candidate, &host, &missing_pipeline);
    assert_eq!(candidate.code(), 0);
    assert!(candidate.stderr.is_empty());
}

#[test]
fn feedback_broken_pipe_and_hybrid_early_exit_match_host() {
    let ctx = Ctx::new("fb-broken");
    let large = ctx.dir.join("large.txt");
    write_parity_lines(&large, 1024 * 1024);
    let pipeline = format!("cat {} | tr a-z A-Z", shell_quote_path(&large));
    let script = "\"$0\" -- \"$1\" | head -n 1";
    let mut command = Command::new("/bin/bash");
    apply_env(&mut command, &ctx.cache, &[]);
    command
        .args(["-o", "pipefail", "-c", script])
        .arg(&ctx.pj)
        .arg(&pipeline)
        .stdin(Stdio::null());
    let result = run_bounded(&mut command, Duration::from_secs(10));
    assert!(!result.timed_out);
    assert_eq!(result.code(), 141);
    assert_eq!(result.stdout, b"ALPHA BETA GAMMA\n");
    assert!(result.stderr.is_empty());

    let hybrid = format!(
        "cat {} | tr a-z A-Z | awk 'NR==1{{print; exit}}'",
        shell_quote_path(&large)
    );
    let (candidate, host) = bounded_pair(&ctx, &hybrid, &[], None);
    assert_parity_bounded(&candidate, &host, &hybrid);
    assert_eq!(candidate.code(), 0);
    assert_eq!(candidate.stdout, b"ALPHA BETA GAMMA\n");
    assert!(candidate.stderr.is_empty());
}

#[test]
fn feedback_empty_pipeline_matches_host() {
    let ctx = Ctx::new("fb-empty");
    for pipeline in ["", "   "] {
        let (candidate, host) = bounded_pair(&ctx, pipeline, &[], None);
        assert_parity_bounded(&candidate, &host, pipeline);
        assert_eq!(candidate.code(), 0);
        let explain = explain_text(&ctx, pipeline, "4", &[]);
        assert!(explain.contains("Whole-pipeline fallback (empty pipeline)\n"));
    }
}

#[test]
fn feedback_missing_file_stderr_matches_host() {
    let ctx = Ctx::new("fb-missing-stderr");
    let missing = ctx.dir.join("missing.txt");
    let missing_pipeline = format!("cat {} | wc -l", shell_quote_path(&missing));
    let (candidate, host) = bounded_pair(&ctx, &missing_pipeline, &[], None);
    assert_parity_bounded(&candidate, &host, &missing_pipeline);
    let stderr = String::from_utf8_lossy(&candidate.stderr);
    assert!(
        stderr.contains(&format!(
            "cat: {}: No such file or directory",
            missing.display()
        )),
        "stderr: {stderr}"
    );
    assert!(!stderr.contains("os error"));
}

#[test]
fn feedback_jq_diagnostic_stderr_matches_host() {
    let ctx = Ctx::new("fb-jq-stderr");
    let malformed = ctx.dir.join("malformed.json");
    std::fs::write(&malformed, b"{\"a\":1}\n{\"a\":}\n").expect("write malformed");
    let parse_pipeline = format!("cat {} | jq -r '.a'", shell_quote_path(&malformed));
    let (candidate, host) = bounded_pair(&ctx, &parse_pipeline, &[], None);
    assert_parity_bounded(&candidate, &host, &parse_pipeline);
    assert_eq!(candidate.code(), 5);
    assert_eq!(candidate.stdout, b"1\n");
    assert!(String::from_utf8_lossy(&candidate.stderr).contains("jq: parse error"));

    let number = ctx.dir.join("number.json");
    std::fs::write(&number, b"5\n").expect("write number");
    let path_pipeline = format!("cat {} | jq -r '.a'", shell_quote_path(&number));
    let (candidate, host) = bounded_pair(&ctx, &path_pipeline, &[], None);
    assert_parity_bounded(&candidate, &host, &path_pipeline);
    assert_eq!(candidate.code(), 5);
    let stderr = String::from_utf8_lossy(&candidate.stderr);
    assert!(
        stderr.contains("jq: error") || stderr.contains("Cannot index"),
        "stderr: {stderr}"
    );
}

#[test]
fn feedback_timeout_helper_kills_hanging_pipeline() {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "sleep 30"]);
    let started = std::time::Instant::now();
    let result = run_bounded(&mut command, Duration::from_millis(150));
    assert!(result.timed_out);
    assert!(started.elapsed() < Duration::from_secs(5));
}
