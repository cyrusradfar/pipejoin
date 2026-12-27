//! Thin `pj` command-line entrypoint and dispatch.

mod cli;

pub use cli::{CliAction, CliError, CliOptions, parse_args, run};

#[cfg(test)]
mod tests;
