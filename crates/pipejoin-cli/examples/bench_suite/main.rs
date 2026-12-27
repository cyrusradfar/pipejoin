//! Benchmark suite tooling for Pipejoin (`bench_suite` Cargo example).
//!
//! This example is tooling, not part of the `pj` binary. It includes
//! `benchmarks/common.rs` via `#[path]` so the shared helpers stay covered by
//! `cargo fmt --check`, Clippy, and workspace tests.

#[path = "../../../../benchmarks/common.rs"]
mod common;

use std::path::{Path, PathBuf};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("selftest") => run_selftest(),
        _ => Err("usage: bench_suite selftest".to_owned()),
    };
    if let Err(error) = result {
        eprintln!("bench_suite: {error}");
        std::process::exit(2);
    }
}

fn temp_dir() -> Result<PathBuf, String> {
    let base = std::env::temp_dir();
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
