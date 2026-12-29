//! Command adapters and Tier 1 streaming operators.

mod adapter;
mod awk_print;
mod build;
mod cat;
mod count_format;
mod cut;
mod grep;
mod head;
mod jq;
mod jq_json;
mod jq_number;
mod operator;
mod operator_build;
mod sed;
mod sort;
mod tail;
mod tr;
mod uniq;
mod wc;

pub use adapter::{CommandAdapter, CommandParse, CommandRegistry};
pub use build::build_pipeline;
pub use operator::{Emit, Flow, Operator, OperatorDiagnostic, OperatorError, Record};
pub use operator_build::build_operator;
pub use sort::{SortRecord, compare_numeric, compare_sort, compare_sort_primary, sort_records};

#[cfg(test)]
mod tests;
