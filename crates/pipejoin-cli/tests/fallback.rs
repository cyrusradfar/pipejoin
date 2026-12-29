//! Integration tests for hybrid fallback, whole fallback, and the locale gate.

mod support;

use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use support::{BoundedOutput, run_bounded, spawn_fifo_writer};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

const LOCALE_KEYS: [&str; 5] = ["LC_ALL", "LC_CTYPE", "LC_COLLATE", "LC_NUMERIC", "LANG"];

fn temp_dir(tag: &str) -> PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("pj-fb-{tag}-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mk dir");
    dir
}

fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
}

fn apply_env(command: &mut Command, cache: &Path, envs: &[(&str, &str)]) {
    for key in LOCALE_KEYS {
        command.env_remove(key);
    }
    command.env("LC_ALL", "C");
    command.env("PIPEJOIN_CACHE_DIR", cache);
    for (key, value) in envs {
        command.env(key, value);
    }
}

fn pj_command(pipeline: &str, cache: &Path, envs: &[(&str, &str)]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pj"));
    apply_env(&mut command, cache, envs);
    command.arg("--").arg(pipeline);
    command
}

fn host_command(pipeline: &str, envs: &[(&str, &str)]) -> Command {
    let mut command = Command::new("/bin/sh");
    for key in LOCALE_KEYS {
        command.env_remove(key);
    }
    command.env("LC_ALL", "C");
    for (key, value) in envs {
        command.env(key, value);
    }
    command.arg("-c").arg(pipeline);
    command
}

fn run_pj(pipeline: &str, cache: &Path, envs: &[(&str, &str)]) -> Output {
    pj_command(pipeline, cache, envs)
        .stdin(Stdio::null())
        .output()
        .expect("run pj")
}

fn run_pj_stdin(pipeline: &str, cache: &Path, envs: &[(&str, &str)], data: &[u8]) -> Output {
    let mut child = pj_command(pipeline, cache, envs)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn pj");
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(data).expect("write pj stdin");
    }
    child.wait_with_output().expect("pj output")
}

fn run_host(pipeline: &str, envs: &[(&str, &str)], data: Option<&[u8]>) -> Output {
    let mut command = host_command(pipeline, envs);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    match data {
        Some(bytes) => {
            command.stdin(Stdio::piped());
            let mut child = command.spawn().expect("spawn host");
            if let Some(mut stdin) = child.stdin.take() {
                stdin.write_all(bytes).expect("write host stdin");
            }
            child.wait_with_output().expect("host output")
        }
        None => command.stdin(Stdio::null()).output().expect("host output"),
    }
}

fn code(output: &Output) -> i32 {
    output.status.code().unwrap_or(-1)
}

fn assert_pj_matches_host(pipeline: &str, cache: &Path, stdin: Option<&[u8]>) {
    let pj = match stdin {
        Some(data) => run_pj_stdin(pipeline, cache, &[], data),
        None => run_pj(pipeline, cache, &[]),
    };
    let host = run_host(pipeline, &[], stdin);
    assert_eq!(pj.stdout, host.stdout, "stdout mismatch for {pipeline}");
    assert_eq!(code(&pj), code(&host), "status mismatch for {pipeline}");
}

fn explain_pj(pipeline: &str, jobs: &str, cache: &Path, envs: &[(&str, &str)]) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pj"));
    apply_env(&mut command, cache, envs);
    command.args(["--explain", "--jobs", jobs, "--", pipeline]);
    let output = command.stdin(Stdio::null()).output().expect("run explain");
    assert_eq!(code(&output), 0);
    String::from_utf8(output.stdout).expect("utf8 explain")
}

fn assert_no_cache_entries(cache: &Path) {
    let entries: Vec<_> = std::fs::read_dir(cache).expect("read cache").collect();
    assert!(entries.is_empty());
}

fn run_with_timeout(mut command: Command, timeout: Duration) -> Output {
    command.stdin(Stdio::null());
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child: Child = command.spawn().expect("spawn timed");
    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let stdout_reader = std::thread::spawn(move || {
        let mut data = Vec::new();
        if let Some(mut pipe) = stdout_pipe {
            pipe.read_to_end(&mut data).expect("read stdout");
        }
        data
    });
    let stderr_reader = std::thread::spawn(move || {
        let mut data = Vec::new();
        if let Some(mut pipe) = stderr_pipe {
            pipe.read_to_end(&mut data).expect("read stderr");
        }
        data
    });
    let deadline = Instant::now() + timeout;
    let status = loop {
        if let Some(status) = child.try_wait().expect("try_wait") {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("pipeline timed out");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let stdout = stdout_reader.join().expect("stdout thread");
    let stderr = stderr_reader.join().expect("stderr thread");
    Output {
        status,
        stdout,
        stderr,
    }
}

#[test]
fn whole_pipeline_fallback_matches_direct_sh() {
    let dir = temp_dir("whole");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    for pipeline in [
        "printf 'a\\n' && printf 'b\\n'",
        "printf '%s\\n' \"$(printf sub)\"",
        "printf 'unterminated",
        "if true; then printf x",
    ] {
        assert_pj_matches_host(pipeline, &cache, None);
    }
    let output_file = dir.join("redir.txt");
    let pipeline = format!("printf 'b\\na\\n' | sort > {}", shell_quote(&output_file));
    let pj = run_pj(&pipeline, &cache, &[]);
    let host = run_host(&pipeline, &[], None);
    assert_eq!(code(&pj), code(&host));
    assert_eq!(std::fs::read(&output_file).expect("redir file"), b"a\nb\n");
    assert_no_cache_entries(&cache);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hybrid_pipelines_with_real_commands_match_host() {
    let dir = temp_dir("hybrid");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let input = dir.join("in.txt");
    std::fs::write(&input, b"a:1\nb:2\na:3\n").expect("write input");
    let pipelines = [
        "printf 'b\\na\\n' | sort".to_owned(),
        "seq 1 3 | tr 1 9".to_owned(),
        format!("cat {} | grep -a a | sed 's/a/X/'", shell_quote(&input)),
        "printf '1\\n2\\n3\\n' | sort -k1,1n | grep -a 2 | sed 's/2/X/' | wc -l".to_owned(),
        "printf 'b\\na\\nb\\n' | grep -a a | sort | wc -l | sed 's/^/N=/'".to_owned(),
        "sh -c 'exit 7'".to_owned(),
        "definitely_missing_command_xyz | wc -l".to_owned(),
        "definitely_missing_command_xyz".to_owned(),
    ];
    for pipeline in &pipelines {
        assert_pj_matches_host(pipeline, &cache, None);
    }
    let stdin_pipeline = "grep -a needle | wc -l";
    assert_pj_matches_host(stdin_pipeline, &cache, Some(b"needle 1\nother\nneedle 2\n"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn binary_cat_pipe_grep_fallback_preserves_pipe_topology() {
    let dir = temp_dir("binarypipe");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let data = dir.join("binary.dat");
    std::fs::write(&data, b"foo\nbar\0baz\nfoobar\n").expect("write binary");
    let pipeline = format!("cat {} | grep foo", shell_quote(&data));
    let explain = explain_pj(&pipeline, "4", &cache, &[]);
    assert!(explain.contains(
        "Stage 2: opaque | grep foo | op=grep | Tier 1 | group=none | fallback=profile fallback\n"
    ));
    assert!(explain.contains("Parallel: serial (reason=fallback present)\n"));
    assert_pj_matches_host(&pipeline, &cache, None);
    let missing = dir.join("missing.dat");
    let missing_pipeline = format!("cat {} | grep foo", shell_quote(&missing));
    assert_pj_matches_host(&missing_pipeline, &cache, None);
    assert_no_cache_entries(&cache);
    let _ = std::fs::remove_dir_all(&dir);
}

fn large_fallback_file(dir: &Path) -> PathBuf {
    let path = dir.join("large.txt");
    let mut file = std::io::BufWriter::new(std::fs::File::create(&path).expect("create"));
    let line = b"row:other:payload-xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\n";
    let mut written = 0_usize;
    while written < 8 * 1024 * 1024 + 4096 {
        file.write_all(line).expect("write");
        written += line.len();
    }
    file.write_all(b"row:needle:1\nrow:needle:2\n")
        .expect("write needles");
    file.flush().expect("flush");
    path
}

#[test]
fn large_fallback_pipeline_is_serial_and_matches_host() {
    let dir = temp_dir("largefb");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let large = large_fallback_file(&dir);
    let pipeline = format!("cat {} | grep needle | sed 's/ne/NE/'", shell_quote(&large));
    let explain = explain_pj(&pipeline, "4", &cache, &[]);
    assert!(explain.contains("Parallel: serial (reason=fallback present)\n"));
    assert!(!explain.contains("Parallel: enabled"));
    assert_pj_matches_host(&pipeline, &cache, None);
    assert_no_cache_entries(&cache);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn early_head_stop_exits_promptly_and_reaps_opaque_children() {
    let dir = temp_dir("headstop");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let pipeline = "yes | head -n 1";
    let pj = pj_command(pipeline, &cache, &[]);
    let result = run_with_timeout(pj, Duration::from_secs(5));
    let host = run_host(pipeline, &[], None);
    assert_eq!(result.stdout, b"y\n");
    assert_eq!(host.stdout, result.stdout);
    assert_eq!(code(&result), 0);
    assert_eq!(code(&host), 0);

    let sort_pipeline = "seq 1 20000 | sort -k1,1nr | head -n 1";
    let command = pj_command(sort_pipeline, &cache, &[]);
    let sorted = run_with_timeout(command, Duration::from_secs(10));
    let host_sorted = run_host(sort_pipeline, &[], None);
    assert_eq!(&sorted.stdout, &host_sorted.stdout);
    assert_eq!(code(&sorted), code(&host_sorted));
    assert_eq!(code(&sorted), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

fn mkfifo(path: &Path) {
    let status = Command::new("mkfifo")
        .arg(path)
        .status()
        .expect("run mkfifo");
    assert!(status.success(), "mkfifo failed for {}", path.display());
}

fn explain_bounded(pipeline: &str, cache: &Path, stdin_file: Option<&Path>) -> BoundedOutput {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pj"));
    apply_env(&mut command, cache, &[]);
    command.args(["--explain", "--jobs", "4", "--", pipeline]);
    if let Some(path) = stdin_file {
        command.stdin(Stdio::from(
            std::fs::File::open(path).expect("open stdin file"),
        ));
    }
    run_bounded(&mut command, Duration::from_secs(3))
}

fn run_bounded_parity(pipeline: &str, cache: &Path) {
    let mut pj_command = pj_command(pipeline, cache, &[]);
    let pj = run_bounded(&mut pj_command, Duration::from_secs(5));
    assert!(!pj.timed_out, "pj timed out for {pipeline}");
    let mut host_command = host_command(pipeline, &[]);
    let host = run_bounded(&mut host_command, Duration::from_secs(5));
    assert!(!host.timed_out, "host timed out for {pipeline}");
    assert_eq!(pj.stdout, host.stdout, "stdout mismatch for {pipeline}");
    assert_eq!(pj.code(), host.code(), "status mismatch for {pipeline}");
}

fn run_with_stdin_file(command: &mut Command, path: &Path) -> BoundedOutput {
    command.stdin(Stdio::from(
        std::fs::File::open(path).expect("open stdin path"),
    ));
    run_bounded(command, Duration::from_secs(5))
}

#[test]
fn bounded_timeout_helper_kills_hanging_pipeline() {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "sleep 30"]);
    let started = Instant::now();
    let result = run_bounded(&mut command, Duration::from_millis(150));
    assert!(result.timed_out, "hanging pipeline must time out");
    assert!(result.stderr.is_empty());
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn directory_input_falls_back_and_matches_host_oracle_bytes() {
    let dir = temp_dir("dirinput");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let subdir = dir.join("subdir");
    std::fs::create_dir_all(&subdir).expect("subdir");
    for pipeline in [
        format!("cat {} | wc -l", shell_quote(&subdir)),
        format!("cat {}", shell_quote(&subdir)),
    ] {
        let explain = explain_pj(&pipeline, "4", &cache, &[]);
        assert!(explain.contains("Whole-pipeline fallback (non-regular input)\n"));
        assert!(explain.contains("Parallel: serial (reason=fallback present)\n"));
        run_bounded_parity(&pipeline, &cache);
    }
    assert_no_cache_entries(&cache);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fifo_input_explains_promptly_and_one_shot_writer_matches_host() {
    let dir = temp_dir("fifo");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let fifo = dir.join("input.fifo");
    mkfifo(&fifo);
    let pipeline = format!("cat {} | wc -l", shell_quote(&fifo));
    let explain = explain_bounded(&pipeline, &cache, None);
    assert!(!explain.timed_out, "--explain must not block on FIFO");
    assert_eq!(explain.code(), 0);
    let explain_text = String::from_utf8_lossy(&explain.stdout);
    assert!(explain_text.contains("Whole-pipeline fallback (non-regular input)\n"));

    let pj_fifo = dir.join("pj.fifo");
    let host_fifo = dir.join("host.fifo");
    mkfifo(&pj_fifo);
    mkfifo(&host_fifo);
    let pj_pipeline = format!("cat {} | wc -l", shell_quote(&pj_fifo));
    let host_pipeline = format!("cat {} | wc -l", shell_quote(&host_fifo));
    let pj_writer = spawn_fifo_writer(&pj_fifo, b"alpha\nbeta\n");
    let mut pj_cmd = pj_command(&pj_pipeline, &cache, &[]);
    let pj = run_bounded(&mut pj_cmd, Duration::from_secs(5));
    pj_writer.join().expect("pj fifo writer");
    let host_writer = spawn_fifo_writer(&host_fifo, b"alpha\nbeta\n");
    let mut host_cmd = host_command(&host_pipeline, &[]);
    let host = run_bounded(&mut host_cmd, Duration::from_secs(5));
    host_writer.join().expect("host fifo writer");
    assert!(!pj.timed_out, "pj hung on one-shot FIFO");
    assert!(!host.timed_out, "host hung on one-shot FIFO");
    assert_eq!(pj.stdout, host.stdout);
    assert_eq!(pj.code(), host.code());
    assert_no_cache_entries(&cache);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn symlink_device_socket_and_mixed_operands_use_host_fallback() {
    use std::os::unix::fs::symlink;
    use std::os::unix::net::UnixListener;

    let dir = temp_dir("special");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let subdir = dir.join("subdir");
    std::fs::create_dir_all(&subdir).expect("subdir");
    let link = dir.join("link-to-dir");
    symlink(&subdir, &link).expect("symlink dir");
    let data = dir.join("data.txt");
    std::fs::write(&data, b"one\ntwo\n").expect("write data");
    let socket = dir.join("input.sock");
    let _listener = UnixListener::bind(&socket).expect("bind socket");
    let pipelines = [
        format!("cat {} | wc -l", shell_quote(&link)),
        "cat /dev/null | tr a-z A-Z".to_owned(),
        format!("cat {} {} | wc -l", shell_quote(&data), shell_quote(&link)),
        format!("cat {} | wc -l", shell_quote(&socket)),
    ];
    for pipeline in pipelines {
        let explain = explain_pj(&pipeline, "4", &cache, &[]);
        assert!(
            explain.contains("Whole-pipeline fallback (non-regular input)\n"),
            "missing non-regular detail for {pipeline}:\n{explain}"
        );
        run_bounded_parity(&pipeline, &cache);
    }
    assert_no_cache_entries(&cache);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stdin_directory_falls_back_for_single_stage_and_pipeline() {
    let dir = temp_dir("stdindir");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let stdin_dir = dir.join("stdin-dir");
    std::fs::create_dir_all(&stdin_dir).expect("stdin dir");
    for pipeline in ["wc -l", "wc -l | cat"] {
        let mut pj_cmd = pj_command(pipeline, &cache, &[]);
        let pj = run_with_stdin_file(&mut pj_cmd, &stdin_dir);
        let mut host_cmd = host_command(pipeline, &[]);
        let host = run_with_stdin_file(&mut host_cmd, &stdin_dir);
        assert!(!pj.timed_out, "pj timed out for {pipeline}");
        assert!(!host.timed_out, "host timed out for {pipeline}");
        assert_eq!(pj.stdout, host.stdout, "stdout mismatch for {pipeline}");
        assert_eq!(pj.code(), host.code(), "status mismatch for {pipeline}");
    }
    let explain = explain_bounded("wc -l", &cache, Some(&stdin_dir));
    assert!(!explain.timed_out);
    assert_eq!(explain.code(), 0);
    assert!(
        String::from_utf8_lossy(&explain.stdout)
            .contains("Whole-pipeline fallback (non-regular input)\n")
    );
    assert_no_cache_entries(&cache);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_file_keeps_streamed_plan_and_matches_host() {
    let dir = temp_dir("missingfb");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let missing = dir.join("missing.txt");
    let pipeline = format!("cat {} | wc -l", shell_quote(&missing));
    let explain = explain_pj(&pipeline, "4", &cache, &[]);
    assert!(!explain.contains("Whole-pipeline fallback"));
    assert!(explain.contains("Stage 1: source | cat"));
    run_bounded_parity(&pipeline, &cache);
    assert_no_cache_entries(&cache);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn locale_gate_fuses_c_environments() {
    let dir = temp_dir("localec");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let data = dir.join("data.txt");
    std::fs::write(&data, b"needle:1\nother:2\n").expect("write data");
    let pipeline = format!("cat {} | grep -a needle | wc -l", shell_quote(&data));
    let c_override = explain_pj(
        &pipeline,
        "4",
        &cache,
        &[("LC_ALL", "C"), ("LANG", "en_US.UTF-8")],
    );
    assert!(c_override.contains("Stage 2: supported"));
    assert!(!c_override.contains("Whole-pipeline fallback"));
    let empty_lc_all = explain_pj(
        &pipeline,
        "4",
        &cache,
        &[
            ("LC_ALL", ""),
            ("LC_CTYPE", "C"),
            ("LC_COLLATE", "C"),
            ("LC_NUMERIC", "C"),
            ("LANG", "en_US.UTF-8"),
        ],
    );
    assert!(empty_lc_all.contains("Stage 2: supported"));
    assert!(!empty_lc_all.contains("Whole-pipeline fallback"));
    assert_no_cache_entries(&cache);
    let _ = std::fs::remove_dir_all(&dir);
}

fn assert_non_c_env(pipeline: &str, cache: &Path, envs: &[(&str, &str)]) {
    let explain = explain_pj(pipeline, "4", cache, envs);
    let expected = format!(
        "Pipeline: {pipeline}\nWhole-pipeline fallback (non-C locale; hint: export LC_ALL=C to fuse)\nParallel: serial (reason=fallback present)\n"
    );
    assert_eq!(explain, expected, "envs {envs:?}");
    let mut pj = pj_command(pipeline, cache, envs);
    let pj_out = pj.stdin(Stdio::null()).output().expect("pj");
    let host_out = run_host(pipeline, envs, None);
    assert_eq!(pj_out.stdout, host_out.stdout, "envs {envs:?}");
    assert_eq!(code(&pj_out), code(&host_out), "envs {envs:?}");
}

#[test]
fn locale_gate_delegates_non_c_environments() {
    let dir = temp_dir("localenc");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("cache");
    let data = dir.join("data.txt");
    std::fs::write(&data, b"needle:1\nother:2\n").expect("write data");
    let pipeline = format!("cat {} | grep -a needle | wc -l", shell_quote(&data));
    let cases: &[&[(&str, &str)]] = &[
        &[("LC_ALL", "C.UTF-8")],
        &[("LC_ALL", ""), ("LANG", "en_US.UTF-8")],
        &[("LC_ALL", ""), ("LANG", "C"), ("LC_COLLATE", "en_US.UTF-8")],
        &[("LC_ALL", ""), ("LANG", "C"), ("LC_NUMERIC", "de_DE.UTF-8")],
    ];
    for envs in cases {
        assert_non_c_env(&pipeline, &cache, envs);
    }
    assert_no_cache_entries(&cache);
    let _ = std::fs::remove_dir_all(&dir);
}
