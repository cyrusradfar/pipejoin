//! `tail` bounded last-N-records window: adapter and Tier 1 operator.

use std::collections::VecDeque;

use pipejoin_ir::{StageOp, WindowSpec};

use crate::adapter::{CommandAdapter, CommandParse};
use crate::operator::{Emit, Flow, Operator, OperatorError, Record};

/// Exact `tail` adapter for `tail`, `tail -n N`, and `tail -nN` with `N > 0`.
pub struct TailAdapter;

fn parse_positive(text: &str) -> Option<usize> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    // BSD tail treats leading-zero counts as octal and rejects 08/09, while GNU is
    // decimal. Fall back to the host tool for leading-zero forms to keep parity.
    if text.len() > 1 && text.starts_with('0') {
        return None;
    }
    let value: usize = text.parse().ok()?;
    (value > 0).then_some(value)
}

fn parse_tail_args(args: &[String]) -> Option<usize> {
    match args {
        [] => Some(10),
        [flag, value] if flag == "-n" => parse_positive(value),
        [attached] => attached.strip_prefix("-n").and_then(parse_positive),
        _ => None,
    }
}

impl CommandAdapter for TailAdapter {
    fn name(&self) -> &'static str {
        "tail"
    }

    fn parse(&self, words: &[String]) -> CommandParse {
        if words.first().map(String::as_str) != Some("tail") {
            return CommandParse::Unsupported;
        }
        let Some(count) = parse_tail_args(&words[1..]) else {
            return CommandParse::Unsupported;
        };
        CommandParse::Stage(StageOp::Window(WindowSpec::Tail { count }))
    }
}

#[derive(Default)]
struct StoredRecord {
    bytes: Vec<u8>,
    terminated: bool,
}

/// `tail` operator keeping a bounded ring of the last `capacity` records.
pub struct TailOp {
    capacity: usize,
    window: VecDeque<StoredRecord>,
}

impl TailOp {
    /// Construct a tail operator with a positive capacity.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            window: VecDeque::with_capacity(capacity),
        }
    }

    fn take_slot(&mut self) -> StoredRecord {
        if self.window.len() < self.capacity {
            StoredRecord::default()
        } else {
            self.window.pop_front().unwrap_or_default()
        }
    }
}

impl Operator for TailOp {
    fn push(&mut self, record: Record<'_>, _out: &mut dyn Emit) -> Result<Flow, OperatorError> {
        if self.capacity == 0 {
            return Ok(Flow::Continue);
        }
        let mut slot = self.take_slot();
        slot.bytes.clear();
        slot.bytes.extend_from_slice(record.bytes);
        slot.terminated = record.terminated;
        self.window.push_back(slot);
        Ok(Flow::Continue)
    }

    fn finish(&mut self, out: &mut dyn Emit) -> Result<(), OperatorError> {
        for stored in &self.window {
            out.emit(Record {
                bytes: &stored.bytes,
                terminated: stored.terminated,
            })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Sink(Vec<(Vec<u8>, bool)>);

    impl Emit for Sink {
        fn emit(&mut self, record: Record<'_>) -> Result<(), OperatorError> {
            self.0.push((record.bytes.to_vec(), record.terminated));
            Ok(())
        }
    }

    #[test]
    fn bounded_window_stays_at_capacity_for_many_records() {
        let mut op = TailOp::new(3);
        let mut sink = Sink(Vec::new());
        for index in 0..10_000_usize {
            let text = index.to_string();
            let record = Record {
                bytes: text.as_bytes(),
                terminated: true,
            };
            let _ = op.push(record, &mut sink).expect("push");
            assert!(op.window.len() <= 3);
            assert!(op.window.capacity() <= 8);
        }
        op.finish(&mut sink).expect("finish");
        let bytes: Vec<Vec<u8>> = sink.0.into_iter().map(|(b, _)| b).collect();
        assert_eq!(
            bytes,
            vec![b"9997".to_vec(), b"9998".to_vec(), b"9999".to_vec()]
        );
    }

    #[test]
    fn zero_capacity_is_defensive_noop() {
        let mut op = TailOp::new(0);
        let mut sink = Sink(Vec::new());
        let record = Record {
            bytes: b"x",
            terminated: true,
        };
        let _ = op.push(record, &mut sink).expect("push");
        op.finish(&mut sink).expect("finish");
        assert!(sink.0.is_empty());
    }
}
