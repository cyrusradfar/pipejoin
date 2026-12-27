//! `sed -n` simple line-range selector: adapter and Tier 1 operator.

use pipejoin_ir::{RangeSpec, StageOp};

use crate::adapter::{CommandAdapter, CommandParse};
use crate::operator::{Emit, Flow, Operator, OperatorError, Record};

/// Exact `sed` adapter for `sed -n 'Np'` and `sed -n 'N,Mp'`.
pub struct SedAdapter;

fn parse_positive(text: &str) -> Option<usize> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let value: usize = text.parse().ok()?;
    (value > 0).then_some(value)
}

fn parse_script(script: &str) -> Option<RangeSpec> {
    let body = script.strip_suffix('p')?;
    let (start_text, end_text) = body.split_once(',').unwrap_or((body, body));
    let start = parse_positive(start_text)?;
    let end = parse_positive(end_text)?;
    (start <= end).then_some(RangeSpec { start, end })
}

impl CommandAdapter for SedAdapter {
    fn name(&self) -> &'static str {
        "sed"
    }

    fn parse(&self, words: &[String]) -> CommandParse {
        if words.len() != 3 || words[0] != "sed" || words[1] != "-n" {
            return CommandParse::Unsupported;
        }
        let Some(range) = parse_script(&words[2]) else {
            return CommandParse::Unsupported;
        };
        CommandParse::Stage(StageOp::Range(range))
    }
}

/// `sed -n` inclusive line-range operator.
pub struct RangeOp {
    range: RangeSpec,
    line: usize,
}

impl RangeOp {
    /// Construct a range operator.
    #[must_use]
    pub fn new(range: RangeSpec) -> Self {
        Self { range, line: 0 }
    }
}

impl Operator for RangeOp {
    fn push(&mut self, record: Record<'_>, out: &mut dyn Emit) -> Result<Flow, OperatorError> {
        self.line = self.line.saturating_add(1);
        if self.range.start <= self.line && self.line <= self.range.end {
            out.emit(record)?;
        }
        Ok(Flow::Continue)
    }

    fn finish(&mut self, _out: &mut dyn Emit) -> Result<(), OperatorError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_parser_accepts_and_rejects() {
        let single = parse_script("2p");
        assert_eq!(single, Some(RangeSpec { start: 2, end: 2 }));
        let range = parse_script("2,4p");
        assert_eq!(range, Some(RangeSpec { start: 2, end: 4 }));
        for bad in [
            "0p", "0,2p", "2,1p", "2p;3p", "2", "2P", "p", ",p", "1,$p", "2,3,4p", "-1p", "/x/p",
            "s/a/b/p", "",
        ] {
            assert_eq!(parse_script(bad), None, "{bad}");
        }
    }
}
