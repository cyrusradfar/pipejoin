//! Integration tests for `pj init` hooks: syntax, CLI contract, and PTY routing.

use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::os::fd::{AsRawFd as _, FromRawFd as _};
use std::os::unix::ffi::OsStringExt as _;
use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);
// `ptsname` returns a static buffer; serialize PTY allocation across test threads.
static PTY_LOCK: Mutex<()> = Mutex::new(());

const LOCALE_KEYS: [&str; 5] = ["LC_ALL", "LC_CTYPE", "LC_COLLATE", "LC_NUMERIC", "LANG"];
const PROMPT_TIMEOUT: Duration = Duration::from_secs(10);
#[cfg(target_os = "macos")]
const DIAGNOSTIC: &str = "interactive bash hook requires bash >= 4.0";

#[derive(Clone, Copy, PartialEq, Eq)]
enum ShellKind {
    Zsh,
    Bash,
    Fish,
}

impl ShellKind {
    fn label(self) -> &'static str {
        match self {
            Self::Zsh => "zsh",
            Self::Bash => "bash >= 4",
            Self::Fish => "fish",
        }
    }

    fn initial_seq(self) -> u32 {
        match self {
            Self::Zsh | Self::Bash => 1,
            Self::Fish => 0,
        }
    }
}

#[derive(Clone)]
struct ShellSpec {
    kind: ShellKind,
    path: PathBuf,
}

fn temp_dir(tag: &str) -> PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("pj-hooks-{tag}-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mk dir");
    dir
}

fn shell_quote_path(path: &Path) -> String {
    pipejoin_cli::shell_single_quote(path.to_str().expect("utf8 path"))
}

fn write_executable(path: &Path, content: &str) {
    std::fs::write(path, content).expect("write executable");
    let mut perms = std::fs::metadata(path).expect("metadata").permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(path, perms).expect("chmod");
}

fn version_major(path: &Path) -> Option<u32> {
    let output = Command::new(path).arg("--version").output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text.lines().next()?;
    let token = line.split_whitespace().find(|part| part.contains('.'))?;
    let digits: String = token
        .trim_start_matches('v')
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

fn is_zsh(path: &Path) -> bool {
    let output = Command::new(path).arg("--version").output();
    output.is_ok_and(|out| String::from_utf8_lossy(&out.stdout).starts_with("zsh 5."))
}

fn is_fish(path: &Path) -> bool {
    let output = Command::new(path).arg("--version").output();
    output.is_ok_and(|out| String::from_utf8_lossy(&out.stdout).starts_with("fish"))
}

fn path_candidates(name: &str) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            candidates.push(dir.join(name));
        }
    }
    candidates
}

fn find_zsh() -> Option<PathBuf> {
    let mut candidates = path_candidates("zsh");
    for extra in ["/bin/zsh", "/opt/homebrew/bin/zsh", "/usr/bin/zsh"] {
        candidates.push(PathBuf::from(extra));
    }
    candidates
        .into_iter()
        .find(|path| path.is_file() && is_zsh(path))
}

fn find_fish() -> Option<PathBuf> {
    let mut candidates = path_candidates("fish");
    for extra in [
        "/opt/homebrew/bin/fish",
        "/usr/local/bin/fish",
        "/usr/bin/fish",
    ] {
        candidates.push(PathBuf::from(extra));
    }
    candidates
        .into_iter()
        .find(|path| path.is_file() && is_fish(path))
}

fn find_bash4() -> Option<PathBuf> {
    let mut candidates = vec![
        PathBuf::from("/opt/homebrew/bin/bash"),
        PathBuf::from("/usr/local/bin/bash"),
        PathBuf::from("/usr/bin/bash"),
        PathBuf::from("/bin/bash"),
    ];
    candidates.extend(path_candidates("bash"));
    candidates
        .into_iter()
        .find(|path| path.is_file() && version_major(path).is_some_and(|major| major >= 4))
}

#[cfg(target_os = "macos")]
fn find_old_bash() -> Option<PathBuf> {
    let mut candidates = vec![PathBuf::from("/bin/bash"), PathBuf::from("/usr/bin/bash")];
    candidates.extend(path_candidates("bash"));
    candidates
        .into_iter()
        .find(|path| path.is_file() && version_major(path).is_some_and(|major| major < 4))
}

fn find_shell(kind: ShellKind) -> Option<ShellSpec> {
    let path = match kind {
        ShellKind::Zsh => find_zsh()?,
        ShellKind::Bash => find_bash4()?,
        ShellKind::Fish => find_fish()?,
    };
    Some(ShellSpec { kind, path })
}

fn shells_required() -> bool {
    std::env::var("PJ_REQUIRE_SHELLS").is_ok_and(|value| !value.is_empty())
}

fn require_shell(kind: ShellKind) -> Option<ShellSpec> {
    let spec = find_shell(kind);
    if spec.is_none() {
        assert!(
            !shells_required(),
            "required shell not found: {}",
            kind.label()
        );
        eprintln!(
            "skipping {} PTY hook tests: shell not installed (set PJ_REQUIRE_SHELLS=1 to require)",
            kind.label()
        );
    }
    spec
}

fn run_pj_env(args: &[OsString], home: &Path, envs: &[(&str, &str)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pj"));
    command.env_clear();
    command.env("HOME", home);
    command.env("XDG_CONFIG_HOME", home.join(".config"));
    command.env("PIPEJOIN_CACHE_DIR", home.join("cache"));
    for key in LOCALE_KEYS {
        command.env_remove(key);
    }
    command.env("LC_ALL", "C");
    for (key, value) in envs {
        command.env(key, value);
    }
    command.args(args);
    command.output().expect("run pj")
}

fn collect_tree(root: &Path) -> Vec<(PathBuf, Vec<u8>, Option<std::time::SystemTime>)> {
    let mut entries = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(read) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in read {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let bytes = std::fs::read(&path).expect("read file");
            let modified = std::fs::metadata(&path)
                .ok()
                .and_then(|meta| meta.modified().ok());
            entries.push((path, bytes, modified));
        }
    }
    entries.sort_by(|left, right| left.0.cmp(&right.0));
    entries
}

fn syntax_check(shell: &Path, flag: &str, script: &Path) -> Output {
    Command::new(shell)
        .arg(flag)
        .arg(script)
        .output()
        .expect("syntax check")
}

fn assert_syntax_ok(shell: &Path, script: &Path) {
    let output = syntax_check(shell, "-n", script);
    assert!(
        output.status.success(),
        "{} -n failed: {}",
        shell.display(),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn quote_helper_handles_specials() {
    assert_eq!(pipejoin_cli::shell_single_quote(""), "''");
    assert_eq!(
        pipejoin_cli::shell_single_quote("grep 'x'"),
        "'grep '\\''x'\\'''"
    );
    assert_eq!(
        pipejoin_cli::shell_single_quote("line1\nline2"),
        "'line1\nline2'"
    );
    assert_eq!(pipejoin_cli::shell_single_quote("héllo ✓"), "'héllo ✓'");
}

fn run_init_script(shell: &str, home: &Path, scripts: &Path) -> std::path::PathBuf {
    let args = vec![OsString::from("init"), OsString::from(shell)];
    let output = run_pj_env(&args, home, &[]);
    assert_eq!(output.status.code(), Some(0), "pj init {shell}");
    let script_text = String::from_utf8(output.stdout).expect("utf8 hook");
    assert!(script_text.contains("_pj_single_quote"), "{shell}");
    let script_path = scripts.join(format!("hook.{shell}"));
    std::fs::write(&script_path, script_text.as_bytes()).expect("write script");
    script_path
}

fn check_init_syntax(shell: &str, script_path: &Path) {
    match shell {
        "zsh" => {
            if let Some(zsh) = find_zsh() {
                assert_syntax_ok(&zsh, script_path);
            } else {
                assert!(!shells_required(), "required shell not found: zsh");
                eprintln!("skipping zsh -n syntax check: zsh not installed");
            }
        }
        "bash" => {
            let system_bash = Path::new("/bin/bash");
            if system_bash.is_file() {
                assert_syntax_ok(system_bash, script_path);
            }
            if let Some(bash4) = find_bash4() {
                assert_syntax_ok(&bash4, script_path);
            } else {
                assert!(!shells_required(), "required shell not found: bash >= 4");
                eprintln!("skipping bash >= 4 -n syntax check: bash >= 4 not installed");
            }
        }
        "fish" => {
            if let Some(fish) = find_fish() {
                assert_syntax_ok(&fish, script_path);
            } else {
                assert!(!shells_required(), "required shell not found: fish");
                eprintln!("skipping fish -n syntax check: fish not installed");
            }
        }
        _ => unreachable!(),
    }
}

#[test]
fn init_prints_valid_scripts_without_touching_rc_files() {
    let root = temp_dir("init");
    let home = root.join("home");
    let scripts = root.join("scripts");
    let fish_dir = home.join(".config").join("fish");
    std::fs::create_dir_all(&fish_dir).expect("config dir");
    std::fs::create_dir_all(&scripts).expect("scripts dir");
    std::fs::create_dir_all(home.join("cache")).expect("cache dir");
    std::fs::write(home.join(".zshrc"), b"# zsh rc marker\n").expect("zshrc");
    std::fs::write(home.join(".bashrc"), b"# bash rc marker\n").expect("bashrc");
    std::fs::write(fish_dir.join("config.fish"), b"# fish rc marker\n").expect("fish rc");
    let before = collect_tree(&home);

    for shell in ["zsh", "bash", "fish"] {
        let script_path = run_init_script(shell, &home, &scripts);
        check_init_syntax(shell, &script_path);
    }
    assert_eq!(collect_tree(&home), before, "rc files or home changed");
    let cache_entries: Vec<_> = std::fs::read_dir(home.join("cache"))
        .expect("cache")
        .collect();
    assert!(cache_entries.is_empty(), "pj init touched cache");
    let _ = std::fs::remove_dir_all(&root);
}

fn assert_init_usage_error(args: &[OsString], home: &Path) {
    let output = run_pj_env(args, home, &[]);
    assert_eq!(output.status.code(), Some(2), "args {args:?}");
    assert!(output.stdout.is_empty(), "stdout for {args:?}");
}

#[test]
fn init_usage_errors_exit_two() {
    let root = temp_dir("init-usage");
    let cases: &[&[&str]] = &[
        &["init"],
        &["init", "sh"],
        &["init", "tcsh"],
        &["init", ""],
        &["init", "zsh", "extra"],
        &["init", "--help", "extra"],
    ];
    for items in cases {
        let args: Vec<OsString> = items.iter().map(OsString::from).collect();
        assert_init_usage_error(&args, &root);
    }
    let non_utf8 = vec![
        OsString::from("init"),
        OsString::from_vec(vec![b'z', b's', b'h', 0xff]),
    ];
    assert_init_usage_error(&non_utf8, &root);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn init_help_exits_zero_without_touching_home() {
    let root = temp_dir("init-help");
    let home = root.join("home");
    std::fs::create_dir_all(home.join("cache")).expect("cache");
    let before = collect_tree(&root);
    for items in [&["init", "--help"][..], &["init", "-h"][..]] {
        let args: Vec<OsString> = items.iter().map(OsString::from).collect();
        let output = run_pj_env(&args, &home, &[]);
        assert_eq!(output.status.code(), Some(0), "args {items:?}");
        let text = String::from_utf8(output.stdout).expect("utf8 help");
        assert!(
            text.contains("Usage: pj init zsh|bash|fish\n"),
            "missing usage in {text:?}"
        );
        assert!(
            text.contains("Exit codes:\n"),
            "missing exit codes in {text:?}"
        );
    }
    assert_eq!(collect_tree(&root), before, "init help changed files");
    let _ = std::fs::remove_dir_all(&root);
}

struct HookFixture {
    dir: PathBuf,
    home: PathBuf,
    config_home: PathBuf,
    data_home: PathBuf,
    cache_home: PathBuf,
    shim_log: PathBuf,
    shim_dir: PathBuf,
    cache_dir: PathBuf,
    input: PathBuf,
    quote_input: PathBuf,
    binary: PathBuf,
    big: PathBuf,
    rc_path: PathBuf,
    path_env: String,
}

const SHIM_TEMPLATE: &str = r#"#!/bin/sh
{
  printf '%s\n' "$#"
  for _pj_arg in "$@"; do
    printf '%s:' "${#_pj_arg}"
    printf '%s' "$_pj_arg"
    printf '\n'
  done
} >> "$PJ_SHIM_LOG"
exec __REAL_PJ__ "$@"
"#;

impl HookFixture {
    fn new(tag: &str) -> Self {
        Self::with_fake_grep(tag, true)
    }

    fn new_with_real_grep(tag: &str) -> Self {
        Self::with_fake_grep(tag, false)
    }

    fn with_fake_grep(tag: &str, fake_grep: bool) -> Self {
        let dir = temp_dir(tag);
        let home = dir.join("home");
        let config_home = dir.join("config");
        let data_home = dir.join("data");
        let cache_home = dir.join("cache-home");
        let shim_dir = dir.join("shim-bin");
        let cache_dir = dir.join("pj-cache");
        for path in [
            &home,
            &config_home,
            &data_home,
            &cache_home,
            &shim_dir,
            &cache_dir,
        ] {
            std::fs::create_dir_all(path).expect("fixture dir");
        }
        let shim_log = dir.join("pj-shim.log");
        std::fs::write(&shim_log, b"").expect("empty log");
        let real_pj = env!("CARGO_BIN_EXE_pj");
        let shim = SHIM_TEMPLATE.replace("__REAL_PJ__", &shell_quote_path(Path::new(real_pj)));
        write_executable(&shim_dir.join("pj"), &shim);
        if fake_grep {
            write_executable(&shim_dir.join("grep"), "#!/bin/sh\necho FAKE_GREP\n");
        }
        let input = dir.join("input.txt");
        std::fs::write(&input, b"foo line\nbar line\n").expect("input");
        let quote_input = dir.join("quote'file name.txt");
        std::fs::write(&quote_input, b"foo line\nbar line\n").expect("quote input");
        let binary = dir.join("binary.dat");
        std::fs::write(&binary, b"1 2\n3\0 99\n4\n").expect("binary input");
        let big = dir.join("big.txt");
        let mut big_bytes = b"HEAD_MARKER\n".to_vec();
        for _ in 0..50_000 {
            big_bytes.extend_from_slice(b"row line\n");
        }
        std::fs::write(&big, &big_bytes).expect("big input");
        let base_path = std::env::var("PATH").unwrap_or_default();
        let path_env = format!("{}:{base_path}", shim_dir.display());
        let rc_path = home.join(".bashrc");
        Self {
            dir,
            home,
            config_home,
            data_home,
            cache_home,
            shim_log,
            shim_dir,
            cache_dir,
            input,
            quote_input,
            binary,
            big,
            rc_path,
            path_env,
        }
    }

    fn clear_log(&self) {
        std::fs::write(&self.shim_log, b"").expect("clear log");
    }

    fn calls(&self) -> Vec<Vec<String>> {
        let data = std::fs::read(&self.shim_log).unwrap_or_default();
        parse_pj_calls(&data)
    }

    fn write_rc(&mut self, kind: ShellKind) {
        match kind {
            ShellKind::Zsh => {
                let rc = self.home.join(".zshrc");
                std::fs::write(
                    &rc,
                    "HISTFILE=$HOME/.hist\nHISTSIZE=100\nSAVEHIST=100\n\
                     _pj_test_seq=0\n\
                     precmd() {\n  _pj_test_seq=$((_pj_test_seq + 1))\n  PROMPT=\"PJPROMPT${_pj_test_seq}> \"\n}\n\
                     eval \"$(pj init zsh)\"\n",
                )
                .expect("write zshrc");
            }
            ShellKind::Bash => {
                std::fs::write(
                    &self.rc_path,
                    "_pj_test_seq=0\n\
                     _pj_test_prompt() {\n  _pj_test_seq=$((_pj_test_seq + 1))\n  PS1=\"PJPROMPT${_pj_test_seq}> \"\n}\n\
                     PROMPT_COMMAND=_pj_test_prompt\n\
                     HISTFILE=$HOME/.hist\nHISTSIZE=100\nHISTFILESIZE=100\n\
                     eval \"$(pj init bash)\"\n",
                )
                .expect("write bashrc");
            }
            ShellKind::Fish => {
                let fish_dir = self.config_home.join("fish");
                std::fs::create_dir_all(&fish_dir).expect("fish dir");
                std::fs::write(
                    fish_dir.join("config.fish"),
                    "function fish_greeting; end\n\
                     set -g _pj_test_seq 0\n\
                     function _pj_test_postexec --on-event fish_postexec\n    set -g _pj_test_seq (math $_pj_test_seq + 1)\nend\n\
                     function fish_prompt\n    echo -n \"PJPROMPT$_pj_test_seq> \"\nend\n\
                     functions -e grep\n\
                     pj init fish | source\n",
                )
                .expect("write config.fish");
            }
        }
    }

    fn envs(&self, kind: ShellKind) -> Vec<(String, String)> {
        let term = if kind == ShellKind::Fish {
            "dumb"
        } else {
            "xterm-256color"
        };
        let pairs = [
            ("HOME", self.home.display().to_string()),
            ("XDG_CONFIG_HOME", self.config_home.display().to_string()),
            ("XDG_DATA_HOME", self.data_home.display().to_string()),
            ("XDG_CACHE_HOME", self.cache_home.display().to_string()),
            ("ZDOTDIR", self.home.display().to_string()),
            ("TERM", term.to_owned()),
            ("PATH", self.path_env.clone()),
            ("LC_ALL", "C".to_owned()),
            ("PIPEJOIN_CACHE_DIR", self.cache_dir.display().to_string()),
            ("PJ_SHIM_LOG", self.shim_log.display().to_string()),
        ];
        pairs
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect()
    }

    fn history_path(&self, kind: ShellKind) -> PathBuf {
        match kind {
            ShellKind::Zsh | ShellKind::Bash => self.home.join(".hist"),
            ShellKind::Fish => self.data_home.join("fish").join("fish_history"),
        }
    }

    fn history_text(&self, kind: ShellKind) -> String {
        let bytes = std::fs::read(self.history_path(kind)).expect("history file");
        let decoded = match kind {
            ShellKind::Zsh => decode_zsh_meta(&bytes),
            ShellKind::Fish => decode_fish_history(&bytes),
            ShellKind::Bash => bytes,
        };
        String::from_utf8(decoded).expect("utf8 history")
    }
}

fn decode_fish_history(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut index = 0;
    while index < data.len() {
        if data[index] == b'\\' && index + 1 < data.len() {
            match data[index + 1] {
                b'\\' => out.push(b'\\'),
                b'n' => out.push(b'\n'),
                other => {
                    out.push(b'\\');
                    out.push(other);
                }
            }
            index += 2;
        } else {
            out.push(data[index]);
            index += 1;
        }
    }
    out
}

fn decode_zsh_meta(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut index = 0;
    while index < data.len() {
        if data[index] == 0x83 && index + 1 < data.len() {
            out.push(data[index + 1] ^ 0x20);
            index += 2;
        } else {
            out.push(data[index]);
            index += 1;
        }
    }
    out
}

fn parse_number(data: &[u8], start: usize, delim: u8) -> Option<(usize, usize)> {
    let rel = data.get(start..)?.iter().position(|&byte| byte == delim)?;
    let text = std::str::from_utf8(&data[start..start + rel]).ok()?;
    let value = text.parse::<usize>().ok()?;
    Some((value, start + rel + 1))
}

fn parse_pj_calls(data: &[u8]) -> Vec<Vec<String>> {
    let mut calls = Vec::new();
    let mut pos = 0;
    while pos < data.len() {
        let (count, next) = parse_number(data, pos, b'\n').expect("argc");
        pos = next;
        let mut args = Vec::new();
        for _ in 0..count {
            let (len, next) = parse_number(data, pos, b':').expect("arg length");
            pos = next;
            let end = pos + len;
            let arg = String::from_utf8_lossy(data.get(pos..end).expect("arg bytes")).into_owned();
            args.push(arg);
            pos = end;
            if data.get(pos) == Some(&b'\n') {
                pos += 1;
            }
        }
        calls.push(args);
    }
    calls
}

fn open_pty() -> (i32, File) {
    let _guard = PTY_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let master = unsafe { libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY) };
    assert!(master >= 0, "posix_openpt failed");
    if unsafe { libc::grantpt(master) } != 0 || unsafe { libc::unlockpt(master) } != 0 {
        let _ = unsafe { libc::close(master) };
        panic!("grantpt/unlockpt failed");
    }
    let name = unsafe { libc::ptsname(master) };
    assert!(!name.is_null(), "ptsname failed");
    let path = unsafe { std::ffi::CStr::from_ptr(name) }
        .to_string_lossy()
        .into_owned();
    let slave = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NOCTTY)
        .open(&path)
        .expect("open pty slave");
    let size = libc::winsize {
        ws_row: 24,
        ws_col: 80,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: `master` is a valid PTY master fd and `size` is a valid winsize pointer.
    unsafe {
        libc::ioctl(master, libc::TIOCSWINSZ, &size);
    }
    (master, slave)
}

struct PtySession {
    master: File,
    child: Child,
    output: Vec<u8>,
    seq: u32,
    exited: bool,
}

fn bytes_contain(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

impl PtySession {
    fn start(fixture: &mut HookFixture, spec: &ShellSpec) -> Self {
        fixture.write_rc(spec.kind);
        let (master_fd, slave) = open_pty();
        let envs = fixture.envs(spec.kind);
        let mut command = Command::new(&spec.path);
        command.env_clear();
        for (key, value) in &envs {
            command.env(key, value);
        }
        command.current_dir(&fixture.dir);
        let stdin = slave.try_clone().expect("clone slave");
        let stdout = slave.try_clone().expect("clone slave");
        let stderr = slave.try_clone().expect("clone slave");
        command
            .stdin(Stdio::from(stdin))
            .stdout(Stdio::from(stdout))
            .stderr(Stdio::from(stderr));
        match spec.kind {
            ShellKind::Zsh => {
                command.args(["-d", "-i"]);
            }
            ShellKind::Bash => {
                let rc = fixture.rc_path.to_str().expect("utf8 rc").to_owned();
                command.args(["--noprofile", "--rcfile", &rc, "-i"]);
            }
            ShellKind::Fish => {
                command.arg("-i");
            }
        }
        // SAFETY: the closure only calls async-signal-safe libc functions on the child fd 0.
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                #[cfg(target_os = "macos")]
                let request = libc::TIOCSCTTY.into();
                #[cfg(not(target_os = "macos"))]
                let request = libc::TIOCSCTTY;
                if libc::ioctl(0, request, 0) == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = command.spawn().expect("spawn shell");
        drop(slave);
        let master = unsafe { File::from_raw_fd(master_fd) };
        let seq = spec.kind.initial_seq();
        let mut session = Self {
            master,
            child,
            output: Vec::new(),
            seq,
            exited: false,
        };
        session.wait_for(&format!("PJPROMPT{seq}>"), PROMPT_TIMEOUT);
        fixture.clear_log();
        session
    }

    fn read_once(&mut self, timeout_ms: i32) {
        let fd = self.master.as_raw_fd();
        let mut pfd = libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        let ready = unsafe { libc::poll(&raw mut pfd, 1, timeout_ms) };
        if ready <= 0 {
            return;
        }
        let mut buf = [0_u8; 4096];
        let count = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) };
        if count > 0 {
            let len = usize::try_from(count).unwrap_or(0);
            self.output.extend_from_slice(&buf[..len]);
        }
    }

    fn wait_for(&mut self, needle: &str, timeout: Duration) {
        let deadline = Instant::now() + timeout;
        loop {
            if bytes_contain(&self.output, needle.as_bytes()) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for {needle:?}; output: {}",
                String::from_utf8_lossy(&self.output).escape_debug()
            );
            self.read_once(50);
        }
    }

    fn wait_after(&mut self, start: usize, needle: &str, timeout: Duration) {
        let deadline = Instant::now() + timeout;
        loop {
            if bytes_contain(&self.output[start..], needle.as_bytes()) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for {needle:?}; output: {}",
                String::from_utf8_lossy(&self.output[start..]).escape_debug()
            );
            self.read_once(50);
        }
    }

    fn write_input(&mut self, line: &str) {
        self.master.write_all(line.as_bytes()).expect("write line");
        self.master.write_all(b"\r").expect("write enter");
    }

    fn send(&mut self, line: &str, _kind: ShellKind) -> String {
        let start = self.output.len();
        let next = self.seq + 1;
        self.write_input(line);
        self.wait_after(start, &format!("PJPROMPT{next}>"), PROMPT_TIMEOUT);
        self.seq = next;
        String::from_utf8_lossy(&self.output[start..]).into_owned()
    }

    fn send_blank(&mut self, line: &str, kind: ShellKind) -> String {
        let start = self.output.len();
        let expected = if kind == ShellKind::Fish {
            self.seq
        } else {
            self.seq + 1
        };
        self.write_input(line);
        self.wait_after(start, &format!("PJPROMPT{expected}>"), PROMPT_TIMEOUT);
        self.seq = expected;
        String::from_utf8_lossy(&self.output[start..]).into_owned()
    }

    fn exit_shell(&mut self, timeout: Duration) -> ExitStatus {
        self.write_input("exit");
        let deadline = Instant::now() + timeout;
        loop {
            self.read_once(50);
            if let Some(status) = self.child.try_wait().expect("try_wait") {
                self.exited = true;
                return status;
            }
            assert!(
                Instant::now() < deadline,
                "shell did not exit; output: {}",
                String::from_utf8_lossy(&self.output).escape_debug()
            );
        }
    }
}

impl Drop for PtySession {
    fn drop(&mut self) {
        if !self.exited {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

fn start_shell(tag: &str, spec: &ShellSpec) -> (HookFixture, PtySession) {
    let mut fixture = HookFixture::new(tag);
    let session = PtySession::start(&mut fixture, spec);
    (fixture, session)
}

fn assert_text_contains(chunk: &str, needle: &str, label: &str) {
    assert!(
        chunk.contains(needle),
        "missing {needle:?} ({label}); chunk: {}",
        chunk.escape_debug()
    );
}

fn assert_text_lacks(chunk: &str, needle: &str, label: &str) {
    assert!(
        !chunk.contains(needle),
        "unexpected {needle:?} ({label}); chunk: {}",
        chunk.escape_debug()
    );
}

fn call_matches(call: &[String], expected: &[&str]) -> bool {
    call.len() == expected.len() && call.iter().zip(expected).all(|(arg, want)| arg == want)
}

fn assert_call_present(calls: &[Vec<String>], expected: &[&str], label: &str) {
    let found = calls.iter().any(|call| call_matches(call, expected));
    assert!(
        found,
        "missing call {expected:?} ({label}); calls: {calls:?}"
    );
}

fn assert_no_routed_call(calls: &[Vec<String>], label: &str) {
    let routed = calls
        .iter()
        .any(|call| call.first().map(String::as_str) == Some("--"));
    assert!(
        !routed,
        "unexpected routed call ({label}); calls: {calls:?}"
    );
}

fn assert_calls_empty(calls: &[Vec<String>], label: &str) {
    assert!(calls.is_empty(), "unexpected calls ({label}): {calls:?}");
}

fn eligible_pipeline(fixture: &HookFixture) -> String {
    format!("cat {} | grep foo", shell_quote_path(&fixture.input))
}

fn quote_pipeline(fixture: &HookFixture) -> String {
    format!("cat {} | grep foo", shell_quote_path(&fixture.quote_input))
}

fn host_output_env(line: &str, cwd: &Path, envs: &[(&str, &str)]) -> Output {
    let mut command = Command::new("/bin/sh");
    command.env_clear();
    command.arg("-c").arg(line).current_dir(cwd);
    command.env("PATH", std::env::var("PATH").unwrap_or_default());
    command.env("HOME", cwd);
    command.env("LC_ALL", "C");
    for (key, value) in envs {
        command.env(key, value);
    }
    command.output().expect("host sh")
}

fn host_stdout(line: &str, cwd: &Path) -> Vec<u8> {
    let output = host_output_env(line, cwd, &[]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "host status for {line:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

fn host_trimmed(line: &str, cwd: &Path) -> String {
    let output = host_output_env(line, cwd, &[]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "host status for {line:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout)
        .trim_end()
        .to_owned()
}

fn check_eligible_routed(fixture: &HookFixture, session: &mut PtySession, spec: &ShellSpec) {
    fixture.clear_log();
    let line = eligible_pipeline(fixture);
    let chunk = session.send(&line, spec.kind);
    assert_text_contains(&chunk, "foo line", "eligible routed output");
    assert_text_lacks(&chunk, "FAKE_GREP", "eligible routed ignores PATH grep");
    let calls = fixture.calls();
    assert_call_present(&calls, &["shell-eligible", "--", &line], "eligible probe");
    assert_call_present(&calls, &["--", &line], "routed execution argv");
    let host = host_stdout(&line, &fixture.dir);
    let expected = String::from_utf8_lossy(&host).trim_end().to_owned();
    assert_text_contains(&chunk, &expected, "host stdout parity");
    fixture.clear_log();
}

fn status_command(kind: ShellKind) -> &'static str {
    match kind {
        ShellKind::Fish => "echo status=$status",
        ShellKind::Zsh | ShellKind::Bash => "echo status=$?",
    }
}

fn check_status_propagation(fixture: &HookFixture, session: &mut PtySession, spec: &ShellSpec) {
    let line = format!("cat {} | grep nomatch", shell_quote_path(&fixture.input));
    session.send(&line, spec.kind);
    let calls = fixture.calls();
    assert_call_present(&calls, &["--", &line], "failing pipeline routed");
    fixture.clear_log();
    let chunk = session.send(status_command(spec.kind), spec.kind);
    assert_text_contains(&chunk, "status=1", "nonzero exit status propagated");
    let calls = fixture.calls();
    assert_no_routed_call(&calls, "status probe line");
    fixture.clear_log();
}

fn assert_probe_only(
    fixture: &HookFixture,
    session: &mut PtySession,
    spec: &ShellSpec,
    line: &str,
    expected: &str,
) {
    fixture.clear_log();
    let chunk = session.send(line, spec.kind);
    assert_text_contains(&chunk, expected, "shell-run line output");
    assert_text_lacks(&chunk, "pj: skipped fusion:", "ineligible line is silent");
    let calls = fixture.calls();
    assert_no_routed_call(&calls, line);
    assert_call_present(
        &calls,
        &["shell-eligible", "--", line],
        "probe for ineligible line",
    );
    fixture.clear_log();
}

fn check_ineligible_probe_only(fixture: &HookFixture, session: &mut PtySession, spec: &ShellSpec) {
    let one_stage = format!("cat {}", shell_quote_path(&fixture.input));
    assert_probe_only(fixture, session, spec, &one_stage, "bar line");
    assert_probe_only(
        fixture,
        session,
        spec,
        "printf 'plain-line\\n'",
        "plain-line",
    );
}

fn check_blank_and_whitespace(fixture: &HookFixture, session: &mut PtySession, spec: &ShellSpec) {
    fixture.clear_log();
    let blank = session.send_blank("", spec.kind);
    assert_text_lacks(&blank, "pj: skipped fusion:", "blank line is silent");
    assert_calls_empty(&fixture.calls(), "blank line");
    let spaces = session.send_blank("   ", spec.kind);
    assert_text_lacks(&spaces, "pj: skipped fusion:", "whitespace line is silent");
    assert_calls_empty(&fixture.calls(), "whitespace line");
}

fn routing_matrix(tag: &str, spec: &ShellSpec) {
    let (fixture, mut session) = start_shell(tag, spec);
    check_eligible_routed(&fixture, &mut session, spec);
    check_status_propagation(&fixture, &mut session, spec);
    check_ineligible_probe_only(&fixture, &mut session, spec);
    check_blank_and_whitespace(&fixture, &mut session, spec);
    let status = session.exit_shell(PROMPT_TIMEOUT);
    assert_eq!(status.code(), Some(0), "shell exit status");
    let _ = std::fs::remove_dir_all(&fixture.dir);
}

#[test]
fn zsh_hook_routing_matrix() {
    let Some(spec) = require_shell(ShellKind::Zsh) else {
        return;
    };
    routing_matrix("zsh-route", &spec);
}

#[test]
fn bash4_hook_routing_matrix() {
    let Some(spec) = require_shell(ShellKind::Bash) else {
        return;
    };
    routing_matrix("bash-route", &spec);
}

#[test]
fn fish_hook_routing_matrix() {
    let Some(spec) = require_shell(ShellKind::Fish) else {
        return;
    };
    routing_matrix("fish-route", &spec);
}

fn alias_define() -> &'static str {
    "alias grep='echo ALIAS_GREP'"
}

fn alias_remove(kind: ShellKind) -> &'static str {
    match kind {
        ShellKind::Fish => "functions -e grep",
        ShellKind::Zsh | ShellKind::Bash => "unalias grep",
    }
}

fn function_define(kind: ShellKind) -> &'static str {
    match kind {
        ShellKind::Fish => "function grep; echo FUNC_GREP; end",
        ShellKind::Zsh | ShellKind::Bash => "grep() { echo FUNC_GREP; }",
    }
}

fn function_remove(kind: ShellKind) -> &'static str {
    match kind {
        ShellKind::Fish => "functions -e grep",
        ShellKind::Zsh | ShellKind::Bash => "unset -f grep",
    }
}

fn check_alias_shadow(fixture: &HookFixture, session: &mut PtySession, spec: &ShellSpec) {
    session.send(alias_define(), spec.kind);
    fixture.clear_log();
    let line = eligible_pipeline(fixture);
    let chunk = session.send(&line, spec.kind);
    assert_text_contains(&chunk, "ALIAS_GREP", "alias shadow output");
    assert_text_lacks(&chunk, "foo line", "alias shadow not routed to pj");
    let expected = alias_skip_reason(spec.kind, "echo ALIAS_GREP");
    assert_single_skip_reason(&chunk, expected, "alias shadow");
    let calls = fixture.calls();
    assert_no_routed_call(&calls, "alias shadow");
    assert_call_present(&calls, &["shell-eligible", "--", &line], "alias probe");
    fixture.clear_log();
    session.send(alias_remove(spec.kind), spec.kind);
    fixture.clear_log();
}

fn check_function_shadow(fixture: &HookFixture, session: &mut PtySession, spec: &ShellSpec) {
    session.send(function_define(spec.kind), spec.kind);
    fixture.clear_log();
    let line = eligible_pipeline(fixture);
    let chunk = session.send(&line, spec.kind);
    assert_text_contains(&chunk, "FUNC_GREP", "function shadow output");
    assert_text_lacks(&chunk, "foo line", "function shadow not routed to pj");
    assert_single_skip_reason(&chunk, FUNCTION_SKIP_REASON, "function shadow");
    let calls = fixture.calls();
    assert_no_routed_call(&calls, "function shadow");
    assert_call_present(&calls, &["shell-eligible", "--", &line], "function probe");
    fixture.clear_log();
    session.send(function_remove(spec.kind), spec.kind);
    fixture.clear_log();
}

fn pipefail_commands(kind: ShellKind) -> (&'static str, &'static str) {
    match kind {
        ShellKind::Zsh => ("setopt pipefail", "unsetopt pipefail"),
        ShellKind::Bash => ("set -o pipefail", "set +o pipefail"),
        ShellKind::Fish => ("", ""),
    }
}

fn check_pipefail_passthrough(fixture: &HookFixture, session: &mut PtySession, spec: &ShellSpec) {
    let (enable, disable) = pipefail_commands(spec.kind);
    session.send(enable, spec.kind);
    fixture.clear_log();
    let line = eligible_pipeline(fixture);
    let chunk = session.send(&line, spec.kind);
    assert_text_contains(&chunk, "FAKE_GREP", "pipefail passes through to shell PATH");
    assert_calls_empty(&fixture.calls(), "pipefail skips probe");
    session.send(disable, spec.kind);
    fixture.clear_log();
}

fn set_disable_command(kind: ShellKind) -> &'static str {
    match kind {
        ShellKind::Fish => "set -gx PJ_DISABLE 1",
        ShellKind::Zsh | ShellKind::Bash => "PJ_DISABLE=1",
    }
}

fn clear_disable_command(kind: ShellKind) -> &'static str {
    match kind {
        ShellKind::Fish => "set -e PJ_DISABLE",
        ShellKind::Zsh | ShellKind::Bash => "PJ_DISABLE=",
    }
}

fn check_pj_disable_passthrough(fixture: &HookFixture, session: &mut PtySession, spec: &ShellSpec) {
    session.send(set_disable_command(spec.kind), spec.kind);
    fixture.clear_log();
    let line = eligible_pipeline(fixture);
    let chunk = session.send(&line, spec.kind);
    assert_text_contains(
        &chunk,
        "FAKE_GREP",
        "PJ_DISABLE passes through to shell PATH",
    );
    assert_calls_empty(&fixture.calls(), "PJ_DISABLE skips probe");
    session.send(clear_disable_command(spec.kind), spec.kind);
    fixture.clear_log();

    session.send(set_disable_zero_command(spec.kind), spec.kind);
    fixture.clear_log();
    let chunk = session.send(&line, spec.kind);
    assert_text_contains(&chunk, "foo line", "PJ_DISABLE=0 still routes through pj");
    assert_text_lacks(&chunk, "FAKE_GREP", "PJ_DISABLE=0 ignores PATH grep");
    let calls = fixture.calls();
    assert_call_present(&calls, &["--", &line], "PJ_DISABLE=0 routed execution");
    session.send(clear_disable_command(spec.kind), spec.kind);
    fixture.clear_log();
}

fn set_disable_zero_command(kind: ShellKind) -> &'static str {
    match kind {
        ShellKind::Fish => "set -gx PJ_DISABLE 0",
        ShellKind::Zsh | ShellKind::Bash => "PJ_DISABLE=0",
    }
}

fn set_var_command(kind: ShellKind) -> &'static str {
    match kind {
        ShellKind::Fish => "set -g PJ_KEEP keep",
        ShellKind::Zsh | ShellKind::Bash => "PJ_KEEP=keep",
    }
}

fn define_keeper_command(kind: ShellKind) -> &'static str {
    match kind {
        ShellKind::Fish => "function pj_keep_fn; echo KEEP_FN; end",
        ShellKind::Zsh | ShellKind::Bash => "pj_keep_fn() { echo KEEP_FN; }",
    }
}

fn check_shell_state_preserved(fixture: &HookFixture, session: &mut PtySession, spec: &ShellSpec) {
    session.send(set_var_command(spec.kind), spec.kind);
    session.send(define_keeper_command(spec.kind), spec.kind);
    if spec.kind != ShellKind::Fish {
        session.send("set -o noclobber", spec.kind);
    }
    fixture.clear_log();
    let line = eligible_pipeline(fixture);
    let chunk = session.send(&line, spec.kind);
    assert_text_contains(&chunk, "foo line", "state-test routed output");
    let calls = fixture.calls();
    assert_call_present(&calls, &["--", &line], "state-test routed call");
    fixture.clear_log();
    let passthrough = session.send("printf 'state-plain\\n'", spec.kind);
    assert_text_contains(&passthrough, "state-plain", "state-test passthrough output");
    let calls = fixture.calls();
    assert_no_routed_call(&calls, "state-test passthrough");
    fixture.clear_log();
    let var_chunk = session.send("echo VAR=$PJ_KEEP", spec.kind);
    assert_text_contains(&var_chunk, "VAR=keep", "variable preserved");
    let fn_chunk = session.send("pj_keep_fn", spec.kind);
    assert_text_contains(&fn_chunk, "KEEP_FN", "function preserved");
    if spec.kind != ShellKind::Fish {
        let option_line =
            "if [[ -o noclobber ]]; then echo NOCLOBBER_ON; else echo NOCLOBBER_OFF; fi";
        let opt_chunk = session.send(option_line, spec.kind);
        assert_text_contains(&opt_chunk, "NOCLOBBER_ON", "option preserved");
        session.send("set +o noclobber", spec.kind);
    }
}

fn shadow_guard_state_matrix(tag: &str, spec: &ShellSpec) {
    let (fixture, mut session) = start_shell(tag, spec);
    check_alias_shadow(&fixture, &mut session, spec);
    check_function_shadow(&fixture, &mut session, spec);
    if spec.kind != ShellKind::Fish {
        check_pipefail_passthrough(&fixture, &mut session, spec);
    }
    check_pj_disable_passthrough(&fixture, &mut session, spec);
    check_shell_state_preserved(&fixture, &mut session, spec);
    let status = session.exit_shell(PROMPT_TIMEOUT);
    assert_eq!(status.code(), Some(0), "shell exit status");
    let _ = std::fs::remove_dir_all(&fixture.dir);
}

#[test]
fn zsh_hook_shadow_guard_state_matrix() {
    let Some(spec) = require_shell(ShellKind::Zsh) else {
        return;
    };
    shadow_guard_state_matrix("zsh-shadow", &spec);
}

#[test]
fn bash4_hook_shadow_guard_state_matrix() {
    let Some(spec) = require_shell(ShellKind::Bash) else {
        return;
    };
    shadow_guard_state_matrix("bash-shadow", &spec);
}

#[test]
fn fish_hook_shadow_guard_state_matrix() {
    let Some(spec) = require_shell(ShellKind::Fish) else {
        return;
    };
    shadow_guard_state_matrix("fish-shadow", &spec);
}

fn quote_history_matrix(tag: &str, spec: &ShellSpec) {
    let (fixture, mut session) = start_shell(tag, spec);
    let raw = quote_pipeline(&fixture);
    let chunk = session.send(&raw, spec.kind);
    assert_text_contains(&chunk, "foo line", "quoted+unicode pipeline output");
    let calls = fixture.calls();
    assert_call_present(&calls, &["--", &raw], "exact raw argv with quotes/unicode");
    let host = host_stdout(&raw, &fixture.dir);
    let expected = String::from_utf8_lossy(&host).trim_end().to_owned();
    assert_text_contains(&chunk, &expected, "quoted pipeline host parity");
    fixture.clear_log();
    let plain = "printf 'hist-plain\\n'";
    let chunk = session.send(plain, spec.kind);
    assert_text_contains(&chunk, "hist-plain", "history helper output");
    let status = session.exit_shell(PROMPT_TIMEOUT);
    assert_eq!(status.code(), Some(0), "shell exit status");
    let history = fixture.history_text(spec.kind);
    assert_text_contains(&history, &raw, "typed quoted line in history");
    assert_text_contains(&history, plain, "typed plain line in history");
    assert_text_lacks(&history, "pj --", "no synthetic pj history entry");
    let _ = std::fs::remove_dir_all(&fixture.dir);
}

#[test]
fn zsh_hook_quote_history_matrix() {
    let Some(spec) = require_shell(ShellKind::Zsh) else {
        return;
    };
    quote_history_matrix("zsh-history", &spec);
}

#[test]
fn bash4_hook_quote_history_matrix() {
    let Some(spec) = require_shell(ShellKind::Bash) else {
        return;
    };
    quote_history_matrix("bash-history", &spec);
}

#[test]
fn fish_hook_quote_history_matrix() {
    let Some(spec) = require_shell(ShellKind::Fish) else {
        return;
    };
    quote_history_matrix("fish-history", &spec);
}

fn check_fallback_and_multistage(
    fixture: &HookFixture,
    session: &mut PtySession,
    spec: &ShellSpec,
) {
    fixture.clear_log();
    let fallback = format!(
        "cat {} | awk '{{s += $1}} END {{print s}}'",
        shell_quote_path(&fixture.binary)
    );
    let chunk = session.send(&fallback, spec.kind);
    let expected = host_trimmed(&fallback, &fixture.dir);
    assert_text_contains(&chunk, &expected, "profile-fallback awk sum host parity");
    let calls = fixture.calls();
    assert_call_present(
        &calls,
        &["--", &fallback],
        "fallback pipeline routed through pj",
    );
    fixture.clear_log();
    let multi = format!(
        "cat {} | grep foo | wc -l",
        shell_quote_path(&fixture.input)
    );
    let chunk = session.send(&multi, spec.kind);
    let expected = host_trimmed(&multi, &fixture.dir);
    assert_text_contains(&chunk, &expected, "multi-stage host parity");
    let calls = fixture.calls();
    assert_call_present(&calls, &["--", &multi], "multi-stage routed through pj");
    fixture.clear_log();
    let early = format!("cat {} | head -n 1", shell_quote_path(&fixture.big));
    let chunk = session.send(&early, spec.kind);
    assert_text_contains(&chunk, "HEAD_MARKER", "early head stop output");
    let calls = fixture.calls();
    assert_call_present(&calls, &["--", &early], "early head pipeline routed");
    fixture.clear_log();
}

fn check_downstream_status(fixture: &HookFixture, session: &mut PtySession, spec: &ShellSpec) {
    fixture.clear_log();
    let line = format!(
        "cat {} | grep nomatch | wc -l",
        shell_quote_path(&fixture.input)
    );
    let chunk = session.send(&line, spec.kind);
    let expected = host_trimmed(&line, &fixture.dir);
    assert_text_contains(&chunk, &expected, "downstream status pipeline output");
    let calls = fixture.calls();
    assert_call_present(&calls, &["--", &line], "downstream pipeline routed");
    fixture.clear_log();
    let status_chunk = session.send(status_command(spec.kind), spec.kind);
    assert_text_contains(&status_chunk, "status=0", "downstream success status");
    fixture.clear_log();
}

fn locale_setup_line(kind: ShellKind, case: &str) -> &'static str {
    match (kind, case) {
        (ShellKind::Fish, "lc_all") => "set -gx LC_ALL C.UTF-8",
        (ShellKind::Fish, _) => "set -e LC_ALL; set -gx LANG en_US.UTF-8",
        (_, "lc_all") => "export LC_ALL=C.UTF-8",
        (_, _) => "unset LC_ALL; export LANG=en_US.UTF-8",
    }
}

fn locale_restore_line(kind: ShellKind) -> &'static str {
    match kind {
        ShellKind::Fish => "set -gx LC_ALL C; set -e LANG",
        ShellKind::Zsh | ShellKind::Bash => "export LC_ALL=C; unset LANG",
    }
}

fn check_non_c_locale_case(
    fixture: &HookFixture,
    session: &mut PtySession,
    spec: &ShellSpec,
    setup: &str,
    host_envs: &[(&str, &str)],
) {
    session.send(setup, spec.kind);
    fixture.clear_log();
    let line = eligible_pipeline(fixture);
    let chunk = session.send(&line, spec.kind);
    assert_text_contains(&chunk, "FAKE_GREP", "non-C locale delegates to host sh");
    let calls = fixture.calls();
    assert_call_present(&calls, &["--", &line], "non-C locale still routed to pj");
    let output = host_output_env(&line, &fixture.dir, host_envs);
    assert_eq!(output.status.code(), Some(0), "non-C host status");
    let expected = String::from_utf8_lossy(&output.stdout)
        .trim_end()
        .to_owned();
    assert_text_contains(&chunk, &expected, "non-C locale host parity");
    fixture.clear_log();
    session.send(locale_restore_line(spec.kind), spec.kind);
    fixture.clear_log();
}

fn check_non_c_locale_delegation(
    fixture: &HookFixture,
    session: &mut PtySession,
    spec: &ShellSpec,
) {
    let path = fixture.path_env.as_str();
    let lc_envs = [("LC_ALL", "C.UTF-8"), ("PATH", path)];
    check_non_c_locale_case(
        fixture,
        session,
        spec,
        locale_setup_line(spec.kind, "lc_all"),
        &lc_envs,
    );
    let lang_envs = [("LC_ALL", ""), ("LANG", "en_US.UTF-8"), ("PATH", path)];
    check_non_c_locale_case(
        fixture,
        session,
        spec,
        locale_setup_line(spec.kind, "lang"),
        &lang_envs,
    );
}

fn safety_matrix(tag: &str, spec: &ShellSpec) {
    let (fixture, mut session) = start_shell(tag, spec);
    check_fallback_and_multistage(&fixture, &mut session, spec);
    check_downstream_status(&fixture, &mut session, spec);
    check_non_c_locale_delegation(&fixture, &mut session, spec);
    let status = session.exit_shell(PROMPT_TIMEOUT);
    assert_eq!(status.code(), Some(0), "shell exit status");
    let _ = std::fs::remove_dir_all(&fixture.dir);
}

#[test]
fn zsh_hook_safety_matrix() {
    let Some(spec) = require_shell(ShellKind::Zsh) else {
        return;
    };
    safety_matrix("zsh-safety", &spec);
}

#[test]
fn bash4_hook_safety_matrix() {
    let Some(spec) = require_shell(ShellKind::Bash) else {
        return;
    };
    safety_matrix("bash-safety", &spec);
}

#[test]
fn fish_hook_safety_matrix() {
    let Some(spec) = require_shell(ShellKind::Fish) else {
        return;
    };
    safety_matrix("fish-safety", &spec);
}

const ALIAS_SKIP_REASON: &str = "pj: skipped fusion: grep is an alias; run `type grep`";
const FUNCTION_SKIP_REASON: &str = "pj: skipped fusion: grep is a function; run `type grep`";
const COLOR_MARKER: &str = "\u{1b}[01;31m";
const UNSAFE_ALIASES: [&str; 8] = [
    "grep --color=always",
    "grep --colour=always",
    "grep --color",
    "grep --color=auto ",
    "grep --color=auto -i",
    "grep --color=auto >/dev/null",
    "mygrep --color=auto",
    "grep --color=auto; echo CHAINED",
];

fn alias_skip_reason(kind: ShellKind, value: &str) -> &'static str {
    if kind == ShellKind::Fish && !value.starts_with("grep ") {
        FUNCTION_SKIP_REASON
    } else {
        ALIAS_SKIP_REASON
    }
}

fn assert_single_skip_reason(chunk: &str, expected: &str, label: &str) {
    let count = chunk.matches("pj: skipped fusion:").count();
    assert_eq!(
        count,
        1,
        "expected exactly one skip reason ({label}); chunk: {}",
        chunk.escape_debug()
    );
    assert_text_contains(chunk, expected, label);
}

fn assert_no_skip_reason(chunk: &str, label: &str) {
    assert_text_lacks(chunk, "pj: skipped fusion:", label);
}

fn start_real_grep_shell(tag: &str, spec: &ShellSpec) -> (HookFixture, PtySession) {
    let mut fixture = HookFixture::new_with_real_grep(tag);
    let session = PtySession::start(&mut fixture, spec);
    (fixture, session)
}

fn alias_set_line(value: &str) -> String {
    format!("alias grep={}", pipejoin_cli::shell_single_quote(value))
}

fn non_final_pipeline(fixture: &HookFixture) -> String {
    format!(
        "cat {} | grep foo | tr a-z A-Z",
        shell_quote_path(&fixture.input)
    )
}

fn restrict_path_command(kind: ShellKind, shim_dir: &Path) -> String {
    let quoted = shell_quote_path(shim_dir);
    match kind {
        ShellKind::Fish => format!("set -gx PATH {quoted}"),
        ShellKind::Zsh | ShellKind::Bash => format!("PATH={quoted}"),
    }
}

fn check_safe_alias_nonfinal(
    fixture: &HookFixture,
    session: &mut PtySession,
    spec: &ShellSpec,
    alias_value: &str,
) {
    session.send(&alias_set_line(alias_value), spec.kind);
    fixture.clear_log();
    let line = non_final_pipeline(fixture);
    let chunk = session.send(&line, spec.kind);
    assert_call_present(
        &fixture.calls(),
        &["--", &line],
        "safe alias non-final routed",
    );
    assert_no_skip_reason(&chunk, "safe alias non-final");
    assert_text_lacks(&chunk, COLOR_MARKER, "safe alias non-final has no color");
    assert_text_contains(&chunk, "FOO LINE", "safe alias non-final output");
    let host = host_stdout(&line, &fixture.dir);
    let expected = String::from_utf8_lossy(&host).trim_end().to_owned();
    assert_text_contains(&chunk, &expected, "safe alias non-final byte parity");
    fixture.clear_log();
}

fn check_final_auto_alias_skips(
    fixture: &HookFixture,
    session: &mut PtySession,
    spec: &ShellSpec,
    alias_value: &str,
) {
    session.send(&alias_set_line(alias_value), spec.kind);
    fixture.clear_log();
    let line = eligible_pipeline(fixture);
    let chunk = session.send(&line, spec.kind);
    let calls = fixture.calls();
    assert_no_routed_call(&calls, "final auto alias skipped");
    assert_call_present(&calls, &["shell-eligible", "--", &line], "final auto probe");
    assert_single_skip_reason(&chunk, ALIAS_SKIP_REASON, "final auto alias");
    if spec.kind == ShellKind::Fish {
        assert_text_contains(&chunk, "foo line", "real grep final auto output");
    } else {
        assert_text_contains(&chunk, COLOR_MARKER, "real grep final auto color output");
    }
    fixture.clear_log();
}

fn check_final_never_alias_fuses(
    fixture: &HookFixture,
    session: &mut PtySession,
    spec: &ShellSpec,
    alias_value: &str,
) {
    session.send(&alias_set_line(alias_value), spec.kind);
    fixture.clear_log();
    let line = eligible_pipeline(fixture);
    let chunk = session.send(&line, spec.kind);
    assert_call_present(&fixture.calls(), &["--", &line], "final never alias routed");
    assert_no_skip_reason(&chunk, "final never alias");
    assert_text_lacks(&chunk, COLOR_MARKER, "final never alias has no color");
    let host = host_stdout(&line, &fixture.dir);
    let expected = String::from_utf8_lossy(&host).trim_end().to_owned();
    assert_text_contains(&chunk, &expected, "final never alias byte parity");
    fixture.clear_log();
}

fn check_unsafe_alias_skips(
    fixture: &HookFixture,
    session: &mut PtySession,
    spec: &ShellSpec,
    alias_value: &str,
) {
    session.send(&alias_set_line(alias_value), spec.kind);
    fixture.clear_log();
    let line = eligible_pipeline(fixture);
    let chunk = session.send(&line, spec.kind);
    let calls = fixture.calls();
    assert_no_routed_call(&calls, "unsafe alias skipped");
    assert_call_present(
        &calls,
        &["shell-eligible", "--", &line],
        "unsafe alias probe",
    );
    let expected = alias_skip_reason(spec.kind, alias_value);
    assert_single_skip_reason(&chunk, expected, "unsafe alias");
    if alias_value.contains("=always") {
        assert_text_contains(&chunk, COLOR_MARKER, "real grep always color output");
    }
    fixture.clear_log();
}

fn check_alias_and_function_shadow(
    fixture: &HookFixture,
    session: &mut PtySession,
    spec: &ShellSpec,
) {
    session.send(alias_remove(spec.kind), spec.kind);
    session.send(function_define(spec.kind), spec.kind);
    session.send(&alias_set_line("grep --color=auto"), spec.kind);
    fixture.clear_log();
    let line = non_final_pipeline(fixture);
    let chunk = session.send(&line, spec.kind);
    let calls = fixture.calls();
    assert_no_routed_call(&calls, "alias plus function skipped");
    assert_call_present(
        &calls,
        &["shell-eligible", "--", &line],
        "alias plus function probe",
    );
    assert_single_skip_reason(&chunk, FUNCTION_SKIP_REASON, "alias plus function");
    assert_text_contains(&chunk, "FUNC_GREP", "alias plus function host output");
    fixture.clear_log();
    session.send(alias_remove(spec.kind), spec.kind);
    session.send(function_remove(spec.kind), spec.kind);
    fixture.clear_log();
}

fn check_fish_forged_description(
    fixture: &HookFixture,
    session: &mut PtySession,
    spec: &ShellSpec,
) {
    let forged =
        "function grep --description 'alias grep=grep --color=auto'; echo FORGED_GREP; end";
    session.send(forged, spec.kind);
    fixture.clear_log();
    let line = eligible_pipeline(fixture);
    let chunk = session.send(&line, spec.kind);
    assert_no_routed_call(&fixture.calls(), "fish forged description skipped");
    assert_single_skip_reason(&chunk, FUNCTION_SKIP_REASON, "fish forged description");
    assert_text_contains(&chunk, "FORGED_GREP", "fish forged function host output");
    fixture.clear_log();
    session.send("functions -e grep", spec.kind);
    fixture.clear_log();
}

fn check_builtin_classification(fixture: &HookFixture, session: &mut PtySession, spec: &ShellSpec) {
    fixture.clear_log();
    let chunk = session.send("_pj_classify_command echo 1", spec.kind);
    assert_text_contains(
        &chunk,
        "pj: skipped fusion: echo is a builtin; run `type echo`",
        "builtin classification",
    );
    if spec.kind != ShellKind::Fish {
        let keyword = session.send("_pj_classify_command if 1", spec.kind);
        assert_text_contains(
            &keyword,
            "pj: skipped fusion: if is a shell keyword; run `type if`",
            "keyword classification",
        );
    }
    fixture.clear_log();
}

fn check_missing_command(fixture: &HookFixture, session: &mut PtySession, spec: &ShellSpec) {
    session.send(
        &restrict_path_command(spec.kind, &fixture.shim_dir),
        spec.kind,
    );
    fixture.clear_log();
    let line = eligible_pipeline(fixture);
    let chunk = session.send(&line, spec.kind);
    let calls = fixture.calls();
    assert_no_routed_call(&calls, "missing command skipped");
    assert_call_present(&calls, &["shell-eligible", "--", &line], "missing probe");
    assert_single_skip_reason(
        &chunk,
        "pj: skipped fusion: cat is missing; run `type cat`",
        "missing command",
    );
    fixture.clear_log();
}

fn alias_allowlist_matrix(tag: &str, spec: &ShellSpec) {
    let (fixture, mut session) = start_real_grep_shell(tag, spec);
    for value in ["grep --color=auto", "grep --colour=auto"] {
        check_safe_alias_nonfinal(&fixture, &mut session, spec, value);
        check_final_auto_alias_skips(&fixture, &mut session, spec, value);
    }
    for value in ["grep --color=never", "grep --colour=never"] {
        check_final_never_alias_fuses(&fixture, &mut session, spec, value);
    }
    for value in UNSAFE_ALIASES {
        check_unsafe_alias_skips(&fixture, &mut session, spec, value);
    }
    if spec.kind == ShellKind::Fish {
        check_fish_forged_description(&fixture, &mut session, spec);
    } else {
        check_alias_and_function_shadow(&fixture, &mut session, spec);
    }
    check_builtin_classification(&fixture, &mut session, spec);
    check_missing_command(&fixture, &mut session, spec);
    session.send("true", spec.kind);
    let status = session.exit_shell(PROMPT_TIMEOUT);
    assert_eq!(status.code(), Some(0), "shell exit status");
    let _ = std::fs::remove_dir_all(&fixture.dir);
}

#[test]
fn zsh_hook_alias_allowlist_matrix() {
    let Some(spec) = require_shell(ShellKind::Zsh) else {
        return;
    };
    alias_allowlist_matrix("zsh-alias", &spec);
}

#[test]
fn bash4_hook_alias_allowlist_matrix() {
    let Some(spec) = require_shell(ShellKind::Bash) else {
        return;
    };
    alias_allowlist_matrix("bash-alias", &spec);
}

#[test]
fn fish_hook_alias_allowlist_matrix() {
    let Some(spec) = require_shell(ShellKind::Fish) else {
        return;
    };
    alias_allowlist_matrix("fish-alias", &spec);
}

#[cfg(target_os = "macos")]
#[test]
fn old_bash_reports_one_diagnostic_and_does_not_bind() {
    let path = find_old_bash().expect("macOS /bin/bash 3.2 must exist for the old-bash hook test");
    let spec = ShellSpec {
        kind: ShellKind::Bash,
        path,
    };
    let (fixture, mut session) = start_shell("bash32", &spec);
    let startup = String::from_utf8_lossy(&session.output).into_owned();
    let diagnostics = startup.matches(DIAGNOSTIC).count();
    assert_eq!(diagnostics, 1, "expected one startup diagnostic: {startup}");
    fixture.clear_log();
    let chunk = session.send("echo hi", spec.kind);
    assert_text_contains(&chunk, "hi", "old bash runs commands normally");
    assert_calls_empty(&fixture.calls(), "old bash does not probe");
    let line = eligible_pipeline(&fixture);
    let chunk = session.send(&line, spec.kind);
    assert_text_contains(&chunk, "FAKE_GREP", "old bash runs shell pipeline");
    assert_text_lacks(&chunk, "foo line", "old bash does not route to pj");
    assert_calls_empty(&fixture.calls(), "old bash does not bind hooks");
    let status = session.exit_shell(PROMPT_TIMEOUT);
    assert_eq!(status.code(), Some(0), "old bash exit status");
    let total = String::from_utf8_lossy(&session.output)
        .matches(DIAGNOSTIC)
        .count();
    assert_eq!(total, 1, "diagnostic printed once per startup");
    let _ = std::fs::remove_dir_all(&fixture.dir);
}
