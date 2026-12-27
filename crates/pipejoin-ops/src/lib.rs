//! Command adapters for parsing pipeline stages into typed IR.

mod adapter;
mod build;
mod cat;

pub use adapter::{CommandAdapter, CommandParse, CommandRegistry};
pub use build::build_pipeline;

#[cfg(test)]
mod tests;
