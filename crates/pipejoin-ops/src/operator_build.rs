//! Construct concrete operators from `StageOp` specs.

use pipejoin_ir::{ProjectSpec, StageOp};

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
        _ => Err(OperatorError::Message(
            "operator not implemented yet".into(),
        )),
    }
}
