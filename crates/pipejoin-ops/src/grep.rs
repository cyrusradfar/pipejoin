//! `grep` literal filter: adapter and Tier 1 operator.

use pipejoin_ir::{FilterSpec, StageOp};

use crate::adapter::{CommandAdapter, CommandParse};
use crate::operator::{Emit, Flow, Operator, OperatorError, Record};

/// Exact `grep` adapter for `[-aFv] PATTERN`.
pub struct GrepAdapter;

fn is_bre_special(byte: u8) -> bool {
    matches!(byte, b'.' | b'[' | b']' | b'\\' | b'*' | b'^' | b'$')
}

fn parse_flags(args: &[String]) -> Option<(bool, bool, bool, usize)> {
    let mut binary = false;
    let mut fixed = false;
    let mut invert = false;
    let mut index = 0;
    while let Some(arg) = args.get(index) {
        if !arg.starts_with('-') || arg == "-" {
            break;
        }
        if arg.len() < 2 {
            return None;
        }
        for ch in arg[1..].chars() {
            match ch {
                'a' => binary = true,
                'F' => fixed = true,
                'v' => invert = true,
                _ => return None,
            }
        }
        index += 1;
    }
    Some((binary, fixed, invert, index))
}

fn pattern_allowed(pattern: &str, fixed: bool) -> bool {
    if pattern.starts_with('-') {
        return false;
    }
    if fixed {
        return true;
    }
    pattern.bytes().all(|byte| !is_bre_special(byte))
}

impl CommandAdapter for GrepAdapter {
    fn name(&self) -> &'static str {
        "grep"
    }

    fn parse(&self, words: &[String]) -> CommandParse {
        if words.first().map(String::as_str) != Some("grep") {
            return CommandParse::Unsupported;
        }
        let Some((binary, fixed, invert, index)) = parse_flags(&words[1..]) else {
            return CommandParse::Unsupported;
        };
        let Some(pattern) = words.get(index + 1) else {
            return CommandParse::Unsupported;
        };
        if words.len() != index + 2 || !pattern_allowed(pattern, fixed) {
            return CommandParse::Unsupported;
        }
        CommandParse::Stage(StageOp::Filter(FilterSpec {
            pattern: pattern.as_bytes().to_vec(),
            invert,
            binary_mode: binary,
        }))
    }
}

/// Literal filter operator.
pub struct GrepOp {
    spec: FilterSpec,
    matched: bool,
}

impl GrepOp {
    /// Construct from a filter spec.
    #[must_use]
    pub fn new(spec: FilterSpec) -> Self {
        Self {
            spec,
            matched: false,
        }
    }
}

impl Operator for GrepOp {
    fn push(&mut self, record: Record<'_>, out: &mut dyn Emit) -> Result<Flow, OperatorError> {
        let found = memchr::memmem::find(record.bytes, &self.spec.pattern).is_some();
        let selected = if self.spec.invert { !found } else { found };
        if selected {
            self.matched = true;
            out.emit(Record {
                bytes: record.bytes,
                terminated: true,
            })?;
        }
        Ok(Flow::Continue)
    }

    fn finish(&mut self, _out: &mut dyn Emit) -> Result<(), OperatorError> {
        Ok(())
    }

    fn status(&self) -> i32 {
        i32::from(!self.matched)
    }
}
