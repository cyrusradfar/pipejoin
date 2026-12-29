//! Integration tests for `pj shell-eligible` and `pj-sh`/`pj-bash` wrappers.

use std::ffi::OsString;
use std::io::Write as _;
use std::os::unix::ffi::OsStringExt as _;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

const LOCALE_KEYS: [&str; 5] = ["LC_ALL", "LC_CTYPE", "LC_COLLATE", "LC_NUMERIC", "LANG"];
const CLEARED_ENV: [&str; 4] = [
    "PJ_DISABLE",
    "SHELLOPTS",
    "BASH_ENV",
    "PIPEJOIN_JIT_FORCE_FAIL",
];

fn temp_dir(tag: &str) -> PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("pj-shell-{tag}-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mk dir");
    dir
}

fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
}

fn env_command(program: &Path, cache: &Path, envs: &[(&str, &str)]) -> Command {
    let mut command = Command::new(program);
    for key in LOCALE_KEYS {
        command.env_remove(key);
    }
    for key in CLEARED_ENV {
        command.env_remove(key);
    }
    command.env("LC_ALL", "C");
    command.env("PIPEJOIN_CACHE_DIR", cache);
    for (key, value) in envs {
        command.env(key, value);
    }
    command
}

fn run_stdin(mut command: Command, data: Option<&[u8]>) -> Output {
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(bytes) = data {
        command.stdin(Stdio::piped());
        let mut child = command.spawn().expect("spawn");
        child
            .stdin
            .take()
            .expect("stdin")
            .write_all(bytes)
            .expect("write stdin");
        return child.wait_with_output().expect("output");
    }
    command.stdin(Stdio::null());
    command.output().expect("output")
}

fn run_os(
    program: &Path,
    args: &[OsString],
    cache: &Path,
    envs: &[(&str, &str)],
    stdin: Option<&[u8]>,
) -> Output {
    let mut command = env_command(program, cache, envs);
    command.args(args);
    run_stdin(command, stdin)
}

fn run_str_args(
    program: &Path,
    args: &[&str],
    cache: &Path,
    envs: &[(&str, &str)],
    stdin: Option<&[u8]>,
) -> Output {
    let owned: Vec<OsString> = args.iter().map(OsString::from).collect();
    run_os(program, &owned, cache, envs, stdin)
}

fn pj_path() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_pj"))
}

fn run_pj(pipeline: &str, cache: &Path, envs: &[(&str, &str)], stdin: Option<&[u8]>) -> Output {
    run_str_args(&pj_path(), &["--", pipeline], cache, envs, stdin)
}

fn run_host(
    shell: &str,
    pipeline: &str,
    cache: &Path,
    envs: &[(&str, &str)],
    stdin: Option<&[u8]>,
) -> Output {
    run_str_args(Path::new(shell), &["-c", pipeline], cache, envs, stdin)
}

fn code(output: &Output) -> i32 {
    output.status.code().unwrap_or(-1)
}

fn assert_same(candidate: &Output, reference: &Output, label: &str) {
    assert_eq!(
        candidate.stdout, reference.stdout,
        "stdout mismatch for {label}"
    );
    assert_eq!(
        code(candidate),
        code(reference),
        "status mismatch for {label}"
    );
}

fn write_file(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).expect("write file");
    path
}

fn write_executable(path: &Path, content: &str) {
    std::fs::write(path, content).expect("write executable");
    let mut perms = std::fs::metadata(path).expect("metadata").permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(path, perms).expect("chmod");
}

struct Wrappers {
    dir: PathBuf,
    cache: PathBuf,
    pj_sh: PathBuf,
    pj_bash: PathBuf,
}

fn wrappers(tag: &str) -> Wrappers {
    let dir = temp_dir(tag);
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let pj_sh = dir.join("pj-sh");
    let pj_bash = dir.join("pj-bash");
    symlink(pj_path(), &pj_sh).expect("symlink pj-sh");
    symlink(pj_path(), &pj_bash).expect("symlink pj-bash");
    Wrappers {
        dir,
        cache,
        pj_sh,
        pj_bash,
    }
}

fn fake_grep_bin(dir: &Path) -> PathBuf {
    let bin = dir.join("fake-bin");
    std::fs::create_dir_all(&bin).expect("fake bin");
    // Drain stdin before exiting so `cat | grep` under `pipefail` has a
    // deterministic status; exiting early races `cat` against SIGPIPE.
    write_executable(
        &bin.join("grep"),
        "#!/bin/sh\ncat >/dev/null\necho FAKE_GREP\n",
    );
    bin
}

fn path_with(fake_bin: &Path) -> String {
    let base = std::env::var("PATH").unwrap_or_default();
    format!("{}:{base}", fake_bin.display())
}

fn cache_entries(cache: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(cache)
        .expect("read cache")
        .map(|entry| entry.expect("entry").path())
        .collect();
    entries.sort();
    entries
}

fn shell_eligible_args(pipeline: &str) -> Vec<OsString> {
    vec![
        OsString::from("shell-eligible"),
        OsString::from("--"),
        OsString::from(pipeline),
    ]
}

fn assert_shell_eligible_result(
    args: &[OsString],
    cache: &Path,
    expected_status: i32,
    expected_stdout: &str,
) {
    let output = run_os(&pj_path(), args, cache, &[], None);
    assert_eq!(code(&output), expected_status, "args {args:?}");
    assert_eq!(
        String::from_utf8(output.stdout).expect("utf8"),
        expected_stdout,
        "args {args:?}"
    );
}

#[test]
fn shell_eligible_reports_supported_stage_names() {
    let dir = temp_dir("elig-ok");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let cases: &[(&str, &str)] = &[
        ("cat data.txt | grep foo | cut -d: -f1", "cat\ngrep\ncut\n"),
        ("grep foo | wc -l", "grep\nwc\n"),
        ("awk '{print $1}' | sort", "awk\nsort\n"),
        ("awk '{s += $1} END {print s}' | wc -l", "awk\nwc\n"),
        ("jq -r '.name' | sort", "jq\nsort\n"),
        ("cat data.txt | awk '{s += $1} END {print s}'", "cat\nawk\n"),
        ("cat data.txt | cat | wc -l", "cat\ncat\nwc\n"),
    ];
    for (pipeline, expected) in cases {
        assert_shell_eligible_result(&shell_eligible_args(pipeline), &cache, 0, expected);
    }
    let direct = vec![
        OsString::from("shell-eligible"),
        OsString::from("cat a | wc -l"),
    ];
    assert_shell_eligible_result(&direct, &cache, 0, "cat\nwc\n");
    assert!(cache_entries(&cache).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn shell_eligible_rejects_ineligible_pipelines_without_stdout() {
    let dir = temp_dir("elig-no");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let ineligible = [
        "cat data.txt",
        "grep foo",
        "cat data.txt | rg foo",
        "cat data.txt | grep -n foo",
        "cat data.txt | sort -k1",
        "cat data.txt | jq '.name'",
        "cat data.txt | awk '{print $0}'",
        "cat data.txt | head -c 10",
        "wc -l | cat data.txt",
        "cat data.txt && grep foo",
        "cat data.txt > out | wc -l",
        "cat data.txt; grep foo",
        "cat $FILE | wc -l",
        "cat *.txt | wc -l",
        "cat data.txt | grep 'unterminated",
        "cat data.txt |",
        "| cat data.txt",
        "if true; then cat data.txt; fi",
        "cat data.txt || wc -l",
        "# comment",
        "",
        "   \t ",
    ];
    for pipeline in ineligible {
        assert_shell_eligible_result(&shell_eligible_args(pipeline), &cache, 1, "");
    }
    assert!(cache_entries(&cache).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn shell_eligible_usage_errors_exit_two() {
    let dir = temp_dir("elig-usage");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let cases: &[&[&str]] = &[
        &["shell-eligible"],
        &["shell-eligible", "--"],
        &["shell-eligible", "--", "cat a | wc -l", "extra"],
        &["shell-eligible", "cat a | wc -l", "extra"],
        &["shell-eligible", "--wat"],
    ];
    for items in cases {
        let args: Vec<OsString> = items.iter().map(OsString::from).collect();
        assert_shell_eligible_result(&args, &cache, 2, "");
    }
    let non_utf8 = vec![
        OsString::from("shell-eligible"),
        OsString::from("--"),
        OsString::from_vec(vec![b'c', b'a', b't', 0xff]),
    ];
    assert_shell_eligible_result(&non_utf8, &cache, 2, "");
    assert!(cache_entries(&cache).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn empty_pipeline_runs_host_fallback_and_explains_under_any_locale() {
    let dir = temp_dir("empty-pipe");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    for pipeline in ["", "   ", "\t\n"] {
        let pj = run_pj(pipeline, &cache, &[], None);
        let host = run_host("/bin/sh", pipeline, &cache, &[], None);
        assert_same(&pj, &host, &format!("empty run {pipeline:?}"));
        assert_eq!(code(&pj), 0);
        assert!(pj.stdout.is_empty());
        let expected = format!(
            "Pipeline: {pipeline}\nWhole-pipeline fallback (empty pipeline)\nParallel: serial (reason=fallback present)\n"
        );
        for envs in [&[][..], &[("LC_ALL", "C.UTF-8")][..]] {
            let explain = run_str_args(
                &pj_path(),
                &["--explain", "--", pipeline],
                &cache,
                envs,
                None,
            );
            assert_eq!(code(&explain), 0, "{pipeline:?} {envs:?}");
            assert_eq!(
                String::from_utf8(explain.stdout).expect("utf8"),
                expected,
                "{pipeline:?} {envs:?}"
            );
        }
    }
    assert!(cache_entries(&cache).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn shell_eligible_has_no_input_or_tool_side_effects() {
    let dir = temp_dir("elig-side");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let args = shell_eligible_args("cat /definitely/missing/file | wc -l");
    let output = run_os(&pj_path(), &args, &cache, &[("PATH", "")], None);
    assert_eq!(code(&output), 0);
    assert_eq!(output.stdout, b"cat\nwc\n");
    assert!(cache_entries(&cache).is_empty());
    let entries: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("read dir")
        .map(|entry| entry.expect("entry").path())
        .collect();
    assert_eq!(entries, vec![cache]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn wrapper_eligible_calls_match_pj_and_host() {
    let w = wrappers("eligible");
    let input = write_file(&w.dir, "input.txt", b"foo one\nbar two\nfoo three\n");
    let pipeline = format!("cat {} | grep foo | wc -l", shell_quote(&input));
    let reference_pj = run_pj(&pipeline, &w.cache, &[], None);
    let host = run_host("/bin/sh", &pipeline, &w.cache, &[], None);
    assert_same(&reference_pj, &host, "explicit pj vs host");
    let sh = run_str_args(&w.pj_sh, &["-c", &pipeline], &w.cache, &[], None);
    let bash = run_str_args(&w.pj_bash, &["-c", &pipeline], &w.cache, &[], None);
    assert_same(&sh, &reference_pj, "pj-sh vs pj");
    assert_same(&bash, &reference_pj, "pj-bash vs pj");
    assert!(!sh.stdout.is_empty());

    let stdin_pipeline = "grep foo | wc -l";
    let stdin_data = b"foo a\nnope\nfoo b\n";
    let stdin_reference = run_pj(stdin_pipeline, &w.cache, &[], Some(stdin_data));
    let stdin_host = run_host("/bin/sh", stdin_pipeline, &w.cache, &[], Some(stdin_data));
    let stdin_sh = run_str_args(
        &w.pj_sh,
        &["-c", stdin_pipeline],
        &w.cache,
        &[],
        Some(stdin_data),
    );
    assert_same(&stdin_reference, &stdin_host, "stdin pj vs host");
    assert_same(&stdin_sh, &stdin_reference, "stdin pj-sh vs pj");
    let _ = std::fs::remove_dir_all(&w.dir);
}

#[test]
fn wrapper_routes_eligible_awk_sum_through_pj_jit_cache() {
    let w = wrappers("tier2");
    let input = write_file(&w.dir, "num.txt", b"1\n2.5\n-3\n");
    let pipeline = format!(
        "cat {} | awk '{{s += $1}} END {{print s}}'",
        shell_quote(&input)
    );
    let sh = run_str_args(&w.pj_sh, &["-c", &pipeline], &w.cache, &[], None);
    let reference = run_pj(&pipeline, &w.cache, &[], None);
    let host = run_host("/bin/sh", &pipeline, &w.cache, &[], None);
    assert_same(&sh, &reference, "pj-sh awk sum vs pj");
    assert_same(&sh, &host, "pj-sh awk sum vs host");
    assert_eq!(cache_entries(&w.cache).len(), 1);
    let _ = std::fs::remove_dir_all(&w.dir);
}

fn compare_wrapper_to_host(
    program: &Path,
    host_shell: &str,
    args: &[&str],
    cache: &Path,
    envs: &[(&str, &str)],
    stdin: Option<&[u8]>,
    label: &str,
) -> Output {
    let wrapper = run_str_args(program, args, cache, envs, stdin);
    let host = run_str_args(Path::new(host_shell), args, cache, envs, stdin);
    assert_same(&wrapper, &host, label);
    wrapper
}

#[test]
fn wrapper_passthrough_preserves_script_argv_env_and_status() {
    let w = wrappers("passthrough");
    let script = write_file(
        &w.dir,
        "script.sh",
        b"printf '%s|%s|%s|%s|%s\\n' \"$0\" \"$#\" \"$1\" \"$2\" \"$PJ_TEST_ENV\"\n",
    );
    let script_text = script.to_str().expect("utf8 script path").to_owned();
    let args = [script_text.as_str(), "alpha", "beta"];
    for (wrapper, shell) in [(&w.pj_sh, "/bin/sh"), (&w.pj_bash, "/bin/bash")] {
        let output = compare_wrapper_to_host(
            wrapper,
            shell,
            &args,
            &w.cache,
            &[("PJ_TEST_ENV", "hello")],
            None,
            "script file passthrough",
        );
        assert_eq!(code(&output), 0);
    }
    let expr = "printf '%s|%s\\n' \"$0\" \"$1\"";
    let extra = ["-c", expr, "one", "two"];
    for (wrapper, shell) in [(&w.pj_sh, "/bin/sh"), (&w.pj_bash, "/bin/bash")] {
        let output = compare_wrapper_to_host(
            wrapper,
            shell,
            &extra,
            &w.cache,
            &[],
            None,
            "-c extra args passthrough",
        );
        assert_eq!(output.stdout, b"one|two\n");
    }
    for shell in ["/bin/sh", "/bin/bash"] {
        let wrapper = if shell == "/bin/sh" {
            &w.pj_sh
        } else {
            &w.pj_bash
        };
        for args in [
            &["-e", "-c", "exit 7"][..],
            &["-ec", "exit 5"][..],
            &["-c", "exit 9"][..],
        ] {
            let output =
                compare_wrapper_to_host(wrapper, shell, args, &w.cache, &[], None, "options");
            assert_ne!(code(&output), 0);
        }
    }
    let _ = std::fs::remove_dir_all(&w.dir);
}

#[test]
fn wrapper_login_shell_flag_passes_through() {
    let w = wrappers("login-flag");
    let home = w.dir.to_str().expect("utf8 temp").to_owned();
    for (wrapper, shell) in [(&w.pj_sh, "/bin/sh"), (&w.pj_bash, "/bin/bash")] {
        let output = compare_wrapper_to_host(
            wrapper,
            shell,
            &["-lc", "exit 6"],
            &w.cache,
            &[("HOME", home.as_str())],
            None,
            "login -lc passthrough",
        );
        assert_eq!(code(&output), 6);
    }
    let _ = std::fs::remove_dir_all(&w.dir);
}

fn write_lines(path: &Path, lines: &[u8]) {
    std::fs::write(path, lines).expect("write fixture");
}

fn assert_wrapper_pipeline_parity(w: &Wrappers, pipeline: &str, expected_status: i32) {
    let reference = run_pj(pipeline, &w.cache, &[], None);
    let host = run_host("/bin/sh", pipeline, &w.cache, &[], None);
    assert_same(&reference, &host, "explicit pj vs host");
    assert_eq!(code(&host), expected_status, "host status for {pipeline}");
    for wrapper in [&w.pj_sh, &w.pj_bash] {
        let output = run_str_args(wrapper, &["-c", pipeline], &w.cache, &[], None);
        assert_same(&output, &reference, "wrapper vs pj");
        assert_eq!(code(&output), expected_status, "wrapper status");
    }
}

#[test]
fn wrapper_safety_matrix_matches_host_and_pj() {
    let w = wrappers("matrix");
    let input = w.dir.join("input.txt");
    write_lines(&input, b"foo line\nbar line\n");
    let binary = w.dir.join("binary.dat");
    write_lines(&binary, b"1 2\n3\0 99\n4\n");
    let big = w.dir.join("big.txt");
    let mut big_bytes = b"HEAD_MARKER\n".to_vec();
    for _ in 0..50_000 {
        big_bytes.extend_from_slice(b"row line\n");
    }
    write_lines(&big, &big_bytes);
    let cases: Vec<(String, i32)> = vec![
        (format!("cat {} | grep foo | wc -l", shell_quote(&input)), 0),
        (
            format!(
                "cat {} | awk '{{s += $1}} END {{print s}}'",
                shell_quote(&binary)
            ),
            0,
        ),
        (format!("cat {} | head -n 1", shell_quote(&big)), 0),
        (format!("cat {} | grep nomatch", shell_quote(&input)), 1),
        (
            format!("cat {} | grep nomatch | wc -l", shell_quote(&input)),
            0,
        ),
    ];
    for (pipeline, expected_status) in &cases {
        assert_wrapper_pipeline_parity(&w, pipeline, *expected_status);
    }
    let _ = std::fs::remove_dir_all(&w.dir);
}

#[test]
fn wrapper_passthrough_handles_stdin_empty_and_non_utf8() {
    let w = wrappers("passthrough-edge");
    let stdin_script = b"printf 'stdin-ok\\n'\n";
    let wrapper_sh = run_str_args(&w.pj_sh, &[], &w.cache, &[], Some(stdin_script));
    let host_sh = run_str_args(Path::new("/bin/sh"), &[], &w.cache, &[], Some(stdin_script));
    assert_same(&wrapper_sh, &host_sh, "stdin script pj-sh");
    assert_eq!(wrapper_sh.stdout, b"stdin-ok\n");
    let wrapper_bash = run_str_args(&w.pj_bash, &[], &w.cache, &[], Some(stdin_script));
    let host_bash = run_str_args(
        Path::new("/bin/bash"),
        &[],
        &w.cache,
        &[],
        Some(stdin_script),
    );
    assert_same(&wrapper_bash, &host_bash, "stdin script pj-bash");

    for (wrapper, shell) in [(&w.pj_sh, "/bin/sh"), (&w.pj_bash, "/bin/bash")] {
        let empty = compare_wrapper_to_host(
            wrapper,
            shell,
            &["-c", ""],
            &w.cache,
            &[],
            None,
            "empty pipeline",
        );
        assert_eq!(code(&empty), 0);
        assert!(empty.stdout.is_empty());
        let pipeline = OsString::from_vec(b"exit 4 #\xff".to_vec());
        let args = vec![OsString::from("-c"), pipeline];
        let wrapped = run_os(wrapper, &args, &w.cache, &[], None);
        let host = run_os(Path::new(shell), &args, &w.cache, &[], None);
        assert_same(&wrapped, &host, "non-UTF-8 pipeline");
        assert_eq!(code(&wrapped), 4);
    }
    let _ = std::fs::remove_dir_all(&w.dir);
}

#[test]
fn wrapper_pj_disable_and_sh_vs_bash_guard_scope() {
    let w = wrappers("guards-basic");
    let input = write_file(&w.dir, "input.txt", b"foo line\nbar line\n");
    let fake_bin = fake_grep_bin(&w.dir);
    let path = path_with(&fake_bin);
    let pipeline = format!("cat {} | grep foo", shell_quote(&input));
    let env_with_path = [("PATH", path.as_str())];
    let args = ["-c", pipeline.as_str()];

    for (wrapper, shell) in [(&w.pj_sh, "/bin/sh"), (&w.pj_bash, "/bin/bash")] {
        let routed = run_str_args(wrapper, &args, &w.cache, &env_with_path, None);
        assert_eq!(routed.stdout, b"foo line\n", "routed ignores PATH fake");
        let mut disabled_env = env_with_path.to_vec();
        disabled_env.push(("PJ_DISABLE", "1"));
        let disabled = compare_wrapper_to_host(
            wrapper,
            shell,
            &args,
            &w.cache,
            &disabled_env,
            None,
            "PJ_DISABLE passthrough",
        );
        assert_eq!(disabled.stdout, b"FAKE_GREP\n");
        let zero_env = [("PATH", path.as_str()), ("PJ_DISABLE", "0")];
        let zero = run_str_args(wrapper, &args, &w.cache, &zero_env, None);
        assert_eq!(zero.stdout, b"foo line\n", "PJ_DISABLE=0 routes");
    }

    let bash_env_file = write_file(&w.dir, "bashenv.sh", b"grep() { echo BASH_ENV_GREP; }\n");
    let bash_env_text = bash_env_file.to_str().expect("utf8 path").to_owned();
    let sh_guard_cases: [Vec<(&str, &str)>; 3] = [
        {
            let mut env = env_with_path.to_vec();
            env.push(("SHELLOPTS", "pipefail"));
            env
        },
        {
            let mut env = env_with_path.to_vec();
            env.push(("BASH_ENV", bash_env_text.as_str()));
            env
        },
        {
            let mut env = env_with_path.to_vec();
            env.push(("BASH_FUNC_grep%%", "() { echo FUNC_GREP; }"));
            env
        },
    ];
    for env in &sh_guard_cases {
        let routed = run_str_args(&w.pj_sh, &args, &w.cache, env, None);
        assert_eq!(routed.stdout, b"foo line\n", "pj-sh ignores bash guards");
    }
    let empty_bash_env = [("PATH", path.as_str()), ("BASH_ENV", "")];
    let routed = run_str_args(&w.pj_bash, &args, &w.cache, &empty_bash_env, None);
    assert_eq!(
        routed.stdout, b"foo line\n",
        "empty BASH_ENV is not a guard"
    );
    let _ = std::fs::remove_dir_all(&w.dir);
}

#[test]
fn wrapper_bash_guards_pass_through_to_real_bash() {
    let w = wrappers("guards-bash");
    let input = write_file(&w.dir, "input.txt", b"foo line\nbar line\n");
    let fake_bin = fake_grep_bin(&w.dir);
    let path = path_with(&fake_bin);
    let pipeline = format!("cat {} | grep foo", shell_quote(&input));
    let args = ["-c", pipeline.as_str()];
    let bash_env_file = write_file(&w.dir, "bashenv.sh", b"grep() { echo BASH_ENV_GREP; }\n");
    let bash_env_text = bash_env_file.to_str().expect("utf8 path").to_owned();

    let shellopts = [("PATH", path.as_str()), ("SHELLOPTS", "pipefail")];
    let output = compare_wrapper_to_host(
        &w.pj_bash,
        "/bin/bash",
        &args,
        &w.cache,
        &shellopts,
        None,
        "SHELLOPTS pipefail",
    );
    assert_eq!(output.stdout, b"FAKE_GREP\n");
    let bashenv = [
        ("PATH", path.as_str()),
        ("BASH_ENV", bash_env_text.as_str()),
    ];
    let output = compare_wrapper_to_host(
        &w.pj_bash,
        "/bin/bash",
        &args,
        &w.cache,
        &bashenv,
        None,
        "BASH_ENV",
    );
    assert_eq!(output.stdout, b"BASH_ENV_GREP\n");
    let bash_func = [
        ("PATH", path.as_str()),
        ("BASH_FUNC_grep%%", "() { echo FUNC_GREP; }"),
    ];
    let output = compare_wrapper_to_host(
        &w.pj_bash,
        "/bin/bash",
        &args,
        &w.cache,
        &bash_func,
        None,
        "exported function",
    );
    assert_eq!(output.stdout, b"FUNC_GREP\n");
    let unrelated_function = [
        ("PATH", path.as_str()),
        ("BASH_FUNC_awk%%", "() { echo FUNC_AWK; }"),
    ];
    let routed = run_str_args(&w.pj_bash, &args, &w.cache, &unrelated_function, None);
    assert_eq!(routed.stdout, b"foo line\n");
    let _ = std::fs::remove_dir_all(&w.dir);
}

#[test]
fn wrapper_non_c_locale_delegates_to_host_sh() {
    let w = wrappers("locale");
    let input = write_file(&w.dir, "input.txt", b"foo line\nbar line\n");
    let fake_bin = fake_grep_bin(&w.dir);
    let path = path_with(&fake_bin);
    let pipeline = format!("cat {} | grep foo", shell_quote(&input));
    let args = ["-c", pipeline.as_str()];
    let locale_cases: [&[(&str, &str)]; 2] = [
        &[("LC_ALL", "C.UTF-8"), ("PATH", path.as_str())],
        &[
            ("LC_ALL", ""),
            ("LANG", "en_US.UTF-8"),
            ("PATH", path.as_str()),
        ],
    ];
    for envs in locale_cases {
        for wrapper in [&w.pj_sh, &w.pj_bash] {
            let output = compare_wrapper_to_host(
                wrapper,
                "/bin/sh",
                &args,
                &w.cache,
                envs,
                None,
                "non-C locale wrapper",
            );
            assert_eq!(output.stdout, b"FAKE_GREP\n");
        }
        let explicit = run_str_args(&pj_path(), &["--", pipeline.as_str()], &w.cache, envs, None);
        let host = run_host("/bin/sh", &pipeline, &w.cache, envs, None);
        assert_same(&explicit, &host, "non-C locale explicit pj");
        assert_eq!(explicit.stdout, b"FAKE_GREP\n");
    }
    let _ = std::fs::remove_dir_all(&w.dir);
}

fn shadow_path(dir: &Path) -> String {
    let shadow = dir.join("shadow-bin");
    std::fs::create_dir_all(&shadow).expect("shadow bin");
    for name in ["sh", "bash", "pj-sh", "pj-bash"] {
        write_executable(&shadow.join(name), "#!/bin/sh\necho SHADOW\nexit 99\n");
    }
    path_with(&shadow)
}

#[test]
fn wrapper_passthrough_ignores_path_shadow() {
    let w = wrappers("shadow-pass");
    let path = shadow_path(&w.dir);
    let envs = [("PATH", path.as_str())];
    let sh_exit = run_str_args(&w.pj_sh, &["-c", "exit 3"], &w.cache, &envs, None);
    assert_eq!(code(&sh_exit), 3);
    assert!(sh_exit.stdout.is_empty());
    let bash_exit = run_str_args(&w.pj_bash, &["-c", "exit 3"], &w.cache, &envs, None);
    assert_eq!(code(&bash_exit), 3);
    assert!(bash_exit.stdout.is_empty());
    let ineligible = run_str_args(&w.pj_sh, &["-c", "printf hi"], &w.cache, &envs, None);
    assert_eq!(code(&ineligible), 0);
    assert_eq!(ineligible.stdout, b"hi");
    let _ = std::fs::remove_dir_all(&w.dir);
}

#[test]
fn wrapper_eligible_routes_in_process_despite_path_shadow() {
    let w = wrappers("shadow-eligible");
    let input = write_file(&w.dir, "input.txt", b"foo line\nbar line\n");
    let path = shadow_path(&w.dir);
    let envs = [("PATH", path.as_str())];
    let pipeline = format!("cat {} | grep foo", shell_quote(&input));
    let eligible = run_str_args(&w.pj_sh, &["-c", &pipeline], &w.cache, &envs, None);
    assert_eq!(code(&eligible), 0);
    assert_eq!(eligible.stdout, b"foo line\n");
    let _ = std::fs::remove_dir_all(&w.dir);
}

#[test]
fn pj_help_lists_new_entry_points() {
    let dir = temp_dir("help");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let help = run_str_args(&pj_path(), &["--help"], &cache, &[], None);
    assert_eq!(code(&help), 0);
    let help_text = String::from_utf8(help.stdout).expect("utf8 help");
    for expected in [
        "Usage: pj [--jobs N] [--explain] [--] '<pipeline>'\n",
        "       pj shell-eligible [--] '<pipeline>'\n",
        "       pj init zsh|bash|fish\n",
        "       pj-sh -c '<pipeline>'\n",
        "       pj-bash -c '<pipeline>'\n",
        "Options:\n",
        "  --jobs N",
        "  --explain",
        "  -h, --help",
        "  -V, --version",
        "Exit codes:\n",
        "  0  success\n",
        "  1  shell-eligible not eligible, runtime error, or pipeline failure\n",
        "  2  usage error\n",
    ] {
        assert!(help_text.contains(expected), "missing {expected:?}");
    }
    assert!(
        !help_text.contains("Try 'pj --help'."),
        "help must not point to itself: {help_text:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn subcommand_help_exits_zero() {
    let dir = temp_dir("subhelp");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let cases: &[(&[&str], &[&str])] = &[
        (
            &["init", "--help"],
            &[
                "Usage: pj init zsh|bash|fish\n",
                "Print the interactive shell hook",
                "Exit codes:\n",
                "  0  success\n",
                "  2  usage error\n",
            ],
        ),
        (
            &["init", "-h"],
            &["Usage: pj init zsh|bash|fish\n", "Exit codes:\n"],
        ),
        (
            &["shell-eligible", "--help"],
            &[
                "Usage: pj shell-eligible [--] '<pipeline>'\n",
                "Print one supported stage command name per line",
                "Exit codes:\n",
                "  0  eligible\n",
                "  1  not eligible\n",
                "  2  usage error\n",
            ],
        ),
        (
            &["shell-eligible", "-h"],
            &[
                "Usage: pj shell-eligible [--] '<pipeline>'\n",
                "Exit codes:\n",
            ],
        ),
    ];
    for (args, expected) in cases {
        let owned: Vec<OsString> = args.iter().map(OsString::from).collect();
        let output = run_os(&pj_path(), &owned, &cache, &[], None);
        assert_eq!(code(&output), 0, "args {args:?}");
        let text = String::from_utf8(output.stdout).expect("utf8 help");
        for needle in *expected {
            assert!(text.contains(needle), "missing {needle:?} in {text:?}");
        }
    }
    assert!(cache_entries(&cache).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn explicit_pj_dispatch_is_unaffected_by_disable_and_argv0() {
    let dir = temp_dir("normal");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let version = run_str_args(&pj_path(), &["--version"], &cache, &[], None);
    assert_eq!(code(&version), 0);
    let version_prefix = format!("pj {}", env!("CARGO_PKG_VERSION"));
    assert!(String::from_utf8_lossy(&version.stdout).starts_with(&version_prefix));

    let input = write_file(&dir, "input.txt", b"foo line\nbar line\n");
    let pipeline = format!("cat {} | grep foo", shell_quote(&input));
    let disabled = run_str_args(
        &pj_path(),
        &["--", &pipeline],
        &cache,
        &[("PJ_DISABLE", "1")],
        None,
    );
    let host = run_host("/bin/sh", &pipeline, &cache, &[], None);
    assert_same(&disabled, &host, "explicit pj with PJ_DISABLE");
    assert_eq!(disabled.stdout, b"foo line\n");

    let other_name = dir.join("my-pj");
    symlink(pj_path(), &other_name).expect("symlink other name");
    let wrong = run_str_args(&other_name, &["-c", &pipeline], &cache, &[], None);
    assert_eq!(code(&wrong), 2);
    let explained = run_str_args(
        &pj_path(),
        &["--explain", "--", &pipeline],
        &cache,
        &[("PJ_DISABLE", "1")],
        None,
    );
    assert_eq!(code(&explained), 0);
    assert!(String::from_utf8_lossy(&explained.stdout).contains("Stage 2: supported"));
    let probe = run_os(
        &pj_path(),
        &shell_eligible_args(&pipeline),
        &cache,
        &[("PJ_DISABLE", "1")],
        None,
    );
    assert_eq!(code(&probe), 0);
    assert_eq!(probe.stdout, b"cat\ngrep\n");
    let _ = std::fs::remove_dir_all(&dir);
}
