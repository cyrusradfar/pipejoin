//! Construct concrete operators from `StageOp` specs.

use pipejoin_ir::StageOp;

use crate::operator::{Operator, OperatorError};

/// Build an operator for a supported stage; Tier 2 and future stages report errors.
pub fn build_operator(op: &StageOp) -> Result<Box<dyn Operator>, OperatorError> {
    match op {
        StageOp::Identity => Ok(Box::new(crate::cat::IdentityOp)),
        StageOp::Filter(spec) => Ok(Box::new(crate::grep::GrepOp::new(spec.clone()))),
        _ => Err(OperatorError::Message(
            "operator not implemented yet".into(),
        )),
    }
}
