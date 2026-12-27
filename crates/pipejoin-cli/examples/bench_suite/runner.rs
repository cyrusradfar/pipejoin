//! Benchmark suite runner: plan gate, timing, parity, and raw output writing.

use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File};
use std::io::Read;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::common;
use crate::constants::{
    BOOTSTRAP_SEED, CACHE_MODES, DEFAULT_PATH, DEFAULT_RUNS, DEFAULT_WARMUP, MIN_CLAIM_RUNS,
    SCHEMA_VERSION, SLICE_TARGETS, TOOL_NAMES,
};
use crate::model::{
    CaseDef, META_KEYS, Meta, PlanExpectation, ResultRow, SampleRow, fmt_f64, parse_env_overrides,
    render_meta, render_results, render_samples,
};
use crate::plan::{ParsedPlan, parse_explain, verify_expectation};
use crate::slices;
use crate::timing::bootstrap_median_ci;
use crate::validate::{ClaimInput, evaluate_claim, validate_dataset};

/// Configuration for one `smoke` or `run` invocation.
#[derive(Debug, Clone)]
pub(crate) struct SuiteConfig {
    pub root: PathBuf,
    pub pj: PathBuf,
    pub out_dir: Option<PathBuf>,
    pub smoke: bool,
    pub segment: Option<String>,
    pub case_filter: Option<String>,
    pub runs: Option<u32>,
    pub warmup: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Arm {
    Shell,
    PjSerial,
    PjJ4,
    PjDefault,
    PjSh,
}

impl Arm {
    fn id(self) -> &'static str {
        match self {
            Self::Shell => "shell",
            Self::PjSerial => "pj_serial",
            Self::PjJ4 => "pj_j4",
            Self::PjDefault => "pj_default",
            Self::PjSh => "pj_sh",
        }
    }

    fn jobs(self, effective_jobs: u32) -> u32 {
        match self {
            Self::Shell => 0,
            Self::PjSerial => 1,
            Self::PjJ4 => 4,
            Self::PjDefault | Self::PjSh => effective_jobs,
        }
    }

    fn expected_jobs(self) -> Option<u32> {
        match self {
            Self::PjSerial => Some(1),
            Self::PjJ4 => Some(4),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
struct RunContext {
    out_dir: PathBuf,
    run_base: PathBuf,
    pj: PathBuf,
    pj_sh: PathBuf,
    pj_version: String,
    pj_sha256: String,
    bench_suite_sha256: String,
    run_id: String,
    host_id: String,
    host_label: String,
    run_kind: String,
    os: String,
    kernel: String,
    arch: String,
    platform: String,
    emulated: bool,
    cpu_model: String,
    logical_cpus: u32,
    effective_jobs: u32,
    path_env: String,
    tool_paths: String,
    tool_versions: String,
    shell_path: String,
    shell_version: String,
    git_commit: String,
    git_dirty: bool,
    manifest_sha256: String,
    max_load: f64,
    runs: u32,
    warmup: u32,
    smoke: bool,
    corpora: BTreeMap<String, (u64, String)>,
    corpora_dir: PathBuf,
}

fn uname_field(flag: &str) -> String {
    Command::new("uname")
        .arg(flag)
        .output()
        .ok()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| "unknown".to_owned())
}

fn command_text(program: &Path, args: &[&str], cwd: Option<&Path>) -> Option<String> {
    let mut command = common::sanitized_command(program);
    command.args(args).stdin(Stdio::null());
    if let Some(dir) = cwd {
        command.current_dir(dir);
    }
    let output = command.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if !stdout.is_empty() {
        return Some(stdout.lines().next().unwrap_or("").to_owned());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    if !stderr.is_empty() {
        return Some(stderr.lines().next().unwrap_or("").to_owned());
    }
    None
}

fn resolve_tool(name: &str, path_env: &str) -> Option<PathBuf> {
    for dir in path_env.split(':').filter(|entry| !entry.is_empty()) {
        let candidate = Path::new(dir).join(name);
        let Ok(metadata) = fs::metadata(&candidate) else {
            continue;
        };
        if metadata.is_file() && metadata.permissions().mode() & 0o111 != 0 {
            return Some(candidate);
        }
    }
    None
}

fn tool_version(path: &Path) -> String {
    if let Some(text) = command_text(path, &["--version"], None) {
        return text;
    }
    if let Some(text) = command_text(path, &["-W", "version"], None) {
        return text;
    }
    "unknown".to_owned()
}

fn collect_tools(path_env: &str) -> (String, String, String, String) {
    let mut paths = Vec::new();
    let mut versions = Vec::new();
    let mut shell_path = "/bin/sh".to_owned();
    let mut shell_version = String::new();
    for name in TOOL_NAMES {
        let Some(path) = resolve_tool(name, path_env) else {
            continue;
        };
        let version = tool_version(&path);
        if name == "sh" {
            shell_path = path.display().to_string();
            shell_version.clone_from(&version);
        }
        paths.push(format!("{name}={}", path.display()));
        versions.push(format!("{name}={version}"));
    }
    if shell_version.is_empty() {
        shell_version = tool_version(Path::new("/bin/sh"));
    }
    (
        paths.join(";"),
        versions.join(";"),
        shell_path,
        shell_version,
    )
}

fn git_info(root: &Path) -> (String, bool) {
    let commit = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(root)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| "unknown".to_owned());
    let dirty = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(root)
        .output()
        .map_or(true, |output| {
            !output.status.success() || !output.stdout.is_empty()
        });
    (commit, dirty)
}

fn manifest_sha256(root: &Path) -> String {
    let mut hasher = common::Sha256::new();
    for relative in [
        "benchmarks/corpora.tsv",
        "benchmarks/cases.tsv",
        "benchmarks/plans.tsv",
        "benchmarks/replay_map.tsv",
    ] {
        hasher.update(relative.as_bytes());
        hasher.update(&[0]);
        if let Ok(bytes) = fs::read(root.join(relative)) {
            hasher.update(&bytes);
        }
    }
    common::hex_bytes(&hasher.finalize())
}

fn read_cgroup(name: &str) -> String {
    fs::read_to_string(format!("/sys/fs/cgroup/{name}"))
        .map(|text| text.trim().to_owned())
        .unwrap_or_default()
}

fn load_average() -> Option<f64> {
    if let Ok(text) = fs::read_to_string("/proc/loadavg") {
        return text.split_whitespace().next()?.parse::<f64>().ok();
    }
    let text = command_text(Path::new("sysctl"), &["-n", "vm.loadavg"], None)?;
    text.split_whitespace()
        .find_map(|token| token.parse::<f64>().ok())
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = u64::try_from(shifted - era * 146_097).unwrap_or(0);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = i64::try_from(year_of_era).unwrap_or(0) + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    };
    if month <= 2 {
        year += 1;
    }
    (
        year,
        u32::try_from(month).unwrap_or(1),
        u32::try_from(day).unwrap_or(1),
    )
}

/// Format Unix seconds as an ISO-8601 UTC timestamp.
pub(crate) fn format_utc(seconds: u64) -> String {
    let days = i64::try_from(seconds / 86_400).unwrap_or(0);
    let remainder = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    let hour = remainder / 3600;
    let minute = (remainder % 3600) / 60;
    let second = remainder % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn utc_now() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs());
    format_utc(seconds)
}

fn env_u32(name: &str, fallback: u32) -> u32 {
    env::var(name)
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(fallback)
}

fn env_f64(name: &str) -> Option<f64> {
    env::var(name)
        .ok()
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|value| value.is_finite() && *value > 0.0)
}

fn fresh_dir(path: &Path) -> Result<(), String> {
    if path.exists() {
        fs::remove_dir_all(path).map_err(|error| format!("remove {}: {error}", path.display()))?;
    }
    fs::create_dir_all(path).map_err(|error| format!("create {}: {error}", path.display()))
}

fn prepare_pj_sh(run_base: &Path, pj: &Path) -> Result<PathBuf, String> {
    let bin_dir = run_base.join("bin");
    fs::create_dir_all(&bin_dir)
        .map_err(|error| format!("create {}: {error}", bin_dir.display()))?;
    let link = bin_dir.join("pj-sh");
    if link.exists() {
        let _ = fs::remove_file(&link);
    }
    let target =
        fs::canonicalize(pj).map_err(|error| format!("canonicalize {}: {error}", pj.display()))?;
    symlink(&target, &link).map_err(|error| format!("symlink {}: {error}", link.display()))?;
    Ok(link)
}

fn select_cases(cases: Vec<CaseDef>, cfg: &SuiteConfig) -> Vec<CaseDef> {
    cases
        .into_iter()
        .filter(|case| {
            if cfg.smoke {
                case.corpus.starts_with("generated-")
            } else {
                true
            }
        })
        .filter(|case| {
            cfg.segment
                .as_deref()
                .is_none_or(|segment| case.segment == segment)
        })
        .filter(|case| {
            cfg.case_filter
                .as_deref()
                .is_none_or(|filter| case.id == filter)
        })
        .collect()
}

fn arms_for_case(case: &CaseDef) -> Vec<Arm> {
    let mut arms = vec![Arm::Shell, Arm::PjSerial, Arm::PjJ4, Arm::PjDefault];
    if case.id.starts_with("wrapper") {
        arms.push(Arm::PjSh);
    }
    arms
}

fn rotate_arms(arms: &[Arm], round: usize) -> Vec<Arm> {
    let count = arms.len();
    (0..count)
        .map(|index| arms[(index + round) % count])
        .collect()
}

fn arm_command(arm: Arm, pipeline: &str, ctx: &RunContext) -> (PathBuf, Vec<String>) {
    match arm {
        Arm::Shell => (
            PathBuf::from("/bin/sh"),
            vec!["-c".to_owned(), pipeline.to_owned()],
        ),
        Arm::PjSerial => (
            ctx.pj.clone(),
            vec![
                "--jobs".to_owned(),
                "1".to_owned(),
                "--".to_owned(),
                pipeline.to_owned(),
            ],
        ),
        Arm::PjJ4 => (
            ctx.pj.clone(),
            vec![
                "--jobs".to_owned(),
                "4".to_owned(),
                "--".to_owned(),
                pipeline.to_owned(),
            ],
        ),
        Arm::PjDefault => (ctx.pj.clone(), vec!["--".to_owned(), pipeline.to_owned()]),
        Arm::PjSh => (
            ctx.pj_sh.clone(),
            vec!["-c".to_owned(), pipeline.to_owned()],
        ),
    }
}

fn explain_args(arm: Arm, pipeline: &str) -> Result<Vec<String>, String> {
    let jobs = match arm {
        Arm::PjSerial => Some("1"),
        Arm::PjJ4 => Some("4"),
        Arm::PjDefault | Arm::PjSh => None,
        Arm::Shell => return Err("shell arm has no explain command".to_owned()),
    };
    let mut args = vec!["--explain".to_owned()];
    if let Some(count) = jobs {
        args.push("--jobs".to_owned());
        args.push(count.to_owned());
    }
    args.push("--".to_owned());
    args.push(pipeline.to_owned());
    Ok(args)
}

fn apply_run_env(
    command: &mut Command,
    ctx: &RunContext,
    cache_dir: &Path,
    cwd: &Path,
    env_overrides: &[(String, String)],
) {
    command
        .env("PATH", &ctx.path_env)
        .env("HOME", ctx.run_base.join("home"))
        .env("TMPDIR", ctx.run_base.join("tmp"))
        .env("PWD", cwd)
        .env("PIPEJOIN_CACHE_DIR", cache_dir);
    for (key, value) in env_overrides {
        command.env(key, value);
    }
}

/// Convert a wall-clock duration to milliseconds.
pub(crate) fn duration_ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn timeval_ms(value: libc::timeval) -> f64 {
    let secs = u64::try_from(value.tv_sec).unwrap_or(0);
    let micros = u64::try_from(value.tv_usec).unwrap_or(0);
    Duration::from_secs(secs).as_secs_f64() * 1000.0
        + Duration::from_micros(micros).as_secs_f64() * 1000.0
}

fn children_cpu_ms() -> Result<f64, String> {
    // SAFETY: `libc::rusage` is a plain-old-data struct; all-zero bytes are a valid value.
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    // SAFETY: `getrusage` writes one `rusage` struct into the valid `&raw mut usage` pointer.
    let status = unsafe { libc::getrusage(libc::RUSAGE_CHILDREN, &raw mut usage) };
    if status != 0 {
        return Err(format!(
            "getrusage(RUSAGE_CHILDREN) failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(timeval_ms(usage.ru_utime) + timeval_ms(usage.ru_stime))
}

struct TimingResult {
    wall_ms: f64,
    cpu_ms: f64,
    exit_code: i32,
}

struct SinkPaths {
    stdout: PathBuf,
    stderr: PathBuf,
}

impl SinkPaths {
    fn new_under(dir: &Path, tag: &str) -> Self {
        Self {
            stdout: dir.join(format!("{tag}.stdout")),
            stderr: dir.join(format!("{tag}.stderr")),
        }
    }
}

fn run_child(
    mut command: Command,
    program: &Path,
    stdin_source: Option<&Path>,
) -> Result<std::process::ExitStatus, String> {
    let Some(path) = stdin_source else {
        command.stdin(Stdio::null());
        return command
            .status()
            .map_err(|error| format!("spawn {}: {error}", program.display()));
    };
    let mut source = File::open(path)
        .map_err(|error| format!("open stdin source {}: {error}", path.display()))?;
    command.stdin(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|error| format!("spawn {}: {error}", program.display()))?;
    let writer = child.stdin.take().map(|mut stdin| {
        std::thread::spawn(move || {
            let _ = std::io::copy(&mut source, &mut stdin);
        })
    });
    let status = child
        .wait()
        .map_err(|error| format!("wait {}: {error}", program.display()))?;
    if let Some(handle) = writer {
        let _ = handle.join();
    }
    Ok(status)
}

#[allow(clippy::too_many_arguments)]
fn run_timed(
    ctx: &RunContext,
    arm: Arm,
    pipeline: &str,
    cache_dir: &Path,
    cwd: &Path,
    env_overrides: &[(String, String)],
    stdin_source: Option<&Path>,
    sinks: &SinkPaths,
) -> Result<TimingResult, String> {
    let (program, args) = arm_command(arm, pipeline, ctx);
    let stdout = File::create(&sinks.stdout)
        .map_err(|error| format!("create {}: {error}", sinks.stdout.display()))?;
    let stderr = File::create(&sinks.stderr)
        .map_err(|error| format!("create {}: {error}", sinks.stderr.display()))?;
    let mut command = common::sanitized_command(&program);
    command.args(&args);
    apply_run_env(&mut command, ctx, cache_dir, cwd, env_overrides);
    command
        .current_dir(cwd)
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr));
    let cpu_before = children_cpu_ms()?;
    let start = Instant::now();
    let status = run_child(command, &program, stdin_source)?;
    let wall_ms = duration_ms(start.elapsed());
    let cpu_after = children_cpu_ms()?;
    Ok(TimingResult {
        wall_ms,
        cpu_ms: (cpu_after - cpu_before).max(0.0),
        exit_code: common::exit_code(status),
    })
}

fn preview_bytes(path: &Path) -> Vec<u8> {
    let Ok(mut file) = File::open(path) else {
        return Vec::new();
    };
    let mut buffer = [0_u8; 128];
    let count = file.read(&mut buffer).map_or(0, |read| read);
    buffer[..count].to_vec()
}

fn file_len(path: &Path) -> Result<u64, String> {
    fs::metadata(path)
        .map(|metadata| metadata.len())
        .map_err(|error| format!("metadata {}: {error}", path.display()))
}

fn write_text(path: &Path, text: &str) -> Result<(), String> {
    fs::write(path, text).map_err(|error| format!("write {}: {error}", path.display()))
}

fn generated_log_bytes() -> Vec<u8> {
    use std::fmt::Write as _;
    const TARGET_BYTES: usize = 64 * 1024;
    let mut out = String::new();
    let mut index = 0_usize;
    while out.len() < TARGET_BYTES {
        let level = if index.is_multiple_of(7) {
            "ERROR"
        } else {
            "INFO"
        };
        let _ = writeln!(
            out,
            "2026-12-27T00:00:{:02}Z {level} worker={} job={} msg=smoke fixture line {index}",
            index % 60,
            index % 5,
            (index * 7) % 1000
        );
        index += 1;
    }
    out.into_bytes()
}

fn verify_cached_sample(
    ctx: &RunContext,
    corpus: &str,
    expected_bytes: u64,
    expected_sha: &str,
) -> Result<PathBuf, String> {
    let sample_path = slices::corpus_sample_path(&ctx.corpora_dir, corpus);
    if !sample_path.is_file() {
        return Err(format!(
            "corpus {corpus} sample missing: {} (run just bench-suite-fetch)",
            sample_path.display()
        ));
    }
    let actual_bytes = file_len(&sample_path)?;
    if actual_bytes != expected_bytes {
        return Err(format!(
            "corpus {corpus} sample byte mismatch: expected {expected_bytes} got {actual_bytes}"
        ));
    }
    let actual_sha = common::sha256_file_hex(&sample_path)?;
    if !actual_sha.eq_ignore_ascii_case(expected_sha) {
        return Err(format!(
            "corpus {corpus} sample checksum mismatch: expected {expected_sha} got {actual_sha}"
        ));
    }
    Ok(sample_path)
}

fn materialize_input(
    ctx: &RunContext,
    case: &CaseDef,
    slice_id: &str,
    work_dir: &Path,
) -> Result<(u64, String), String> {
    let primary = work_dir.join("input");
    if !case.corpus.starts_with("generated-") {
        let Some((expected_bytes, expected_sha)) = ctx.corpora.get(&case.corpus) else {
            return Err(format!(
                "corpus {:?} for case {} is missing from benchmarks/corpora.tsv",
                case.corpus, case.id
            ));
        };
        let sample_path = verify_cached_sample(ctx, &case.corpus, *expected_bytes, expected_sha)?;
        let slice_path = ctx
            .run_base
            .join("slices")
            .join(&case.corpus)
            .join(slice_id);
        let (bytes, sha) = slices::materialize_slice(&sample_path, slice_id, &slice_path)?;
        fs::copy(&slice_path, &primary)
            .map_err(|error| format!("copy slice {}: {error}", slice_path.display()))?;
        let copied_sha = common::sha256_file_hex(&primary)?;
        if copied_sha != sha {
            return Err(format!(
                "slice copy checksum mismatch for case {}: expected {sha} got {copied_sha}",
                case.id
            ));
        }
        return Ok((bytes, sha));
    }
    match case.corpus.as_str() {
        "generated-log" => {
            fs::write(&primary, generated_log_bytes())
                .map_err(|error| format!("write {}: {error}", primary.display()))?;
        }
        "generated-symlink" => {
            let real = work_dir.join("real.input");
            fs::write(&real, generated_log_bytes())
                .map_err(|error| format!("write {}: {error}", real.display()))?;
            symlink("real.input", &primary)
                .map_err(|error| format!("symlink {}: {error}", primary.display()))?;
        }
        "generated-empty" => {
            fs::write(&primary, b"")
                .map_err(|error| format!("write {}: {error}", primary.display()))?;
        }
        "generated-no-newline" => {
            fs::write(&primary, b"alpha beta")
                .map_err(|error| format!("write {}: {error}", primary.display()))?;
        }
        "generated-binary-nul" => {
            fs::write(&primary, b"alpha\0beta\nneedle\n")
                .map_err(|error| format!("write {}: {error}", primary.display()))?;
        }
        "generated-multifile" => {
            fs::write(&primary, b"alpha beta\ngamma delta\n")
                .map_err(|error| format!("write {}: {error}", primary.display()))?;
            let second = work_dir.join("input2");
            fs::write(&second, b"alpha two\n")
                .map_err(|error| format!("write {}: {error}", second.display()))?;
        }
        "generated-stdin" => {
            let source = work_dir.join("stdin.source");
            fs::write(&source, generated_log_bytes())
                .map_err(|error| format!("write {}: {error}", source.display()))?;
        }
        other => {
            return Err(format!(
                "corpus {other:?} for case {} requires fetched slices (not available in this lane)",
                case.id
            ));
        }
    }
    let measured = if case.corpus == "generated-stdin" {
        work_dir.join("stdin.source")
    } else {
        primary
    };
    let bytes = file_len(&measured)?;
    let sha = common::sha256_file_hex(&measured)?;
    Ok((bytes, sha))
}

fn substitute_pipeline(pipeline: &str) -> String {
    pipeline
        .replace("{file2}", "input2")
        .replace("{file}", "input")
}

fn stdin_source(case: &CaseDef, work_dir: &Path) -> Option<PathBuf> {
    (case.corpus == "generated-stdin").then(|| work_dir.join("stdin.source"))
}

fn normalize_locale(value: &str) -> String {
    value
        .chars()
        .filter(|ch| !matches!(ch, '-' | '_' | '.'))
        .flat_map(char::to_lowercase)
        .collect()
}

fn locale_available(requested: &str) -> bool {
    let mut command = common::sanitized_command(Path::new("locale"));
    command.arg("-a").stdin(Stdio::null());
    let Ok(output) = command.output() else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    let wanted = normalize_locale(requested);
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .any(|line| normalize_locale(line.trim()) == wanted)
}

fn locale_skip_reason(env_overrides: &[(String, String)]) -> Option<String> {
    let value = env_overrides
        .iter()
        .find(|(key, _)| key == "LC_ALL")
        .map(|(_, value)| value.as_str())?;
    if value == "C" || value == "POSIX" || locale_available(value) {
        return None;
    }
    Some(format!("required locale unavailable: {value}"))
}

fn run_explain(
    ctx: &RunContext,
    arm: Arm,
    pipeline: &str,
    cache_dir: &Path,
    cwd: &Path,
    env_overrides: &[(String, String)],
) -> Result<(ParsedPlan, bool), String> {
    let args = explain_args(arm, pipeline)?;
    let mut command = common::sanitized_command(&ctx.pj);
    command.args(&args);
    apply_run_env(&mut command, ctx, cache_dir, cwd, env_overrides);
    command
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let output = command
        .output()
        .map_err(|error| format!("spawn pj --explain: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "pj --explain failed for arm={} pipeline={pipeline}: {}",
            arm.id(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let has_summary = stdout.contains("Summary:");
    let parsed = parse_explain(&stdout)?;
    Ok((parsed, has_summary))
}

#[allow(clippy::too_many_arguments)]
fn plan_gate(
    ctx: &RunContext,
    case: &CaseDef,
    slice_id: &str,
    mode: &str,
    arms: &[Arm],
    pipeline: &str,
    work_dir: &Path,
    cache_base: &Path,
    plans: &BTreeMap<(String, String, String), PlanExpectation>,
    env_overrides: &[(String, String)],
) -> Result<BTreeMap<String, ParsedPlan>, String> {
    let mut parsed_plans = BTreeMap::new();
    for arm in arms.iter().copied().filter(|arm| *arm != Arm::Shell) {
        let key = (case.id.clone(), slice_id.to_owned(), arm.id().to_owned());
        let Some(expectation) = plans.get(&key) else {
            return Err(format!(
                "missing plan expectation for case={} slice={} arm={}",
                key.0, key.1, key.2
            ));
        };
        let explain_cache = if mode == "cold" {
            let dir = cache_base.join("cache-cold");
            fresh_dir(&dir)?;
            dir
        } else {
            cache_base.to_path_buf()
        };
        let (parsed, has_summary) =
            run_explain(ctx, arm, pipeline, &explain_cache, work_dir, env_overrides)?;
        verify_expectation(expectation, &parsed, arm.expected_jobs(), has_summary)?;
        if mode == "cold" {
            fresh_dir(&explain_cache)?;
        }
        parsed_plans.insert(arm.id().to_owned(), parsed);
    }
    Ok(parsed_plans)
}

fn prepare_cache_dir(work_dir: &Path, mode: &str) -> Result<PathBuf, String> {
    let cache = work_dir.join(format!("cache-{mode}"));
    fresh_dir(&cache)?;
    Ok(cache)
}

fn prepopulate_warm_cache(
    ctx: &RunContext,
    arm: Arm,
    pipeline: &str,
    cache_dir: &Path,
    work_dir: &Path,
    env_overrides: &[(String, String)],
    stdin_path: Option<&Path>,
) -> Result<(), String> {
    let sinks = SinkPaths::new_under(work_dir, "warm-prepopulate");
    run_timed(
        ctx,
        arm,
        pipeline,
        cache_dir,
        work_dir,
        env_overrides,
        stdin_path,
        &sinks,
    )
    .map(|_| ())
}

fn run_warmups(
    ctx: &RunContext,
    arms: &[Arm],
    pipeline: &str,
    cache_dir: &Path,
    work_dir: &Path,
    env_overrides: &[(String, String)],
    stdin_path: Option<&Path>,
) -> Result<(), String> {
    if ctx.warmup == 0 {
        return Ok(());
    }
    let sinks = SinkPaths::new_under(work_dir, "warmup");
    for round in 0..ctx.warmup {
        for arm in rotate_arms(arms, usize::try_from(round).unwrap_or(0)) {
            run_timed(
                ctx,
                arm,
                pipeline,
                cache_dir,
                work_dir,
                env_overrides,
                stdin_path,
                &sinks,
            )?;
        }
    }
    Ok(())
}

type RoundMaps = Vec<BTreeMap<&'static str, RoundMeasurement>>;

struct RoundMeasurement {
    wall_ms: f64,
    cpu_ms: f64,
    exit_code: i32,
    output_bytes: u64,
}

fn ratio_option(shell: f64, arm: f64) -> Option<f64> {
    (shell > 0.0 && arm > 0.0).then(|| shell / arm)
}

#[allow(clippy::too_many_arguments)]
fn timed_rounds(
    ctx: &RunContext,
    case: &CaseDef,
    slice_id: &str,
    slice_bytes: u64,
    mode: &str,
    arms: &[Arm],
    pipeline: &str,
    work_dir: &Path,
    cache_base: &Path,
    env_overrides: &[(String, String)],
    stdin_path: Option<&Path>,
) -> Result<(RoundMaps, Vec<SampleRow>), String> {
    let reference = work_dir.join("reference.stdout");
    let reference_stderr = work_dir.join("reference.stderr");
    let sinks = SinkPaths::new_under(work_dir, "round");
    let mut reference_exit = 0_i32;
    let mut reference_ready = false;
    let mut rounds = Vec::with_capacity(usize::try_from(ctx.runs).unwrap_or(0));
    let mut samples = Vec::new();
    let runs = usize::try_from(ctx.runs).unwrap_or(0);
    for round in 0..runs {
        let order = rotate_arms(arms, round);
        let mut measurements: BTreeMap<&'static str, RoundMeasurement> = BTreeMap::new();
        for arm in order.iter().copied() {
            let run_cache = if mode == "cold" {
                let dir = cache_base.join("cache-cold");
                fresh_dir(&dir)?;
                dir
            } else {
                cache_base.to_path_buf()
            };
            let result = run_timed(
                ctx,
                arm,
                pipeline,
                &run_cache,
                work_dir,
                env_overrides,
                stdin_path,
                &sinks,
            )?;
            let output_bytes = file_len(&sinks.stdout)?;
            if reference_ready {
                let same_bytes = common::files_equal(&sinks.stdout, &reference)?;
                if !same_bytes || result.exit_code != reference_exit {
                    let reference_bytes = preview_bytes(&reference);
                    let arm_bytes = preview_bytes(&sinks.stdout);
                    let stderr_bytes = preview_bytes(&sinks.stderr);
                    return Err(format!(
                        "parity mismatch case={} slice={} mode={} arm={} round={}: shell_exit={} arm_exit={} shell_stdout=\"{}\" arm_stdout=\"{}\" arm_stderr=\"{}\"",
                        case.id,
                        slice_id,
                        mode,
                        arm.id(),
                        round,
                        reference_exit,
                        result.exit_code,
                        common::escape_bytes(&reference_bytes),
                        common::escape_bytes(&arm_bytes),
                        common::escape_bytes(&stderr_bytes)
                    ));
                }
            } else {
                if arm != Arm::Shell {
                    return Err("round 0 must start with the shell reference arm".to_owned());
                }
                fs::copy(&sinks.stdout, &reference)
                    .map_err(|error| format!("copy reference stdout: {error}"))?;
                fs::copy(&sinks.stderr, &reference_stderr)
                    .map_err(|error| format!("copy reference stderr: {error}"))?;
                reference_exit = result.exit_code;
                reference_ready = true;
            }
            measurements.insert(
                arm.id(),
                RoundMeasurement {
                    wall_ms: result.wall_ms,
                    cpu_ms: result.cpu_ms,
                    exit_code: result.exit_code,
                    output_bytes,
                },
            );
        }
        samples.extend(build_round_samples(
            ctx,
            case,
            slice_id,
            slice_bytes,
            mode,
            &order,
            round,
            &measurements,
        ));
        rounds.push(measurements);
    }
    Ok((rounds, samples))
}

#[allow(clippy::too_many_arguments)]
fn build_round_samples(
    ctx: &RunContext,
    case: &CaseDef,
    slice_id: &str,
    slice_bytes: u64,
    mode: &str,
    order: &[Arm],
    round: usize,
    measurements: &BTreeMap<&'static str, RoundMeasurement>,
) -> Vec<SampleRow> {
    let Some(shell) = measurements.get("shell") else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for (position, arm) in order.iter().copied().enumerate() {
        let Some(measurement) = measurements.get(arm.id()) else {
            continue;
        };
        rows.push(SampleRow {
            schema_version: SCHEMA_VERSION,
            run_id: ctx.run_id.clone(),
            host_id: ctx.host_id.clone(),
            case_id: case.id.clone(),
            segment: case.segment.clone(),
            slice_id: slice_id.to_owned(),
            slice_bytes,
            jit_cache_mode: mode.to_owned(),
            arm: arm.id().to_owned(),
            round: u32::try_from(round).unwrap_or(0),
            round_order: u32::try_from(position + 1).unwrap_or(1),
            shell_wall_ms: shell.wall_ms,
            arm_wall_ms: measurement.wall_ms,
            wall_ratio: ratio_option(shell.wall_ms, measurement.wall_ms),
            shell_cpu_ms: shell.cpu_ms,
            arm_cpu_ms: measurement.cpu_ms,
            cpu_ratio: ratio_option(shell.cpu_ms, measurement.cpu_ms),
            parity_ok: 1,
            output_bytes: measurement.output_bytes,
            exit_code: measurement.exit_code,
            case_class: case.case_class.clone(),
        });
    }
    rows
}

#[allow(clippy::too_many_arguments)]
#[derive(Debug, Clone, Copy, Default)]
struct MetricStats {
    ratio: Option<f64>,
    ci_low: Option<f64>,
    ci_high: Option<f64>,
    delta: Option<f64>,
    delta_low: Option<f64>,
    delta_high: Option<f64>,
}

fn paired_ratios(
    rounds: &[BTreeMap<&'static str, RoundMeasurement>],
    arm_id: &str,
    cpu: bool,
) -> Option<Vec<f64>> {
    let mut ratios = Vec::with_capacity(rounds.len());
    for round in rounds {
        let shell = round.get("shell")?;
        let arm = round.get(arm_id)?;
        let (shell_value, arm_value) = if cpu {
            (shell.cpu_ms, arm.cpu_ms)
        } else {
            (shell.wall_ms, arm.wall_ms)
        };
        if shell_value <= 0.0 || arm_value <= 0.0 {
            return None;
        }
        ratios.push(shell_value / arm_value);
    }
    (!ratios.is_empty()).then_some(ratios)
}

fn paired_deltas(rounds: &[BTreeMap<&'static str, RoundMeasurement>], arm_id: &str) -> Vec<f64> {
    rounds
        .iter()
        .filter_map(|round| {
            let shell = round.get("shell")?;
            let arm = round.get(arm_id)?;
            Some(shell.cpu_ms - arm.cpu_ms)
        })
        .collect()
}

fn metric_stats(
    rounds: &[BTreeMap<&'static str, RoundMeasurement>],
    shell_median: f64,
    arm_median: f64,
    arm_id: &str,
    cpu: bool,
    blank_flag: &str,
    flags: &mut Vec<String>,
) -> MetricStats {
    let Some(ratios) = paired_ratios(rounds, arm_id, cpu) else {
        flags.push(blank_flag.to_owned());
        return MetricStats::default();
    };
    if shell_median <= 0.0 || arm_median <= 0.0 {
        flags.push(blank_flag.to_owned());
        return MetricStats::default();
    }
    let ci = bootstrap_median_ci(&ratios);
    let mut stats = MetricStats {
        ratio: Some(common::median(&ratios)),
        ci_low: ci.map(|bounds| bounds.0),
        ci_high: ci.map(|bounds| bounds.1),
        ..MetricStats::default()
    };
    if cpu {
        let deltas = paired_deltas(rounds, arm_id);
        let delta_ci = bootstrap_median_ci(&deltas);
        stats.delta = Some(common::median(&deltas));
        stats.delta_low = delta_ci.map(|bounds| bounds.0);
        stats.delta_high = delta_ci.map(|bounds| bounds.1);
    }
    stats
}

#[allow(clippy::too_many_arguments)]
fn finalize_row_claim(
    row: &mut ResultRow,
    host_emulated: bool,
    git_dirty: bool,
    min_claim_runs: u32,
) -> Result<(), String> {
    let wall_blank = row.wall_ratio_median.is_none();
    let input = ClaimInput {
        case_class: &row.case_class,
        arm: &row.arm,
        status: &row.status,
        evidence_class: &row.evidence_class,
        n_runs: row.n_runs,
        min_claim_runs,
        wall_ratio_blank: wall_blank,
        wall_ci_low: row.wall_ratio_ci_low,
        wall_ci_high: row.wall_ratio_ci_high,
        host_emulated,
        git_dirty,
        noisy: row.noisy == 1,
    };
    let verdict = evaluate_claim(&input)?;
    row.outcome = verdict.outcome;
    row.headline_eligible = verdict.headline_eligible;
    row.exclusion_reason = verdict.exclusion_reason;
    Ok(())
}

fn shell_medians(rounds: &[BTreeMap<&'static str, RoundMeasurement>]) -> (f64, f64) {
    let walls: Vec<f64> = rounds
        .iter()
        .filter_map(|round| round.get("shell").map(|measurement| measurement.wall_ms))
        .collect();
    let cpus: Vec<f64> = rounds
        .iter()
        .filter_map(|round| round.get("shell").map(|measurement| measurement.cpu_ms))
        .collect();
    (common::median(&walls), common::median(&cpus))
}

#[allow(clippy::too_many_arguments)]
fn build_result_rows(
    ctx: &RunContext,
    case: &CaseDef,
    slice_id: &str,
    slice_bytes: u64,
    slice_sha256: &str,
    mode: &str,
    arms: &[Arm],
    rounds: &[BTreeMap<&'static str, RoundMeasurement>],
    parsed_plans: &BTreeMap<String, ParsedPlan>,
    env_overrides: &[(String, String)],
) -> Vec<ResultRow> {
    let (shell_wall_median, shell_cpu_median) = shell_medians(rounds);
    let forced_jit_failure = env_overrides
        .iter()
        .any(|(key, value)| key == "PIPEJOIN_JIT_FORCE_FAIL" && value == "1");
    let mut rows = Vec::with_capacity(arms.len());
    for arm in arms.iter().copied() {
        let arm_id = arm.id();
        let wall_values: Vec<f64> = rounds
            .iter()
            .filter_map(|round| round.get(arm_id).map(|measurement| measurement.wall_ms))
            .collect();
        let cpu_values: Vec<f64> = rounds
            .iter()
            .filter_map(|round| round.get(arm_id).map(|measurement| measurement.cpu_ms))
            .collect();
        let wall_median = common::median(&wall_values);
        let cpu_median = common::median(&cpu_values);
        let wall_mad = common::mad(&wall_values);
        let cpu_mad = common::mad(&cpu_values);
        let mut flags = Vec::new();
        if forced_jit_failure && arm != Arm::Shell {
            flags.push("forced_jit_fallback".to_owned());
        }
        let wall_stats = metric_stats(
            rounds,
            shell_wall_median,
            wall_median,
            arm_id,
            false,
            "zero_denominator",
            &mut flags,
        );
        let cpu_stats = metric_stats(
            rounds,
            shell_cpu_median,
            cpu_median,
            arm_id,
            true,
            "zero_cpu_baseline",
            &mut flags,
        );
        let plan = parsed_plans.get(arm_id);
        let first = rounds.first().and_then(|round| round.get(arm_id));
        let (plan_tier, plan_parallel, plan_serial_reason, plan_opaque, plan_boundaries, plan_raw) =
            plan.map_or_else(
                || {
                    (
                        "n/a".to_owned(),
                        "n/a".to_owned(),
                        String::new(),
                        None,
                        None,
                        String::new(),
                    )
                },
                |parsed| {
                    (
                        parsed.plan_tier(),
                        parsed.parallel.clone(),
                        parsed.serial_reason.clone(),
                        parsed.plan_opaque(),
                        parsed.plan_boundaries(),
                        parsed.raw.clone(),
                    )
                },
            );
        flags.sort();
        flags.dedup();
        rows.push(ResultRow {
            schema_version: SCHEMA_VERSION,
            run_id: ctx.run_id.clone(),
            host_id: ctx.host_id.clone(),
            case_id: case.id.clone(),
            case_label: case.id.clone(),
            segment: case.segment.clone(),
            corpus_id: case.corpus.clone(),
            slice_id: slice_id.to_owned(),
            slice_bytes,
            slice_sha256: slice_sha256.to_owned(),
            jit_cache_mode: mode.to_owned(),
            arm: arm_id.to_owned(),
            jobs: arm.jobs(ctx.effective_jobs),
            case_class: case.case_class.clone(),
            status: "ok".to_owned(),
            skip_reason: String::new(),
            n_runs: ctx.runs,
            shell_wall_ms_median: Some(shell_wall_median),
            wall_ms_median: Some(wall_median),
            wall_ms_mad: Some(wall_mad),
            wall_ratio_median: wall_stats.ratio,
            wall_ratio_ci_low: wall_stats.ci_low,
            wall_ratio_ci_high: wall_stats.ci_high,
            shell_cpu_ms_median: Some(shell_cpu_median),
            cpu_ms_median: Some(cpu_median),
            cpu_ms_mad: Some(cpu_mad),
            cpu_ratio_median: cpu_stats.ratio,
            cpu_ratio_ci_low: cpu_stats.ci_low,
            cpu_ratio_ci_high: cpu_stats.ci_high,
            cpu_delta_ms_median: cpu_stats.delta,
            cpu_delta_ci_low: cpu_stats.delta_low,
            cpu_delta_ci_high: cpu_stats.delta_high,
            output_bytes: first.map(|measurement| measurement.output_bytes),
            exit_code: first.map(|measurement| measurement.exit_code),
            parity_ok: 1,
            evidence_class: "measured".to_owned(),
            outcome: String::new(),
            headline_eligible: 0,
            exclusion_reason: String::new(),
            flags: flags.join(";"),
            load_before: None,
            load_after: None,
            noisy: 0,
            plan_tier,
            plan_parallel,
            plan_serial_reason,
            plan_opaque,
            plan_boundaries,
            plan_raw,
            notes: String::new(),
        });
    }
    rows
}

#[allow(clippy::too_many_arguments)]
fn build_skipped_rows(
    ctx: &RunContext,
    case: &CaseDef,
    arms: &[Arm],
    plans: &BTreeMap<(String, String, String), PlanExpectation>,
    reason: &str,
    load_before: Option<f64>,
    load_after: Option<f64>,
) -> Result<Vec<ResultRow>, String> {
    let mut rows = Vec::new();
    for slice_id in &case.sizes {
        for mode in &case.jit_cache_modes {
            if !CACHE_MODES.contains(&mode.as_str()) {
                return Err(format!(
                    "unknown jit_cache_mode {mode:?} for case {}",
                    case.id
                ));
            }
            for arm in arms {
                let key = (case.id.clone(), slice_id.clone(), arm.id().to_owned());
                let (plan_tier, plan_parallel, plan_serial_reason, plan_opaque, plan_boundaries) =
                    plans.get(&key).map_or_else(
                        || {
                            (
                                "n/a".to_owned(),
                                "n/a".to_owned(),
                                String::new(),
                                None,
                                None,
                            )
                        },
                        |expect| {
                            (
                                expect.expected_tier.clone(),
                                expect.expected_parallel.clone(),
                                expect.expected_serial_reason.clone(),
                                (!expect.expected_whole_fallback).then_some(expect.expected_opaque),
                                (!expect.expected_whole_fallback)
                                    .then_some(expect.expected_boundaries),
                            )
                        },
                    );
                let mut row = ResultRow {
                    schema_version: SCHEMA_VERSION,
                    run_id: ctx.run_id.clone(),
                    host_id: ctx.host_id.clone(),
                    case_id: case.id.clone(),
                    case_label: case.id.clone(),
                    segment: case.segment.clone(),
                    corpus_id: case.corpus.clone(),
                    slice_id: slice_id.clone(),
                    slice_bytes: 0,
                    slice_sha256: String::new(),
                    jit_cache_mode: mode.clone(),
                    arm: arm.id().to_owned(),
                    jobs: arm.jobs(ctx.effective_jobs),
                    case_class: case.case_class.clone(),
                    status: "skipped".to_owned(),
                    skip_reason: reason.to_owned(),
                    n_runs: 0,
                    shell_wall_ms_median: None,
                    wall_ms_median: None,
                    wall_ms_mad: None,
                    wall_ratio_median: None,
                    wall_ratio_ci_low: None,
                    wall_ratio_ci_high: None,
                    shell_cpu_ms_median: None,
                    cpu_ms_median: None,
                    cpu_ms_mad: None,
                    cpu_ratio_median: None,
                    cpu_ratio_ci_low: None,
                    cpu_ratio_ci_high: None,
                    cpu_delta_ms_median: None,
                    cpu_delta_ci_low: None,
                    cpu_delta_ci_high: None,
                    output_bytes: None,
                    exit_code: None,
                    parity_ok: 0,
                    evidence_class: "measured".to_owned(),
                    outcome: String::new(),
                    headline_eligible: 0,
                    exclusion_reason: String::new(),
                    flags: String::new(),
                    load_before,
                    load_after,
                    noisy: 0,
                    plan_tier,
                    plan_parallel,
                    plan_serial_reason,
                    plan_opaque,
                    plan_boundaries,
                    plan_raw: String::new(),
                    notes: String::new(),
                };
                finalize_row_claim(&mut row, ctx.emulated, ctx.git_dirty, MIN_CLAIM_RUNS)?;
                rows.push(row);
            }
        }
    }
    Ok(rows)
}

fn run_case_matrix(
    ctx: &RunContext,
    case: &CaseDef,
    plans: &BTreeMap<(String, String, String), PlanExpectation>,
    results: &mut Vec<ResultRow>,
    samples: &mut Vec<SampleRow>,
) -> Result<(), String> {
    let env_overrides = parse_env_overrides(&case.env)?;
    let arms = arms_for_case(case);
    if let Some(reason) = locale_skip_reason(&env_overrides) {
        let load_before = load_average();
        let load_after = load_average();
        let rows = build_skipped_rows(ctx, case, &arms, plans, &reason, load_before, load_after)?;
        results.extend(rows);
        return Ok(());
    }
    let load_before = load_average();
    let start_index = results.len();
    for slice_id in &case.sizes {
        for mode in &case.jit_cache_modes {
            if !CACHE_MODES.contains(&mode.as_str()) {
                return Err(format!(
                    "unknown jit_cache_mode {mode:?} for case {}",
                    case.id
                ));
            }
            let work_dir = ctx
                .run_base
                .join("work")
                .join(&case.id)
                .join(slice_id)
                .join(mode);
            fresh_dir(&work_dir)?;
            let (slice_bytes, slice_sha) = materialize_input(ctx, case, slice_id, &work_dir)?;
            let pipeline = substitute_pipeline(&case.pipeline);
            let stdin_path = stdin_source(case, &work_dir);
            let cache_base = prepare_cache_dir(&work_dir, mode)?;
            let parsed_plans = plan_gate(
                ctx,
                case,
                slice_id,
                mode,
                &arms,
                &pipeline,
                &work_dir,
                &cache_base,
                plans,
                &env_overrides,
            )?;
            if mode == "warm" {
                prepopulate_warm_cache(
                    ctx,
                    Arm::PjSerial,
                    &pipeline,
                    &cache_base,
                    &work_dir,
                    &env_overrides,
                    stdin_path.as_deref(),
                )?;
            }
            if mode != "cold" {
                run_warmups(
                    ctx,
                    &arms,
                    &pipeline,
                    &cache_base,
                    &work_dir,
                    &env_overrides,
                    stdin_path.as_deref(),
                )?;
            }
            let (rounds, round_samples) = timed_rounds(
                ctx,
                case,
                slice_id,
                slice_bytes,
                mode,
                &arms,
                &pipeline,
                &work_dir,
                &cache_base,
                &env_overrides,
                stdin_path.as_deref(),
            )?;
            samples.extend(round_samples);
            let rows = build_result_rows(
                ctx,
                case,
                slice_id,
                slice_bytes,
                &slice_sha,
                mode,
                &arms,
                &rounds,
                &parsed_plans,
                &env_overrides,
            );
            results.extend(rows);
        }
    }
    let load_after = load_average();
    let peak_load = load_before.unwrap_or(0.0).max(load_after.unwrap_or(0.0));
    let noisy = u8::from(!ctx.smoke && peak_load > ctx.max_load);
    for row in &mut results[start_index..] {
        row.load_before = load_before;
        row.load_after = load_after;
        row.noisy = noisy;
        finalize_row_claim(row, ctx.emulated, ctx.git_dirty, MIN_CLAIM_RUNS)?;
    }
    Ok(())
}

fn build_meta(ctx: &RunContext, started_utc: &str, finished_utc: &str) -> Meta {
    let mut meta = Meta::new();
    let slice_targets = SLICE_TARGETS
        .iter()
        .map(|(id, bytes)| format!("{id}={bytes}"))
        .collect::<Vec<_>>()
        .join(";");
    let host_headline_eligible = u8::from(!ctx.emulated && !ctx.git_dirty);
    let fields = [
        ("run_id", ctx.run_id.clone()),
        ("host_id", ctx.host_id.clone()),
        ("host_label", ctx.host_label.clone()),
        (
            "is_primary_host",
            u8::from(ctx.run_kind == "docker").to_string(),
        ),
        ("run_kind", ctx.run_kind.clone()),
        ("os", ctx.os.clone()),
        ("kernel", ctx.kernel.clone()),
        ("arch", ctx.arch.clone()),
        ("platform", ctx.platform.clone()),
        ("emulated", u8::from(ctx.emulated).to_string()),
        ("cpu_model", ctx.cpu_model.clone()),
        ("logical_cpus", ctx.logical_cpus.to_string()),
        ("cgroup_cpu_max", read_cgroup("cpu.max")),
        ("cgroup_cpuset", read_cgroup("cpuset.cpus.effective")),
        ("cgroup_memory_max", read_cgroup("memory.max")),
        (
            "image_digest",
            env::var("PJ_SUITE_IMAGE_DIGEST").unwrap_or_default(),
        ),
        (
            "base_image_digest",
            env::var("PJ_SUITE_BASE_IMAGE_DIGEST").unwrap_or_default(),
        ),
        (
            "apt_snapshot",
            env::var("PJ_SUITE_APT_SNAPSHOT").unwrap_or_default(),
        ),
        (
            "apt_packages",
            env::var("PJ_SUITE_APT_PACKAGES").unwrap_or_default(),
        ),
        (
            "packages_lock_sha256",
            env::var("PJ_SUITE_PACKAGES_LOCK_SHA256").unwrap_or_default(),
        ),
        ("tool_paths", ctx.tool_paths.clone()),
        ("tool_versions", ctx.tool_versions.clone()),
        ("path_env", ctx.path_env.clone()),
        ("shell_path", ctx.shell_path.clone()),
        ("shell_version", ctx.shell_version.clone()),
        ("pj_version", ctx.pj_version.clone()),
        ("pj_sha256", ctx.pj_sha256.clone()),
        ("bench_suite_sha256", ctx.bench_suite_sha256.clone()),
        ("git_commit", ctx.git_commit.clone()),
        ("git_dirty", u8::from(ctx.git_dirty).to_string()),
        ("manifest_sha256", ctx.manifest_sha256.clone()),
        ("runs", ctx.runs.to_string()),
        ("warmups", ctx.warmup.to_string()),
        ("min_claim_runs", MIN_CLAIM_RUNS.to_string()),
        ("bootstrap_seed", format!("{BOOTSTRAP_SEED:#x}")),
        ("slice_targets", slice_targets),
        ("max_load", fmt_f64(ctx.max_load)),
        ("host_headline_eligible", host_headline_eligible.to_string()),
        ("started_utc", started_utc.to_owned()),
        ("finished_utc", finished_utc.to_owned()),
    ];
    for (key, value) in fields {
        debug_assert!(META_KEYS.contains(&key), "unknown meta key {key}");
        meta.set(key, value);
    }
    meta
}

fn current_exe_sha256() -> String {
    let Ok(path) = env::current_exe() else {
        return String::new();
    };
    common::sha256_file_hex(&path).unwrap_or_default()
}

fn select_run_parameters(cfg: &SuiteConfig) -> Result<(u32, u32), String> {
    if cfg.smoke {
        return Ok((1, 0));
    }
    let runs = cfg
        .runs
        .unwrap_or_else(|| env_u32("PJ_SUITE_RUNS", DEFAULT_RUNS));
    let warmup = cfg
        .warmup
        .unwrap_or_else(|| env_u32_or_zero("PJ_SUITE_WARMUP", DEFAULT_WARMUP));
    if runs == 0 {
        return Err("runs must be positive".to_owned());
    }
    Ok((runs, warmup))
}

fn env_u32_or_zero(name: &str, fallback: u32) -> u32 {
    match env::var(name) {
        Ok(value) => value.parse::<u32>().unwrap_or(fallback),
        Err(_) => fallback,
    }
}

fn build_context(
    cfg: &SuiteConfig,
    runs: u32,
    warmup: u32,
    started_utc: &str,
) -> Result<RunContext, String> {
    let os = uname_field("-s");
    let kernel = uname_field("-r");
    let arch = uname_field("-m");
    let emulated = env::var("PJ_SUITE_EMULATED").is_ok_and(|value| value == "1");
    let platform = env::var("PJ_SUITE_PLATFORM").unwrap_or_else(|_| arch.clone());
    let run_kind = env::var("PJ_SUITE_RUN_KIND").unwrap_or_else(|_| {
        if cfg.smoke {
            "smoke".to_owned()
        } else {
            "local".to_owned()
        }
    });
    let timestamp = started_utc
        .replace(['-', ':'], "")
        .replace('T', "t")
        .replace('Z', "");
    let run_id = if cfg.smoke {
        "smoke".to_owned()
    } else {
        env::var("PJ_SUITE_RUN_ID").unwrap_or_else(|_| format!("{run_kind}-{timestamp}"))
    };
    let out_dir = cfg.out_dir.clone().unwrap_or_else(|| {
        if cfg.smoke {
            cfg.root.join("target/bench-suite/results/smoke")
        } else {
            cfg.root.join("target/bench-suite/results").join(&run_id)
        }
    });
    let run_base = if cfg.smoke {
        cfg.root.join("target/bench-suite/runs/smoke")
    } else {
        cfg.root.join("target/bench-suite/runs").join(&run_id)
    };
    fresh_dir(&run_base)?;
    for dir in ["home", "tmp", "work"] {
        let path = run_base.join(dir);
        fs::create_dir_all(&path).map_err(|error| format!("create {}: {error}", path.display()))?;
    }
    let path_env = env::var("PJ_SUITE_PATH").unwrap_or_else(|_| DEFAULT_PATH.to_owned());
    let (tool_paths, tool_versions, shell_path, shell_version) = collect_tools(&path_env);
    let pj_version =
        command_text(&cfg.pj, &["--version"], None).unwrap_or_else(|| "unknown".to_owned());
    let pj_sha256 = common::sha256_file_hex(&cfg.pj)?;
    let pj = fs::canonicalize(&cfg.pj)
        .map_err(|error| format!("canonicalize {}: {error}", cfg.pj.display()))?;
    let (git_commit, git_dirty) = match (
        env::var("PJ_SUITE_GIT_COMMIT").ok(),
        env::var("PJ_SUITE_GIT_DIRTY").ok(),
    ) {
        (Some(commit), Some(dirty)) if !commit.is_empty() => (commit, dirty == "1"),
        _ => git_info(&cfg.root),
    };
    let logical_cpus =
        u32::try_from(std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get))
            .unwrap_or(1);
    let effective_jobs = u32::try_from(common::effective_jobs()).unwrap_or(1);
    let max_load = env_f64("PJ_SUITE_MAX_LOAD").unwrap_or_else(|| f64::from(logical_cpus) * 2.0);
    let pj_sh = prepare_pj_sh(&run_base, &pj)?;
    let (host_id, host_label) = if cfg.smoke {
        ("smoke-host".to_owned(), "smoke synthetic".to_owned())
    } else if run_kind == "docker" {
        (
            format!("docker-{os}-{arch}").to_lowercase(),
            format!("{os} {arch} (docker, {platform})"),
        )
    } else {
        (
            format!("local-{os}-{arch}").to_lowercase(),
            format!("{os} {arch} ({run_kind})"),
        )
    };
    let corpora = slices::load_corpus_expectations(&cfg.root)?;
    let corpora_dir = env::var("PJ_SUITE_CORPORA_DIR").map_or_else(
        |_| cfg.root.join("target/bench-suite/corpora"),
        PathBuf::from,
    );
    Ok(RunContext {
        out_dir,
        run_base,
        pj,
        pj_sh,
        pj_version,
        pj_sha256,
        bench_suite_sha256: current_exe_sha256(),
        run_id,
        host_id,
        host_label,
        run_kind,
        os,
        kernel,
        arch,
        platform,
        emulated,
        cpu_model: common::host_cpu(),
        logical_cpus,
        effective_jobs,
        path_env,
        tool_paths,
        tool_versions,
        shell_path,
        shell_version,
        git_commit,
        git_dirty,
        manifest_sha256: manifest_sha256(&cfg.root),
        max_load,
        runs,
        warmup,
        smoke: cfg.smoke,
        corpora,
        corpora_dir,
    })
}

fn write_outputs(
    ctx: &RunContext,
    meta: &Meta,
    results: &[ResultRow],
    samples: &[SampleRow],
) -> Result<(), String> {
    fs::create_dir_all(&ctx.out_dir)
        .map_err(|error| format!("create {}: {error}", ctx.out_dir.display()))?;
    write_text(&ctx.out_dir.join("meta.tsv"), &render_meta(meta))?;
    write_text(&ctx.out_dir.join("results.tsv"), &render_results(results))?;
    write_text(&ctx.out_dir.join("samples.tsv"), &render_samples(samples))?;
    Ok(())
}

/// Run the suite in either smoke or full local mode.
pub(crate) fn run_suite(cfg: &SuiteConfig) -> Result<(), String> {
    let cases = crate::model::load_cases(&cfg.root.join("benchmarks/cases.tsv"))?;
    let plans = crate::model::load_plans(&cfg.root.join("benchmarks/plans.tsv"))?;
    let selected = select_cases(cases, cfg);
    if selected.is_empty() {
        return Err("no cases selected for this run".to_owned());
    }
    let (runs, warmup) = select_run_parameters(cfg)?;
    let started_utc = utc_now();
    let ctx = build_context(cfg, runs, warmup, &started_utc)?;
    let mut results = Vec::new();
    let mut samples = Vec::new();
    for case in &selected {
        run_case_matrix(&ctx, case, &plans, &mut results, &mut samples)?;
    }
    let finished_utc = utc_now();
    let meta = build_meta(&ctx, &started_utc, &finished_utc);
    validate_dataset(&meta, &results, &samples)?;
    write_outputs(&ctx, &meta, &results, &samples)?;
    println!(
        "bench_suite: wrote {} result rows and {} sample rows to {} ({})",
        results.len(),
        samples.len(),
        ctx.out_dir.display(),
        crate::validate::headline_statement(&results)
    );
    Ok(())
}

/// Truncate a file to the last newline at or before `max_bytes`.
pub(crate) fn cut_at_last_newline(
    input: &Path,
    output: &Path,
    max_bytes: u64,
) -> Result<u64, String> {
    let bytes = fs::read(input).map_err(|error| format!("read {}: {error}", input.display()))?;
    let limit = usize::try_from(max_bytes)
        .unwrap_or(usize::MAX)
        .min(bytes.len());
    let slice = &bytes[..limit];
    let Some(position) = slice.iter().rposition(|byte| *byte == b'\n') else {
        return Err(format!(
            "no newline found in {} within {max_bytes} bytes",
            input.display()
        ));
    };
    let end = position + 1;
    fs::write(output, &slice[..end])
        .map_err(|error| format!("write {}: {error}", output.display()))?;
    Ok(u64::try_from(end).unwrap_or(0))
}

/// Current UTC date (`YYYY-MM-DD`) from the system clock.
pub(crate) fn today_utc() -> String {
    utc_now().chars().take(10).collect()
}

/// Hash a file with the shared pure-std SHA-256 implementation.
pub(crate) fn hash_file(path: &Path) -> Result<String, String> {
    common::sha256_file_hex(path)
}

/// Verify a file's SHA-256 against an expected lowercase hex digest.
pub(crate) fn verify_sha256(expected: &str, path: &Path) -> Result<(), String> {
    let actual = common::sha256_file_hex(path)?;
    if actual.eq_ignore_ascii_case(expected.trim()) {
        Ok(())
    } else {
        Err(format!(
            "sha256 mismatch for {}: expected {expected} got {actual}",
            path.display()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn utc_format_matches_known_timestamps() {
        assert_eq!(format_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_utc(1_700_000_000), "2023-11-14T22:13:20Z");
        assert_eq!(format_utc(1_798_329_600), "2026-12-27T00:00:00Z");
    }

    #[test]
    fn arm_rotation_is_balanced() {
        let arms = [Arm::Shell, Arm::PjSerial, Arm::PjJ4, Arm::PjDefault];
        let round0 = rotate_arms(&arms, 0);
        let round1 = rotate_arms(&arms, 1);
        assert_eq!(round0, arms);
        assert_eq!(
            round1,
            vec![Arm::PjSerial, Arm::PjJ4, Arm::PjDefault, Arm::Shell]
        );
        let mut seen_positions = BTreeSet::new();
        for round in 0..arms.len() {
            let order = rotate_arms(&arms, round);
            seen_positions.insert(order[0]);
        }
        assert_eq!(seen_positions.len(), arms.len());
    }

    #[test]
    fn cut_at_last_newline_handles_boundaries_and_failures() {
        let dir = std::env::temp_dir().join(format!("pj-cut-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let input = dir.join("input");
        let output = dir.join("output");
        fs::write(&input, b"aaa\nbbb\nccc\n").unwrap();
        assert_eq!(cut_at_last_newline(&input, &output, 9), Ok(8));
        assert_eq!(fs::read(&output).unwrap(), b"aaa\nbbb\n");
        assert_eq!(cut_at_last_newline(&input, &output, 4), Ok(4));
        assert_eq!(fs::read(&output).unwrap(), b"aaa\n");
        assert_eq!(cut_at_last_newline(&input, &output, 100), Ok(12));
        assert_eq!(fs::read(&output).unwrap(), b"aaa\nbbb\nccc\n");
        assert!(cut_at_last_newline(&input, &output, 3).is_err());
        fs::write(&input, b"no newline").unwrap();
        assert!(cut_at_last_newline(&input, &output, 100).is_err());
        fs::write(&input, b"").unwrap();
        assert!(cut_at_last_newline(&input, &output, 100).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn generated_fixture_is_deterministic_and_has_error_lines() {
        let first = generated_log_bytes();
        let second = generated_log_bytes();
        assert_eq!(first, second);
        let text = String::from_utf8_lossy(&first);
        assert!(text.contains(" ERROR "));
        assert!(text.contains(" INFO "));
        assert!(first.len() >= 64 * 1024);
        assert!(first.ends_with(b"\n"));
    }

    #[test]
    fn ratio_option_requires_positive_denominator() {
        assert_eq!(ratio_option(10.0, 5.0), Some(2.0));
        assert_eq!(ratio_option(10.0, 0.0), None);
        assert_eq!(ratio_option(0.0, 5.0), None);
    }

    #[test]
    fn metric_stats_blanks_negative_baselines() {
        let mut flags = Vec::new();
        let rounds = vec![BTreeMap::from([
            (
                "shell",
                RoundMeasurement {
                    wall_ms: -1.0,
                    cpu_ms: -2.0,
                    exit_code: 0,
                    output_bytes: 1,
                },
            ),
            (
                "pj_serial",
                RoundMeasurement {
                    wall_ms: 1.0,
                    cpu_ms: 1.0,
                    exit_code: 0,
                    output_bytes: 1,
                },
            ),
        ])];
        let wall = metric_stats(
            &rounds,
            -1.0,
            1.0,
            "pj_serial",
            false,
            "zero_denominator",
            &mut flags,
        );
        let cpu = metric_stats(
            &rounds,
            -2.0,
            1.0,
            "pj_serial",
            true,
            "zero_cpu_baseline",
            &mut flags,
        );
        assert_eq!(wall.ratio, None);
        assert_eq!(cpu.ratio, None);
        assert!(flags.contains(&"zero_denominator".to_owned()));
        assert!(flags.contains(&"zero_cpu_baseline".to_owned()));
    }

    #[test]
    fn metric_stats_blanks_zero_denominators() {
        let mut flags = Vec::new();
        let rounds = vec![BTreeMap::from([
            (
                "shell",
                RoundMeasurement {
                    wall_ms: 0.0,
                    cpu_ms: 2.0,
                    exit_code: 0,
                    output_bytes: 1,
                },
            ),
            (
                "pj_serial",
                RoundMeasurement {
                    wall_ms: 1.0,
                    cpu_ms: 1.0,
                    exit_code: 0,
                    output_bytes: 1,
                },
            ),
        ])];
        let wall = metric_stats(
            &rounds,
            0.0,
            1.0,
            "pj_serial",
            false,
            "zero_denominator",
            &mut flags,
        );
        assert_eq!((wall.ratio, wall.ci_low, wall.ci_high), (None, None, None));
        assert!(flags.contains(&"zero_denominator".to_owned()));
        let cpu = metric_stats(
            &rounds,
            2.0,
            1.0,
            "pj_serial",
            true,
            "zero_cpu_baseline",
            &mut flags,
        );
        assert_eq!(cpu.ratio, Some(2.0));
    }
}
