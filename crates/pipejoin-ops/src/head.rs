//! `head` first-N-records limit: adapter and Tier 1 operator.

use pipejoin_ir::{StageOp, WindowSpec};

use crate::adapter::{CommandAdapter, CommandParse};
use crate::operator::{Emit, Flow, Operator, OperatorError, Record};

/// Exact `head` adapter for `head`, `head -n N`, and `head -nN`.
pub struct HeadAdapter;

fn parse_count(text: &str) -> Option<usize> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn parse_head_args(args: &[String]) -> Option<usize> {
    match args {
        [] => Some(10),
        [flag, value] if flag == "-n" => parse_count(value),
        [attached] => attached.strip_prefix("-n").and_then(parse_count),
        _ => None,
    }
}

impl CommandAdapter for HeadAdapter {
    fn name(&self) -> &'static str {
        "head"
    }

    fn parse(&self, words: &[String]) -> CommandParse {
        if words.first().map(String::as_str) != Some("head") {
            return CommandParse::Unsupported;
        }
        let Some(count) = parse_head_args(&words[1..]) else {
            return CommandParse::Unsupported;
        };
        CommandParse::Stage(StageOp::Window(WindowSpec::Head { count }))
    }
}

/// `head` operator emitting the first `count` records.
pub struct HeadOp {
    remaining: usize,
    count: usize,
}

impl HeadOp {
    /// Construct a head operator.
    #[must_use]
    pub fn new(count: usize) -> Self {
        Self {
            remaining: count,
            count,
        }
    }
}

impl Operator for HeadOp {
    fn push(&mut self, record: Record<'_>, out: &mut dyn Emit) -> Result<Flow, OperatorError> {
        if self.remaining == 0 {
            return Ok(Flow::Stop);
        }
        out.emit(record)?;
        self.remaining -= 1;
        Ok(if self.remaining == 0 {
            Flow::Stop
        } else {
            Flow::Continue
        })
    }

    fn finish(&mut self, _out: &mut dyn Emit) -> Result<(), OperatorError> {
        Ok(())
    }

    fn status(&self) -> i32 {
        // Host-pinned quirk: BSD/macOS `head -n 0` rejects zero with status 1, while
        // GNU coreutils accepts it with status 0. Stage output (none) and early stop
        // are identical; only the exit status follows the host reference.
        i32::from(self.count == 0 && cfg!(target_os = "macos"))
    }
}
