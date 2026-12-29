//! Thin `pj` command-line entrypoint and dispatch.

use std::ffi::{OsStr, OsString};

mod cli;
mod explain;
mod hooks;
mod locale;
mod shell;
mod wrapper;

pub use cli::{CliAction, CliError, CliOptions, parse_args, run};
pub use explain::render_explain;
pub use hooks::shell_single_quote;
pub use shell::eligible_stage_commands;

/// Dispatch using the process `argv[0]` and arguments (excluding `argv[0]`).
///
/// `argv[0]` file names `pj-sh` and `pj-bash` enter wrapper mode before normal
/// CLI parsing; all other names keep normal `pj` dispatch.
#[must_use]
pub fn run_argv(argv0: &OsStr, args: &[OsString]) -> i32 {
    let _ = pipejoin_runtime::prepare_standard_fds();
    match wrapper::wrapper_from_argv0(argv0) {
        Some(kind) => wrapper::run_wrapper(kind, args),
        None => run(args),
    }
}

#[cfg(test)]
mod tests;
