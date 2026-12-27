//! Benchmark suite tooling for Pipejoin (`bench_suite` Cargo example).
//!
//! This example is tooling, not part of the `pj` binary. It includes
//! `benchmarks/common.rs` via `#[path]` so the shared helpers stay covered by
//! `cargo fmt --check`, Clippy, and workspace tests.

#[path = "../../../../benchmarks/common.rs"]
mod common;

mod calc;
mod census;
mod constants;
mod export;
mod model;
mod plan;
mod replay;
mod report;
mod runner;
mod slices;
#[cfg(test)]
mod tests;
mod timing;
mod tsv;
mod validate;

use std::env;
use std::path::{Path, PathBuf};

use runner::SuiteConfig;

fn usage() -> &'static str {
    "usage: bench_suite <selftest|hash|verify-sha256|verify-file|cut-lines|slice|smoke|run|report|census|replay|calc|export> [flags]"
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if let Err(error) = dispatch(&args) {
        eprintln!("bench_suite: {error}");
        std::process::exit(1);
    }
}

fn dispatch(args: &[String]) -> Result<(), String> {
    let Some((command, rest)) = args.split_first() else {
        return Err(usage().to_owned());
    };
    match command.as_str() {
        "selftest" => run_selftest(),
        "hash" => hash_command(rest),
        "verify-sha256" => verify_command(rest),
        "cut-lines" => cut_lines_command(rest),
        "slice" => slice_command(rest),
        "verify-file" => verify_file_command(rest),
        "smoke" => runner::run_suite(&parse_suite_config(rest, true)?),
        "run" => runner::run_suite(&parse_suite_config(rest, false)?),
        "report" => report::run_report(rest),
        "census" => census::run_census(rest),
        "replay" => replay::run_replay(rest),
        "calc" => calc::run_calc(rest),
        "export" => export::run_export(rest),
        other => Err(format!("unknown subcommand {other:?}; {}", usage())),
    }
}

fn next_value(args: &[String], index: &mut usize, flag: &str) -> Result<String, String> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| format!("missing value for {flag}"))
}

fn parse_u32_flag(value: &str, flag: &str) -> Result<u32, String> {
    value
        .parse::<u32>()
        .map_err(|error| format!("invalid value for {flag}: {value:?} ({error})"))
}

fn parse_suite_config(args: &[String], smoke: bool) -> Result<SuiteConfig, String> {
    let mut root = env::current_dir().map_err(|error| format!("cwd: {error}"))?;
    let mut pj: Option<PathBuf> = None;
    let mut out_dir = None;
    let mut segment = None;
    let mut case_filter = None;
    let mut runs = None;
    let mut warmup = None;
    let mut index = 0;
    while index < args.len() {
        let flag = args[index].as_str();
        match flag {
            "--root" => root = PathBuf::from(next_value(args, &mut index, flag)?),
            "--pj" => pj = Some(PathBuf::from(next_value(args, &mut index, flag)?)),
            "--out" => out_dir = Some(PathBuf::from(next_value(args, &mut index, flag)?)),
            "--segment" => segment = Some(next_value(args, &mut index, flag)?),
            "--case" => case_filter = Some(next_value(args, &mut index, flag)?),
            "--runs" => {
                let value = next_value(args, &mut index, flag)?;
                runs = Some(parse_u32_flag(&value, flag)?);
            }
            "--warmup" => {
                let value = next_value(args, &mut index, flag)?;
                warmup = Some(parse_u32_flag(&value, flag)?);
            }
            other => return Err(format!("unknown argument {other:?}; {}", usage())),
        }
        index += 1;
    }
    let pj = pj
        .or_else(|| env::var("PJ_SUITE_PJ").ok().map(PathBuf::from))
        .unwrap_or_else(|| root.join("target/release/pj"));
    Ok(SuiteConfig {
        root,
        pj,
        out_dir,
        smoke,
        segment,
        case_filter,
        runs,
        warmup,
    })
}

fn hash_command(args: &[String]) -> Result<(), String> {
    let [path] = args else {
        return Err("usage: bench_suite hash <path>".to_owned());
    };
    println!("{}", runner::hash_file(Path::new(path))?);
    Ok(())
}

fn cut_lines_command(args: &[String]) -> Result<(), String> {
    let [input, output, max_bytes] = args else {
        return Err("usage: bench_suite cut-lines <input> <output> <max_bytes>".to_owned());
    };
    let limit = max_bytes
        .parse::<u64>()
        .map_err(|error| format!("invalid max_bytes {max_bytes:?}: {error}"))?;
    let written = runner::cut_at_last_newline(Path::new(input), Path::new(output), limit)?;
    println!("{written}");
    Ok(())
}

fn slice_command(args: &[String]) -> Result<(), String> {
    let [sample, slice_id, out] = args else {
        return Err("usage: bench_suite slice <sample> <slice_id> <out>".to_owned());
    };
    let (bytes, sha) = slices::materialize_slice(Path::new(sample), slice_id, Path::new(out))?;
    println!("{slice_id}\t{bytes}\t{sha}");
    Ok(())
}

fn verify_file_command(args: &[String]) -> Result<(), String> {
    let [path, expected_bytes, expected_sha] = args else {
        return Err(
            "usage: bench_suite verify-file <path> <expected_bytes> <expected_sha256>".to_owned(),
        );
    };
    let expected = expected_bytes
        .parse::<u64>()
        .map_err(|error| format!("invalid expected_bytes {expected_bytes:?}: {error}"))?;
    let actual_bytes = std::fs::metadata(path)
        .map_err(|error| format!("stat {path}: {error}"))?
        .len();
    if actual_bytes != expected {
        return Err(format!(
            "byte mismatch for {path}: expected {expected} got {actual_bytes}"
        ));
    }
    runner::verify_sha256(expected_sha, Path::new(path))?;
    println!("verify ok: {path}");
    Ok(())
}

fn verify_command(args: &[String]) -> Result<(), String> {
    let [expected, path] = args else {
        return Err("usage: bench_suite verify-sha256 <expected_hex> <path>".to_owned());
    };
    runner::verify_sha256(expected, Path::new(path))?;
    println!("sha256 ok: {path}");
    Ok(())
}

fn temp_dir() -> Result<PathBuf, String> {
    let base = env::temp_dir();
    let unique = format!("pj-bench-suite-selftest-{}", std::process::id());
    let dir = base.join(unique);
    std::fs::create_dir_all(&dir).map_err(|error| format!("create {}: {error}", dir.display()))?;
    Ok(dir)
}

fn check(condition: bool, message: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(message.to_owned())
    }
}

fn selftest_sha() -> Result<(), String> {
    check(
        common::sha256_hex(b"abc")
            == "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        "sha256 abc vector",
    )?;
    check(
        common::sha256_hex(b"")
            == "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        "sha256 empty vector",
    )?;
    let mut hasher = common::Sha256::new();
    hasher.update(b"a");
    hasher.update(b"bc");
    let incremental = hasher.finalize();
    check(
        incremental == common::sha256_bytes(b"abc"),
        "incremental sha match",
    )?;
    check(
        common::hex_bytes(&incremental) == common::sha256_hex(b"abc"),
        "hex encoding",
    )?;
    let dir = temp_dir()?;
    let path = dir.join("abc.txt");
    std::fs::write(&path, b"abc").map_err(|error| format!("write fixture: {error}"))?;
    let file_hex = common::sha256_file_hex(&path)?;
    let file_digest = common::sha256_file(&path)?;
    check(file_hex == common::sha256_hex(b"abc"), "sha256 file hex")?;
    check(
        file_digest == incremental,
        "sha256 file digest matches bytes",
    )?;
    check(common::files_equal(&path, &path)?, "files_equal identical")?;
    std::fs::write(dir.join("other"), b"abd").map_err(|error| format!("write fixture: {error}"))?;
    check(
        !common::files_equal(&path, &dir.join("other"))?,
        "files_equal detects difference",
    )?;
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

fn selftest_env_and_stats() -> Result<(), String> {
    let command = common::sanitized_command(Path::new("/bin/sh"));
    let envs: Vec<(String, Option<String>)> = command
        .get_envs()
        .map(|(key, value)| {
            (
                key.to_string_lossy().into_owned(),
                value.map(|value| value.to_string_lossy().into_owned()),
            )
        })
        .collect();
    check(
        envs.iter()
            .any(|(key, value)| key == "LC_ALL" && value.as_deref() == Some("C")),
        "LC_ALL=C is set",
    )?;
    for key in common::SANITIZED_ENV_KEYS
        .iter()
        .filter(|key| **key != "LC_ALL")
    {
        check(
            envs.iter()
                .any(|(entry, value)| entry == key && value.is_none()),
            "sanitized env key removed",
        )?;
    }
    let status = std::process::Command::new("/bin/sh")
        .args(["-c", "exit 3"])
        .status()
        .map_err(|error| format!("spawn sh: {error}"))?;
    check(common::exit_code(status) == 3, "exit code mapping")?;
    let values = [1.0_f64, 2.0, 3.0, 4.0];
    check(
        (common::median(&values) - 2.5).abs() < f64::EPSILON,
        "median",
    )?;
    check((common::mean(&values) - 2.5).abs() < f64::EPSILON, "mean")?;
    check((common::mad(&values) - 1.0).abs() < f64::EPSILON, "mad")?;
    check(common::min_max(&values) == Some((1.0, 4.0)), "min_max")?;
    check(
        common::sorted(&[3.0, 1.0, 2.0]) == vec![1.0, 2.0, 3.0],
        "sorted",
    )?;
    check(common::escape_bytes(b"a\nb") == "a\\nb", "escape_bytes")?;
    check(!common::host_os().is_empty(), "host_os")?;
    check(!common::host_cpu().is_empty(), "host_cpu")?;
    check(
        (1..=common::EFFECTIVE_JOB_CAP).contains(&common::effective_jobs()),
        "effective_jobs",
    )?;
    Ok(())
}

fn run_selftest() -> Result<(), String> {
    selftest_sha()?;
    selftest_env_and_stats()?;
    println!("bench_suite selftest: ok");
    Ok(())
}
