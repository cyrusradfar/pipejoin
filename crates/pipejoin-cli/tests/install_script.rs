//! Integration tests for `scripts/install.sh` using a local fake release layout.

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

fn temp_dir(tag: &str) -> PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("pj-install-{tag}-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mk dir");
    dir
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

fn host_target() -> String {
    let os = Command::new("uname").arg("-s").output().expect("uname -s");
    let arch = Command::new("uname").arg("-m").output().expect("uname -m");
    let os = String::from_utf8_lossy(&os.stdout).trim().to_owned();
    let arch = String::from_utf8_lossy(&arch.stdout).trim().to_owned();
    match (os.as_str(), arch.as_str()) {
        ("Darwin", "arm64") => "aarch64-apple-darwin".to_owned(),
        ("Darwin", "x86_64") => "x86_64-apple-darwin".to_owned(),
        ("Linux", "x86_64" | "amd64") => "x86_64-unknown-linux-musl".to_owned(),
        ("Linux", "aarch64" | "arm64") => "aarch64-unknown-linux-musl".to_owned(),
        other => panic!("unsupported host for install test: {other:?}"),
    }
}

fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
}

fn build_fake_release(root: &Path) -> PathBuf {
    let release = root.join("release");
    std::fs::create_dir_all(&release).expect("release dir");
    let script = repo_root().join("scripts/package-release.sh");
    let output = Command::new(&script)
        .arg(host_target())
        .arg(env!("CARGO_BIN_EXE_pj"))
        .arg(env!("CARGO_PKG_VERSION"))
        .arg(&release)
        .current_dir(repo_root())
        .output()
        .expect("package release");
    assert!(
        output.status.success(),
        "package-release failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    release
}

fn run_install(root: &Path, release_base: &str, install_dir: &Path) -> Output {
    let home = root.join("home");
    std::fs::create_dir_all(&home).expect("home");
    let script = repo_root().join("scripts/install.sh");
    Command::new("/bin/sh")
        .arg(&script)
        .env("HOME", &home)
        .env("PJ_INSTALL_DIR", install_dir)
        .env("PJ_VERSION", env!("CARGO_PKG_VERSION"))
        .env("PJ_RELEASE_BASE_URL", release_base)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .expect("run install.sh")
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "install failed: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn assert_failure_contains(output: &Output, needle: &str) {
    assert!(!output.status.success(), "install must fail");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(needle),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn create_rc_markers(home: &Path) {
    let fish_dir = home.join(".config/fish");
    std::fs::create_dir_all(&fish_dir).expect("fish dir");
    std::fs::write(home.join(".zshrc"), b"# zsh marker\n").expect("zshrc");
    std::fs::write(home.join(".bashrc"), b"# bash marker\n").expect("bashrc");
    std::fs::write(fish_dir.join("config.fish"), b"# fish marker\n").expect("config.fish");
}

fn assert_rc_markers_unchanged(home: &Path) {
    assert_eq!(
        std::fs::read(home.join(".zshrc")).expect("zshrc"),
        b"# zsh marker\n"
    );
    assert_eq!(
        std::fs::read(home.join(".bashrc")).expect("bashrc"),
        b"# bash marker\n"
    );
    assert_eq!(
        std::fs::read(home.join(".config/fish/config.fish")).expect("config.fish"),
        b"# fish marker\n"
    );
}

fn assert_install_messages(stdout: &str) {
    let installed = format!("Installed pj {}", env!("CARGO_PKG_VERSION"));
    for needle in [
        installed.as_str(),
        "pj-sh",
        "pj-bash",
        "export LC_ALL=C",
        "pj init zsh",
        "pj init bash",
        "pj init fish",
        "PJ_DISABLE=1",
    ] {
        assert!(stdout.contains(needle), "missing {needle:?} in {stdout}");
    }
}

fn assert_wrapper_symlink(link: &Path) {
    let meta = std::fs::symlink_metadata(link).expect("symlink metadata");
    assert!(
        meta.file_type().is_symlink(),
        "{} not symlink",
        link.display()
    );
    assert_eq!(
        std::fs::read_link(link).expect("readlink").to_str(),
        Some("pj")
    );
}

fn assert_installed_version(pj: &Path) {
    let version = Command::new(pj)
        .arg("--version")
        .env("LC_ALL", "C")
        .output()
        .expect("version");
    assert_eq!(
        String::from_utf8_lossy(&version.stdout).trim(),
        format!("pj {}", env!("CARGO_PKG_VERSION"))
    );
}

fn assert_pj_file_executable(pj: &Path) {
    assert!(pj.is_file());
    let mode = std::fs::metadata(pj)
        .expect("pj metadata")
        .permissions()
        .mode();
    assert_ne!(mode & 0o111, 0, "pj must be executable");
}

fn assert_wrapper_runs(wrapper: &Path, pipeline: &str, cache: &Path) {
    let output = Command::new(wrapper)
        .args(["-c", pipeline])
        .env("LC_ALL", "C")
        .env("PIPEJOIN_CACHE_DIR", cache)
        .stdin(Stdio::null())
        .output()
        .expect("wrapper");
    assert!(
        output.status.success(),
        "wrapper failed: {}",
        wrapper.display()
    );
    assert_eq!(output.stdout, b"foo line\n");
}

fn assert_installed_wrappers_work(root: &Path, pj_sh: &Path, pj_bash: &Path) {
    let input = root.join("input.txt");
    std::fs::write(&input, b"foo line\nbar line\n").expect("input");
    let cache = root.join("cache");
    let pipeline = format!("cat {} | grep foo", shell_quote(&input));
    for wrapper in [pj_sh, pj_bash] {
        assert_wrapper_runs(wrapper, &pipeline, &cache);
    }
}

#[test]
fn install_script_installs_binary_and_wrappers_without_rc_edits() {
    let root = temp_dir("ok");
    let release = build_fake_release(&root);
    let base = format!("file://{}", release.display());
    let install_dir = root.join("bin");
    let home = root.join("home");
    std::fs::create_dir_all(&home).expect("home");
    create_rc_markers(&home);
    let output = run_install(&root, &base, &install_dir);
    assert_success(&output);
    assert_install_messages(&String::from_utf8_lossy(&output.stdout));
    assert_rc_markers_unchanged(&home);
    let pj = install_dir.join("pj");
    let pj_sh = install_dir.join("pj-sh");
    let pj_bash = install_dir.join("pj-bash");
    assert_pj_file_executable(&pj);
    assert_wrapper_symlink(&pj_sh);
    assert_wrapper_symlink(&pj_bash);
    assert_installed_version(&pj);
    assert_installed_wrappers_work(&root, &pj_sh, &pj_bash);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn install_script_fails_cleanly_on_bad_hash_and_missing_asset() {
    let root = temp_dir("fail");
    let release = build_fake_release(&root);
    create_rc_markers(&root.join("home"));
    std::fs::create_dir_all(root.join("home")).expect("home");

    let bad_release = root.join("bad-release");
    std::fs::create_dir_all(&bad_release).expect("bad release");
    for entry in std::fs::read_dir(&release).expect("read release") {
        let path = entry.expect("entry").path();
        let target = bad_release.join(path.file_name().expect("name"));
        std::fs::copy(&path, &target).expect("copy release file");
    }
    let checksum_file = std::fs::read_dir(&bad_release)
        .expect("read bad")
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .find(|path| path.to_string_lossy().ends_with(".sha256"))
        .expect("checksum file");
    std::fs::write(&checksum_file, format!("{}  asset\n", "0".repeat(64)))
        .expect("corrupt checksum");
    let bad_install = root.join("bad-install");
    let output = run_install(
        &root,
        &format!("file://{}", bad_release.display()),
        &bad_install,
    );
    assert_failure_contains(&output, "checksum mismatch");
    assert!(!bad_install.join("pj").exists());
    assert_rc_markers_unchanged(&root.join("home"));

    let missing_release = root.join("missing-release");
    std::fs::create_dir_all(&missing_release).expect("missing release");
    let missing_install = root.join("missing-install");
    let output = run_install(
        &root,
        &format!("file://{}", missing_release.display()),
        &missing_install,
    );
    assert_failure_contains(&output, "failed to fetch");
    assert!(!missing_install.join("pj").exists());
    assert_rc_markers_unchanged(&root.join("home"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn install_script_default_version_matches_package_version() {
    let script =
        std::fs::read_to_string(repo_root().join("scripts/install.sh")).expect("read install.sh");
    let expected = format!("version=${{PJ_VERSION:-{}}}", env!("CARGO_PKG_VERSION"));
    assert!(
        script.lines().any(|line| line.trim() == expected),
        "install.sh default version must match package version"
    );
}
