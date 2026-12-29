//! Argument parsing for the `pj` command line.

use std::ffi::{OsStr, OsString};
use std::io::Write as _;
use std::process::Command;

use pipejoin_ir::{PlanItem, Source};
use pipejoin_runtime::{
    Input, OutputWriter, ProcessStdout, RuntimeError, SIGPIPE_EXIT_STATUS, StageDiagnostic,
    execute_hybrid, execute_planned, jit_sum_available, standard_stdio_state,
};

const NON_C_LOCALE_DETAIL: &str = "non-C locale; hint: export LC_ALL=C to fuse";

/// Maximum worker count accepted by `--jobs`.
pub const MAX_JOBS: u16 = 256;
/// Default worker count cap.
pub const DEFAULT_JOB_CAP: usize = 32;

/// Parsed command-line action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliAction {
    /// Run a pipeline.
    Run {
        /// Pipeline source string.
        pipeline: String,
        /// Explain only.
        explain: bool,
    },
    /// Report static shell eligibility for a pipeline.
    ShellEligible {
        /// Pipeline source string.
        pipeline: String,
    },
    /// Print an embedded interactive shell hook.
    Init {
        /// Shell name: `zsh`, `bash`, or `fish`.
        shell: String,
    },
    /// Print top-level help.
    Help,
    /// Print help for `pj init`.
    InitHelp,
    /// Print help for `pj shell-eligible`.
    ShellEligibleHelp,
    /// Print version.
    Version,
}

/// Validated CLI options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliOptions {
    /// Requested jobs (`None` means default policy).
    pub jobs: Option<u16>,
    /// Action to perform.
    pub action: CliAction,
}

/// CLI usage error (exit code 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliError {
    /// Missing pipeline argument.
    MissingPipeline,
    /// Unexpected extra argument.
    ExtraArg,
    /// Unknown option.
    UnknownOption(String),
    /// Invalid `--jobs` value.
    InvalidJobs(String),
    /// Pipeline is not valid UTF-8.
    NonUtf8Pipeline,
    /// Job count out of range.
    JobsOutOfRange,
    /// Missing shell argument for `pj init`.
    MissingShell,
    /// Unknown shell argument for `pj init`.
    UnknownShell(String),
}

impl std::fmt::Display for CliError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingPipeline => write!(f, "missing pipeline argument"),
            Self::ExtraArg => write!(f, "unexpected extra argument"),
            Self::UnknownOption(opt) => write!(f, "unknown option: {opt}"),
            Self::InvalidJobs(val) => write!(f, "invalid --jobs value: {val}"),
            Self::NonUtf8Pipeline => write!(f, "pipeline argument is not valid UTF-8"),
            Self::JobsOutOfRange => write!(f, "--jobs must be an integer in 1..={MAX_JOBS}"),
            Self::MissingShell => write!(f, "missing shell argument (expected zsh, bash, or fish)"),
            Self::UnknownShell(shell) => {
                write!(f, "unknown shell: {shell} (expected zsh, bash, or fish)")
            }
        }
    }
}

impl std::error::Error for CliError {}

const HELP: &str = concat!(
    "Usage: pj [--jobs N] [--explain] [--] '<pipeline>'\n",
    "       pj shell-eligible [--] '<pipeline>'\n",
    "       pj init zsh|bash|fish\n",
    "       pj-sh -c '<pipeline>'\n",
    "       pj-bash -c '<pipeline>'\n",
    "\n",
    "Options:\n",
    "  --jobs N        Worker count in 1..=256 (default: available parallelism, capped at 32)\n",
    "  --explain       Print the plan and exit 0 without executing\n",
    "  -h, --help      Print help and exit 0\n",
    "  -V, --version   Print version and exit 0\n",
    "\n",
    "Exit codes:\n",
    "  0  success\n",
    "  1  shell-eligible not eligible, runtime error, or pipeline failure\n",
    "  2  usage error\n",
    "  141 stdout broken pipe (EPIPE)\n",
    "  Running a pipeline returns the pipeline's last-stage exit status.\n",
    "  An empty or whitespace-only pipeline runs through the host shell and exits 0.\n",
);

const INIT_HELP: &str = concat!(
    "Usage: pj init zsh|bash|fish\n",
    "\n",
    "Print the interactive shell hook for zsh, bash (>= 4.0), or fish to stdout.\n",
    "Never edits rc files.\n",
    "\n",
    "Exit codes:\n",
    "  0  success\n",
    "  2  usage error\n",
    "  141 stdout broken pipe (EPIPE)\n",
);

const SHELL_ELIGIBLE_HELP: &str = concat!(
    "Usage: pj shell-eligible [--] '<pipeline>'\n",
    "\n",
    "Print one supported stage command name per line when the pipeline is statically\n",
    "eligible for shell interception; print nothing and exit 1 otherwise.\n",
    "Empty or whitespace-only pipelines print nothing and exit 1.\n",
    "\n",
    "Exit codes:\n",
    "  0  eligible\n",
    "  1  not eligible\n",
    "  2  usage error\n",
    "  141 stdout broken pipe (EPIPE)\n",
);

fn help_requested(args: &[OsString]) -> bool {
    let [arg] = args else {
        return false;
    };
    matches!(arg.to_str(), Some("--help" | "-h"))
}

fn invalid_jobs_text(value: &str) -> String {
    if value.is_empty() {
        return "empty".to_owned();
    }
    value.chars().take(32).collect()
}

fn parse_jobs(value: &OsStr) -> Result<u16, CliError> {
    let text = value
        .to_str()
        .ok_or_else(|| CliError::InvalidJobs("non-UTF-8".into()))?;
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(CliError::InvalidJobs(invalid_jobs_text(text)));
    }
    let parsed: u64 = text
        .parse()
        .map_err(|_| CliError::InvalidJobs(invalid_jobs_text(text)))?;
    if parsed == 0 || parsed > u64::from(MAX_JOBS) {
        return Err(CliError::JobsOutOfRange);
    }
    u16::try_from(parsed).map_err(|_| CliError::JobsOutOfRange)
}

fn parse_init(args: &[OsString]) -> Result<CliOptions, CliError> {
    if help_requested(args) {
        return Ok(CliOptions {
            jobs: None,
            action: CliAction::InitHelp,
        });
    }
    let Some(raw) = args.first() else {
        return Err(CliError::MissingShell);
    };
    if args.len() > 1 {
        return Err(CliError::ExtraArg);
    }
    let Some(shell) = raw.to_str() else {
        return Err(CliError::UnknownShell("<non-UTF-8>".to_owned()));
    };
    if crate::hooks::hook_script(shell).is_none() {
        return Err(CliError::UnknownShell(invalid_jobs_text(shell)));
    }
    Ok(CliOptions {
        jobs: None,
        action: CliAction::Init {
            shell: shell.to_owned(),
        },
    })
}

fn parse_shell_eligible(args: &[OsString]) -> Result<CliOptions, CliError> {
    if help_requested(args) {
        return Ok(CliOptions {
            jobs: None,
            action: CliAction::ShellEligibleHelp,
        });
    }
    let mut index = 0;
    if args.first().is_some_and(|arg| arg == "--") {
        index = 1;
    }
    let Some(raw) = args.get(index) else {
        return Err(CliError::MissingPipeline);
    };
    if index == 0
        && raw
            .to_str()
            .is_some_and(|text| text.starts_with('-') && text != "-")
    {
        return Err(CliError::UnknownOption(invalid_jobs_text(
            raw.to_str().unwrap_or_default(),
        )));
    }
    if args.len() > index + 1 {
        return Err(CliError::ExtraArg);
    }
    let Some(pipeline) = raw.to_str().map(str::to_owned) else {
        return Err(CliError::NonUtf8Pipeline);
    };
    Ok(CliOptions {
        jobs: None,
        action: CliAction::ShellEligible { pipeline },
    })
}

/// Parse an argument vector (excluding argv[0]).
pub fn parse_args(args: &[OsString]) -> Result<CliOptions, CliError> {
    if args.first().is_some_and(|arg| arg == "shell-eligible") {
        return parse_shell_eligible(&args[1..]);
    }
    if args.first().is_some_and(|arg| arg == "init") {
        return parse_init(&args[1..]);
    }
    let mut jobs = None;
    let mut explain = false;
    let mut pipeline: Option<OsString> = None;
    let mut end_options = false;
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        index += 1;
        if !end_options && arg == "--" {
            end_options = true;
            continue;
        }
        let text = arg.to_str();
        if !end_options && matches!(text, Some("--help" | "-h")) {
            return Ok(CliOptions {
                jobs,
                action: CliAction::Help,
            });
        }
        if !end_options && matches!(text, Some("--version" | "-V")) {
            return Ok(CliOptions {
                jobs,
                action: CliAction::Version,
            });
        }
        if !end_options && text == Some("--explain") {
            explain = true;
            continue;
        }
        if !end_options && text == Some("--jobs") {
            let value = args
                .get(index)
                .ok_or_else(|| CliError::InvalidJobs("missing".into()))?;
            index += 1;
            jobs = Some(parse_jobs(value)?);
            continue;
        }
        if !end_options && let Some(rest) = text.and_then(|t| t.strip_prefix("--jobs=")) {
            jobs = Some(parse_jobs(OsString::from(rest).as_os_str())?);
            continue;
        }
        if !end_options && text.is_some_and(|t| t.starts_with('-') && t != "-") {
            return Err(CliError::UnknownOption(invalid_jobs_text(
                text.unwrap_or_default(),
            )));
        }
        if pipeline.is_some() {
            return Err(CliError::ExtraArg);
        }
        pipeline = Some(arg.clone());
    }
    let Some(raw) = pipeline else {
        return Err(CliError::MissingPipeline);
    };
    let Some(pipeline) = raw.to_str().map(str::to_owned) else {
        return Err(CliError::NonUtf8Pipeline);
    };
    Ok(CliOptions {
        jobs,
        action: CliAction::Run { pipeline, explain },
    })
}

/// Effective jobs for a validated CLI value.
pub fn effective_jobs(option: Option<u16>) -> usize {
    if let Some(explicit) = option {
        return usize::from(explicit);
    }
    std::thread::available_parallelism().map_or(1, |n| n.get().min(DEFAULT_JOB_CAP))
}

fn write_stdout(text: &str) -> i32 {
    let mut stdout = std::io::stdout().lock();
    let result = stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush());
    match result {
        Ok(()) => 0,
        Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => SIGPIPE_EXIT_STATUS,
        Err(error) => {
            eprintln!("pj: {error}");
            1
        }
    }
}

fn print_help(text: &str) -> i32 {
    write_stdout(text)
}

fn has_unsupported_items(planned: &crate::explain::PlannedPipeline) -> bool {
    planned.ir.is_whole_fallback()
        || planned
            .ir
            .items
            .iter()
            .any(|item| matches!(item, PlanItem::Opaque(_)))
}

fn process_exit_code(status: std::process::ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    status
        .code()
        .or_else(|| status.signal().map(|signal| 128 + signal))
        .unwrap_or(1)
}

fn run_shell_pipeline(pipeline: &str) -> i32 {
    match Command::new("/bin/sh").arg("-c").arg(pipeline).status() {
        Ok(status) => process_exit_code(status),
        Err(error) => {
            eprintln!("pj: {error}");
            1
        }
    }
}

fn print_diagnostics(diagnostics: &[StageDiagnostic]) {
    for diagnostic in diagnostics {
        eprintln!("{}", diagnostic.message);
    }
}

fn execute_fallback_plan(ir: &pipejoin_ir::PipelineIr, pipeline: &str) -> i32 {
    match execute_hybrid(ir) {
        Ok(outcome) => {
            print_diagnostics(&outcome.diagnostics);
            if outcome.broken_pipe {
                SIGPIPE_EXIT_STATUS
            } else {
                outcome.status
            }
        }
        Err(RuntimeError::NonRegularInput) => run_shell_pipeline(pipeline),
        Err(error) => {
            eprintln!("pj: {error}");
            1
        }
    }
}

fn execute_supported_plan(
    planned: &crate::explain::PlannedPipeline,
    jobs: usize,
) -> Result<i32, RuntimeError> {
    let mut input = Input::open(&planned.ir.source)?;
    let mut sink = OutputWriter::new(ProcessStdout);
    let executed = execute_planned(
        &planned.ir,
        &planned.profile,
        &mut input,
        jobs,
        planned.parallel.thresholds,
        &mut sink,
    );
    match executed {
        Ok(outcome) => {
            print_diagnostics(&outcome.diagnostics);
            if outcome.broken_pipe {
                return Ok(SIGPIPE_EXIT_STATUS);
            }
            match sink.finish() {
                Ok(_) => Ok(outcome.exit_status()),
                Err(error) if error.is_broken_pipe() => Ok(SIGPIPE_EXIT_STATUS),
                Err(error) => Err(error),
            }
        }
        Err(error) if error.is_broken_pipe() => Ok(SIGPIPE_EXIT_STATUS),
        Err(error) => Err(error),
    }
}

fn run_shell_eligible(pipeline: &str) -> i32 {
    let Some(commands) = crate::shell::eligible_stage_commands(pipeline) else {
        return 1;
    };
    let mut output = String::new();
    for command in commands {
        output.push_str(&command);
        output.push('\n');
    }
    write_stdout(&output)
}

pub(crate) fn run_pipeline(pipeline: &str, explain: bool, jobs_option: Option<u16>) -> i32 {
    let jobs = effective_jobs(jobs_option);
    if pipeline.trim().is_empty() {
        if explain {
            let text = crate::explain::explain_pipeline(pipeline, jobs);
            return write_stdout(&text);
        }
        return run_shell_pipeline(pipeline);
    }
    if !crate::locale::locale_gate(|key| std::env::var_os(key)) {
        if explain {
            let text =
                crate::explain::explain_whole_fallback(pipeline, Some(NON_C_LOCALE_DETAIL), jobs);
            return write_stdout(&text);
        }
        return run_shell_pipeline(pipeline);
    }
    if explain {
        let text = crate::explain::explain_pipeline(pipeline, jobs);
        return write_stdout(&text);
    }
    let mut planned = crate::explain::plan_pipeline(pipeline, jobs);
    if planned.ir.is_whole_fallback() {
        return run_shell_pipeline(pipeline);
    }
    if standard_stdio_state().stdin_closed() && matches!(planned.ir.source, Source::Stdin) {
        return run_shell_pipeline(pipeline);
    }
    if crate::explain::has_awk_sum(&planned.ir) && !jit_sum_available() {
        crate::explain::lower_jit_unavailable(&mut planned, pipeline, jobs);
    }
    if has_unsupported_items(&planned) {
        return execute_fallback_plan(&planned.ir, pipeline);
    }
    match execute_supported_plan(&planned, jobs) {
        Ok(status) => status,
        Err(RuntimeError::JitUnavailable(_)) => {
            crate::explain::lower_jit_unavailable(&mut planned, pipeline, jobs);
            execute_fallback_plan(&planned.ir, pipeline)
        }
        Err(RuntimeError::NonRegularInput) => run_shell_pipeline(pipeline),
        Err(error) => {
            eprintln!("pj: {error}");
            1
        }
    }
}

fn run_action(options: &CliOptions) -> i32 {
    match &options.action {
        CliAction::Help => print_help(HELP),
        CliAction::InitHelp => print_help(INIT_HELP),
        CliAction::ShellEligibleHelp => print_help(SHELL_ELIGIBLE_HELP),
        CliAction::Version => write_stdout(&format!("pj {}\n", env!("CARGO_PKG_VERSION"))),
        CliAction::Run { pipeline, explain } => run_pipeline(pipeline, *explain, options.jobs),
        CliAction::ShellEligible { pipeline } => run_shell_eligible(pipeline),
        CliAction::Init { shell } => run_init(shell),
    }
}

fn run_init(shell: &str) -> i32 {
    let Some(script) = crate::hooks::hook_script(shell) else {
        eprintln!("pj: unknown shell: {shell}");
        return 2;
    };
    write_stdout(script)
}

/// Parse arguments and return a process exit code.
#[must_use]
pub fn run(args: &[OsString]) -> i32 {
    let _ = pipejoin_runtime::prepare_standard_fds();
    match parse_args(args) {
        Ok(options) => run_action(&options),
        Err(error) => {
            eprintln!("pj: {error}");
            2
        }
    }
}
