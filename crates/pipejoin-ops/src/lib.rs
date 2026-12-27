//! Command adapters and Tier 1 streaming operators.

mod adapter;
mod awk_print;
mod build;
mod cat;
mod cut;
mod grep;
mod operator;
mod operator_build;

pub use adapter::{CommandAdapter, CommandParse, CommandRegistry};
pub use build::build_pipeline;
pub use operator::{Emit, Flow, Operator, OperatorError, Record};
pub use operator_build::build_operator;

#[cfg(test)]
mod tests;
