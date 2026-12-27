//! Construct concrete operators from `StageOp` specs.

use pipejoin_ir::{AggregateSpec, ProjectSpec, StageOp, WindowSpec};

use crate::operator::{Operator, OperatorError};

/// Build an operator for a supported stage; Tier 2 and future stages report errors.
pub fn build_operator(op: &StageOp) -> Result<Box<dyn Operator>, OperatorError> {
    match op {
        StageOp::Identity => Ok(Box::new(crate::cat::IdentityOp)),
        StageOp::Filter(spec) => Ok(Box::new(crate::grep::GrepOp::new(spec.clone()))),
        StageOp::Project(ProjectSpec::Cut { delimiter, fields }) => {
            Ok(Box::new(crate::cut::CutOp::new(*delimiter, fields.clone())))
        }
        StageOp::Project(ProjectSpec::AwkPrint { fields }) => {
            Ok(Box::new(crate::awk_print::AwkPrintOp::new(fields.clone())))
        }
        StageOp::Sort(spec) => Ok(Box::new(crate::sort::SortOp::new(*spec))),
        StageOp::Aggregate(AggregateSpec::Uniq { count }) => {
            Ok(Box::new(crate::uniq::UniqOp::new(*count)))
        }
        StageOp::Aggregate(AggregateSpec::WcLines) => Ok(Box::new(crate::wc::WcLinesOp::new())),
        StageOp::Window(WindowSpec::Head { count }) => {
            Ok(Box::new(crate::head::HeadOp::new(*count)))
        }
        StageOp::Window(WindowSpec::Tail { count }) => {
            Ok(Box::new(crate::tail::TailOp::new(*count)))
        }
        StageOp::Map(spec) => Ok(Box::new(crate::tr::TrOp::new(spec)?)),
        StageOp::Range(range) => Ok(Box::new(crate::sed::RangeOp::new(*range))),
        StageOp::Project(ProjectSpec::JqPath { path }) => {
            Ok(Box::new(crate::jq::JqOp::new(path.clone())))
        }
        _ => Err(OperatorError::Message(
            "operator not implemented yet".into(),
        )),
    }
}
