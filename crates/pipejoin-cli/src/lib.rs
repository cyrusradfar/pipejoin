//! Thin `pj` command-line entrypoint and dispatch.

mod cli;
mod explain;
mod locale;

pub use cli::{CliAction, CliError, CliOptions, parse_args, run};
pub use explain::render_explain;

#[cfg(test)]
mod tests;
