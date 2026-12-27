//! Command adapters and Tier 1 streaming operators.

mod adapter;
mod build;
mod cat;
mod operator;

pub use adapter::{CommandAdapter, CommandParse, CommandRegistry};
pub use build::build_pipeline;
pub use operator::{Emit, Flow, Operator, OperatorError, Record};

#[cfg(test)]
mod tests;
