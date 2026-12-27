//! Deterministic fixture generator, benchmark runner, and parity checker for Pipejoin.
//! Compiled by scripts/bench.sh with rustc (std only; no external crates).

use std::cmp::Ordering;
use std::env;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

const SEED: u64 = 0x504A_4245_4E43_4831;
const DEFAULT_RUNS: usize = 5;
const EFFECTIVE_JOB_CAP: usize = 32;

const FULL_ACCESS_BYTES: usize = 16 * 1024 * 1024;
const FULL_EVENTS_BYTES: usize = 12 * 1024 * 1024;
const FULL_COLD_BYTES: usize = 1024 * 1024;

const SMOKE_ACCESS_BYTES: usize = 256 * 1024;
const SMOKE_EVENTS_BYTES: usize = 128 * 1024;
const SMOKE_COLD_BYTES: usize = 64 * 1024;

struct Lcg {
    state: u64,
}

impl Lcg {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next(&mut self) -> u64 {
        self.state = self
            .state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.state
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound.max(1)
    }
}

struct Config {
    mode: String,
    pj: PathBuf,
    root: PathBuf,
    runs: usize,
    smoke: bool,
}

fn parse_config() -> Result<Config, String> {
    let mut mode = "bench".to_owned();
    let mut pj = PathBuf::from("target/release/pj");
    let mut root = env::current_dir().map_err(|error| format!("cwd: {error}"))?;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--mode" => {
                mode = args
                    .next()
                    .ok_or_else(|| "missing value for --mode".to_owned())?;
            }
            "--pj" => {
                pj = PathBuf::from(
                    args.next()
                        .ok_or_else(|| "missing value for --pj".to_owned())?,
                );
            }
            "--root" => {
                root = PathBuf::from(
                    args.next()
                        .ok_or_else(|| "missing value for --root".to_owned())?,
                );
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    if !matches!(mode.as_str(), "bench" | "smoke" | "fixtures") {
        return Err(format!("unknown mode: {mode}"));
    }
    let smoke = mode == "smoke";
    let runs = if smoke {
        1
    } else {
        env::var("PJ_BENCH_RUNS")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .filter(|value| *value > 0)
            .unwrap_or(DEFAULT_RUNS)
    };
    Ok(Config {
        mode,
        pj,
        root,
        runs,
        smoke,
    })
}

fn write_access_fixture(path: &Path, target_bytes: usize, exact: bool) -> Result<u64, String> {
    let file = File::create(path).map_err(|error| format!("create {}: {error}", path.display()))?;
    let mut writer = BufWriter::new(file);
    let mut rng = Lcg::new(SEED);
    let methods = ["GET", "POST", "PUT"];
    let agents = ["curl/8.4", "Mozilla/5.0", "pj-bench/1.0", "agent/2.1"];
    let mut written = 0_usize;
    let mut line_index = 0_usize;
    while written < target_bytes {
        let ip = format!(
            "10.{}.{}.{}",
            rng.below(8),
            rng.below(64),
            rng.below(256)
        );
        let method = methods[(rng.below(3)) as usize];
        let path_text = if line_index % 3 == 0 {
            format!("/api/orders/{}", rng.below(10_000))
        } else if line_index % 7 == 0 {
            format!("/api/users/{}", rng.below(5_000))
        } else {
            format!("/static/asset-{}.js", rng.below(100))
        };
        let status = if line_index % 11 == 0 { 500 } else { 200 };
        let bytes = 100 + rng.below(50_000);
        let agent = agents[(rng.below(4)) as usize];
        let line = format!(
            "{ip} - - [26/Dec/2026:12:{:02}:{:02} +0000] \"{method} {path_text} HTTP/1.1\" {status} {bytes} \"-\" \"{agent}\"\n",
            line_index % 60,
            (line_index * 7) % 60
        );
        if exact && written + line.len() > target_bytes {
            break;
        }
        writer
            .write_all(line.as_bytes())
            .map_err(|error| format!("write {}: {error}", path.display()))?;
        written += line.len();
        line_index += 1;
    }
    if exact && written < target_bytes {
        let padding = vec![b' '; target_bytes - written];
        writer
            .write_all(&padding)
            .map_err(|error| format!("write padding {}: {error}", path.display()))?;
        written = target_bytes;
    }
    writer
        .flush()
        .map_err(|error| format!("flush {}: {error}", path.display()))?;
    Ok(written as u64)
}

fn write_events_fixture(path: &Path, target_bytes: usize) -> Result<u64, String> {
    let file = File::create(path).map_err(|error| format!("create {}: {error}", path.display()))?;
    let mut writer = BufWriter::new(file);
    let mut rng = Lcg::new(SEED ^ 0xA5A5_5A5A);
    let mut written = 0_usize;
    let mut line_index = 0_usize;
    while written < target_bytes {
        let level = if line_index % 5 == 0 { "error" } else { "info" };
        let user = rng.below(50);
        let path_id = rng.below(2_000);
        let line = format!(
            "{{\"ts\":{}, \"level\":\"{level}\", \"user\":\"user{user:02}\", \"path\":\"/api/items/{path_id}\", \"msg\":\"event {line_index}\"}}\n",
            1_700_000_000 + line_index
        );
        writer
            .write_all(line.as_bytes())
            .map_err(|error| format!("write {}: {error}", path.display()))?;
        written += line.len();
        line_index += 1;
    }
    writer
        .flush()
        .map_err(|error| format!("flush {}: {error}", path.display()))?;
    Ok(written as u64)
}

struct FixtureSizes {
    access: usize,
    events: usize,
    cold: usize,
}

fn fixture_sizes(smoke: bool) -> FixtureSizes {
    if smoke {
        FixtureSizes {
            access: SMOKE_ACCESS_BYTES,
            events: SMOKE_EVENTS_BYTES,
            cold: SMOKE_COLD_BYTES,
        }
    } else {
        FixtureSizes {
            access: FULL_ACCESS_BYTES,
            events: FULL_EVENTS_BYTES,
            cold: FULL_COLD_BYTES,
        }
    }
}

struct Fixtures {
    access: PathBuf,
    events: PathBuf,
    cold: PathBuf,
}

fn generate_fixtures(root: &Path, smoke: bool) -> Result<(Fixtures, FixtureSizes), String> {
    let dir = root.join("target/fixtures");
    fs::create_dir_all(&dir).map_err(|error| format!("create {}: {error}", dir.display()))?;
    let sizes = fixture_sizes(smoke);
    let access = dir.join("access.log");
    let events = dir.join("events.jsonl");
    let cold = dir.join("cold.log");
    write_access_fixture(&access, sizes.access, false)?;
    write_events_fixture(&events, sizes.events)?;
    write_access_fixture(&cold, sizes.cold, true)?;
    Ok((
        Fixtures {
            access,
            events,
            cold,
        },
        sizes,
    ))
}

fn clean_command(program: &Path, cache_dir: &Path) -> Command {
    let mut command = Command::new(program);
    for key in [
        "LC_ALL",
        "LC_CTYPE",
        "LC_COLLATE",
        "LC_NUMERIC",
        "LANG",
        "PJ_DISABLE",
        "PIPEJOIN_JIT_FORCE_FAIL",
    ] {
        command.env_remove(key);
    }
    command.env("LC_ALL", "C");
    command.env("PIPEJOIN_CACHE_DIR", cache_dir);
    command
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
    let take = bytes.len().min(96);
    for &byte in &bytes[..take] {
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
    if bytes.len() > take {
        out.push_str("...");
    }
    out
}

fn check_parity(name: &str, mode: &str, reference: &Output, candidate: &Output) -> Result<(), String> {
    let ref_status = exit_code(reference);
    let cand_status = exit_code(candidate);
    if reference.stdout == candidate.stdout && ref_status == cand_status {
        return Ok(());
    }
    Err(format!(
        "parity mismatch for {name} ({mode}): shell_status={ref_status} candidate_status={cand_status} shell_stdout=\"{}\" candidate_stdout=\"{}\"",
        escape_bytes(&reference.stdout),
        escape_bytes(&candidate.stdout)
    ))
}

fn run_shell(pipeline: &str, root: &Path, cache_dir: &Path) -> Result<(Duration, Output), String> {
    let mut command = clean_command(Path::new("/bin/sh"), cache_dir);
    command.arg("-c").arg(pipeline).current_dir(root).stdin(Stdio::null());
    let start = Instant::now();
    let output = command
        .output()
        .map_err(|error| format!("spawn shell: {error}"))?;
    Ok((start.elapsed(), output))
}

fn run_pj(
    config: &Config,
    pipeline: &str,
    jobs: Option<usize>,
    cache_dir: &Path,
) -> Result<(Duration, Output), String> {
    let mut command = clean_command(&config.pj, cache_dir);
    if let Some(jobs) = jobs {
        command.arg("--jobs").arg(jobs.to_string());
    }
    command
        .arg("--")
        .arg(pipeline)
        .current_dir(&config.root)
        .stdin(Stdio::null());
    let start = Instant::now();
    let output = command
        .output()
        .map_err(|error| format!("spawn pj {}: {error}", config.pj.display()))?;
    Ok((start.elapsed(), output))
}

fn explain_parallel_line(config: &Config, pipeline: &str, cache_dir: &Path) -> Result<String, String> {
    let mut command = clean_command(&config.pj, cache_dir);
    command
        .arg("--explain")
        .arg("--")
        .arg(pipeline)
        .current_dir(&config.root)
        .stdin(Stdio::null());
    let output = command
        .output()
        .map_err(|error| format!("spawn pj --explain: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "pj --explain failed for {pipeline}: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(text
        .lines()
        .find(|line| line.starts_with("Parallel:"))
        .unwrap_or("Parallel: (missing)")
        .to_owned())
}

fn median_ms(mut samples: Vec<f64>) -> f64 {
    samples.sort_by(|left, right| left.partial_cmp(right).unwrap_or(Ordering::Equal));
    let count = samples.len();
    if count == 0 {
        return 0.0;
    }
    if count % 2 == 1 {
        samples[count / 2]
    } else {
        (samples[count / 2 - 1] + samples[count / 2]) / 2.0
    }
}

struct Pipeline {
    name: &'static str,
    pipeline: String,
    report_parallel: bool,
    serial_note: &'static str,
}

fn pipeline_specs(fixtures: &Fixtures, root: &Path) -> Vec<Pipeline> {
    let relative = |path: &Path| {
        path.strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .into_owned()
    };
    let access = relative(&fixtures.access);
    let events = relative(&fixtures.events);
    let cold = relative(&fixtures.cold);
    vec![
        Pipeline {
            name: "orders-by-ip",
            pipeline: format!(
                "cat {access} | grep '/api/orders' | cut -d' ' -f1 | sort | uniq -c | sort -nr | head -n 10"
            ),
            report_parallel: true,
            serial_note: "",
        },
        Pipeline {
            name: "status-500-upper",
            pipeline: format!("cat {access} | tr a-z A-Z | grep ' 500 ' | wc -l"),
            report_parallel: true,
            serial_note: "",
        },
        Pipeline {
            name: "awk-print-sort-unique",
            pipeline: format!("cat {access} | awk '{{print $1}}' | sort -u | wc -l"),
            report_parallel: true,
            serial_note: "",
        },
        Pipeline {
            name: "sort-unique-count",
            pipeline: format!("cat {access} | sort -u | wc -l"),
            report_parallel: true,
            serial_note: "",
        },
        Pipeline {
            name: "jsonl-user-count",
            pipeline: format!("cat {events} | jq -r '.user' | wc -l"),
            report_parallel: false,
            serial_note: "n/a (serial jq)",
        },
        Pipeline {
            name: "cold-1mib-orders",
            pipeline: format!("cat {cold} | grep '/api/orders' | wc -l"),
            report_parallel: false,
            serial_note: "n/a (below 8 MiB threshold)",
        },
    ]
}

struct Measurement {
    shell_ms: f64,
    serial_ms: f64,
    parallel_ms: f64,
    shell_speedup: f64,
    parallel_scaling: Option<f64>,
    plan: String,
}

fn measure_pipeline(
    config: &Config,
    spec: &Pipeline,
    cache_dir: &Path,
) -> Result<Measurement, String> {
    let mut shell_samples = Vec::with_capacity(config.runs);
    let mut serial_samples = Vec::with_capacity(config.runs);
    let mut parallel_samples = Vec::with_capacity(config.runs);
    let mut reference: Option<Output> = None;
    for _ in 0..config.runs {
        let (duration, output) = run_shell(&spec.pipeline, &config.root, cache_dir)?;
        if let Some(first) = &reference {
            check_parity(spec.name, "shell repeat", first, &output)?;
        } else {
            if exit_code(&output) != 0 {
                return Err(format!(
                    "shell oracle failed for {}: status {} stderr={}",
                    spec.name,
                    exit_code(&output),
                    String::from_utf8_lossy(&output.stderr)
                ));
            }
            reference = Some(output.clone());
        }
        shell_samples.push(duration.as_secs_f64() * 1000.0);
    }
    let Some(reference) = reference else {
        return Err(format!("no shell runs for {}", spec.name));
    };
    for _ in 0..config.runs {
        let (duration, output) = run_pj(config, &spec.pipeline, Some(1), cache_dir)?;
        check_parity(spec.name, "pj --jobs 1", &reference, &output)?;
        serial_samples.push(duration.as_secs_f64() * 1000.0);
    }
    for _ in 0..config.runs {
        let (duration, output) = run_pj(config, &spec.pipeline, None, cache_dir)?;
        check_parity(spec.name, "pj default jobs", &reference, &output)?;
        parallel_samples.push(duration.as_secs_f64() * 1000.0);
    }
    let shell_ms = median_ms(shell_samples);
    let serial_ms = median_ms(serial_samples);
    let parallel_ms = median_ms(parallel_samples);
    if shell_ms <= 0.0 || serial_ms <= 0.0 {
        return Err(format!("invalid timing for {}", spec.name));
    }
    let shell_speedup = shell_ms / parallel_ms;
    let parallel_scaling = spec
        .report_parallel
        .then_some(serial_ms / parallel_ms);
    let plan = explain_parallel_line(config, &spec.pipeline, cache_dir)?;
    Ok(Measurement {
        shell_ms,
        serial_ms,
        parallel_ms,
        shell_speedup,
        parallel_scaling,
        plan,
    })
}

fn host_cpu() -> String {
    if cfg!(target_os = "macos") {
        if let Ok(output) = Command::new("sysctl")
            .args(["-n", "machdep.cpu.brand_string"])
            .output()
        {
            let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            if !text.is_empty() {
                return text;
            }
        }
    }
    if let Ok(text) = fs::read_to_string("/proc/cpuinfo") {
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("model name") {
                if let Some(value) = rest.split(':').nth(1) {
                    return value.trim().to_owned();
                }
            }
        }
    }
    env::consts::ARCH.to_owned()
}

fn host_os() -> String {
    let output = Command::new("uname").args(["-srm"]).output();
    output
        .ok()
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| "unknown".to_owned())
}

fn effective_jobs() -> usize {
    std::thread::available_parallelism()
        .map(|count| count.get().min(EFFECTIVE_JOB_CAP))
        .unwrap_or(1)
}

fn pj_version(pj: &Path) -> String {
    Command::new(pj)
        .arg("--version")
        .output()
        .ok()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .unwrap_or_else(|| "unknown".to_owned())
}

fn run_smoke(config: &Config, fixtures: &Fixtures, cache_dir: &Path) -> Result<(), String> {
    let specs = pipeline_specs(fixtures, &config.root);
    for spec in &specs {
        let (_, shell) = run_shell(&spec.pipeline, &config.root, cache_dir)?;
        if exit_code(&shell) != 0 {
            return Err(format!("smoke shell failed for {}", spec.name));
        }
        let (_, serial) = run_pj(config, &spec.pipeline, Some(1), cache_dir)?;
        check_parity(spec.name, "smoke --jobs 1", &shell, &serial)?;
        let (_, parallel) = run_pj(config, &spec.pipeline, None, cache_dir)?;
        check_parity(spec.name, "smoke default jobs", &shell, &parallel)?;
        let plan = explain_parallel_line(config, &spec.pipeline, cache_dir)?;
        println!("smoke: {} parity ok ({plan})", spec.name);
    }
    println!("bench smoke: {} pipelines parity ok", specs.len());
    Ok(())
}

fn run_bench(config: &Config, fixtures: &Fixtures) -> Result<(), String> {
    let cache_dir = config.root.join("target/fixtures/cache");
    fs::create_dir_all(&cache_dir).map_err(|error| format!("cache dir: {error}"))?;
    let jobs = effective_jobs();
    println!("== Pipejoin benchmark ==");
    println!("os: {}", host_os());
    println!("cpu: {}", host_cpu());
    println!("core_count: {}", jobs);
    println!("effective_jobs: {jobs}");
    println!("runs: {}", config.runs);
    println!("shell: /bin/sh");
    println!("pj: {} ({})", pj_version(&config.pj), config.pj.display());
    println!(
        "fixtures: access.log={}B events.jsonl={}B cold.log={}B under target/fixtures/",
        fs::metadata(&fixtures.access).map_or(0, |meta| meta.len()),
        fs::metadata(&fixtures.events).map_or(0, |meta| meta.len()),
        fs::metadata(&fixtures.cold).map_or(0, |meta| meta.len())
    );
    println!();
    println!(
        "{:<24} {:>10} {:>10} {:>11} {:>13} {:>16} {:>8}",
        "pipeline", "shell_ms", "serial_ms", "parallel_ms", "shell_speedup", "parallel_scaling", "plan"
    );
    let specs = pipeline_specs(fixtures, &config.root);
    let mut plans = Vec::new();
    for spec in &specs {
        let result = measure_pipeline(config, spec, &cache_dir)?;
        let scaling = match result.parallel_scaling {
            Some(value) => format!("{value:.2}x"),
            None => spec.serial_note.to_owned(),
        };
        let plan_short = if result.plan.starts_with("Parallel: enabled") {
            "enabled"
        } else if result.plan.starts_with("Parallel: serial") {
            "serial"
        } else {
            "unknown"
        };
        println!(
            "{:<24} {:>10.2} {:>10.2} {:>11.2} {:>12.2}x {:>16} {:>8}",
            spec.name,
            result.shell_ms,
            result.serial_ms,
            result.parallel_ms,
            result.shell_speedup,
            scaling,
            plan_short
        );
        plans.push((spec.name, result.plan));
    }
    println!();
    println!("plans:");
    for (name, plan) in plans {
        println!("  {name}: {plan}");
    }
    println!();
    println!("notes:");
    println!("  timings include process startup and input-profile probing/NUL scan");
    println!("  shell_speedup = shell_ms / parallel_ms (default jobs)");
    println!("  parallel_scaling = serial_ms / parallel_ms; JSONL reports serial fused speedup only");
    println!("  cold-1mib-orders is below the 8 MiB parallel threshold (serial startup check)");
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("bench: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let config = parse_config()?;
    let need_fixtures = match config.mode.as_str() {
        "fixtures" => true,
        "smoke" => true,
        "bench" => true,
        other => return Err(format!("unknown mode: {other}")),
    };
    let (fixtures, sizes) = generate_fixtures(&config.root, config.smoke)?;
    if config.mode == "fixtures" {
        println!(
            "fixtures: {} ({} bytes, target {}), {} ({} bytes, target {}), {} ({} bytes, target {})",
            fixtures.access.display(),
            fs::metadata(&fixtures.access).map_or(0, |meta| meta.len()),
            sizes.access,
            fixtures.events.display(),
            fs::metadata(&fixtures.events).map_or(0, |meta| meta.len()),
            sizes.events,
            fixtures.cold.display(),
            fs::metadata(&fixtures.cold).map_or(0, |meta| meta.len()),
            sizes.cold
        );
        return Ok(());
    }
    if config.mode == "smoke" {
        let cache_dir = config.root.join("target/fixtures/cache");
        fs::create_dir_all(&cache_dir).map_err(|error| format!("cache dir: {error}"))?;
        return run_smoke(&config, &fixtures, &cache_dir);
    }
    if !need_fixtures {
        return Ok(());
    }
    run_bench(&config, &fixtures)
}
