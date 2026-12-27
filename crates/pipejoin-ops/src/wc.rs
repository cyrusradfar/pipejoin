//! `wc -l` newline-count aggregate: adapter, host-flavor operator, and tests.

use pipejoin_ir::{AggregateSpec, StageOp};

use crate::adapter::{CommandAdapter, CommandParse};
use crate::count_format::append_number;
use crate::operator::{Emit, Flow, Operator, OperatorError, Record};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flavor {
    Bsd,
    Gnu,
}

const HOST_FLAVOR: Flavor = if cfg!(target_os = "macos") {
    Flavor::Bsd
} else {
    Flavor::Gnu
};

/// Exact `wc -l` adapter.
pub struct WcAdapter;

impl CommandAdapter for WcAdapter {
    fn name(&self) -> &'static str {
        "wc"
    }

    fn parse(&self, words: &[String]) -> CommandParse {
        if words.first().map(String::as_str) != Some("wc") {
            return CommandParse::Unsupported;
        }
        if words.len() == 2 && words[1] == "-l" {
            CommandParse::Stage(StageOp::Aggregate(AggregateSpec::WcLines))
        } else {
            CommandParse::Unsupported
        }
    }
}

/// `wc -l` operator counting newline bytes.
pub struct WcLinesOp {
    count: u64,
    flavor: Flavor,
    scratch: Vec<u8>,
}

impl WcLinesOp {
    /// Construct a host-native line-count operator.
    #[must_use]
    pub fn new() -> Self {
        Self::with_flavor(HOST_FLAVOR)
    }

    fn with_flavor(flavor: Flavor) -> Self {
        Self {
            count: 0,
            flavor,
            scratch: Vec::new(),
        }
    }
}

impl Default for WcLinesOp {
    fn default() -> Self {
        Self::new()
    }
}

fn newline_count(bytes: &[u8]) -> u64 {
    let count = memchr::memchr_iter(b'\n', bytes).count();
    u64::try_from(count).unwrap_or(u64::MAX)
}

impl Operator for WcLinesOp {
    fn push(&mut self, record: Record<'_>, _out: &mut dyn Emit) -> Result<Flow, OperatorError> {
        let bytes = newline_count(record.bytes);
        let terminated = u64::from(record.terminated);
        self.count = self.count.saturating_add(bytes).saturating_add(terminated);
        Ok(Flow::Continue)
    }

    fn finish(&mut self, out: &mut dyn Emit) -> Result<(), OperatorError> {
        self.scratch.clear();
        let width = match self.flavor {
            Flavor::Bsd => 8,
            Flavor::Gnu => 0,
        };
        append_number(&mut self.scratch, self.count, width);
        out.emit(Record {
            bytes: &self.scratch,
            terminated: true,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Sink(Vec<u8>);

    impl Emit for Sink {
        fn emit(&mut self, record: Record<'_>) -> Result<(), OperatorError> {
            self.0.extend_from_slice(record.bytes);
            if record.terminated {
                self.0.push(b'\n');
            }
            Ok(())
        }
    }

    fn run(flavor: Flavor, records: &[(&[u8], bool)]) -> Vec<u8> {
        let mut op = WcLinesOp::with_flavor(flavor);
        let mut sink = Sink(Vec::new());
        for (bytes, terminated) in records {
            let record = Record {
                bytes,
                terminated: *terminated,
            };
            let _ = op.push(record, &mut sink).expect("push");
        }
        op.finish(&mut sink).expect("finish");
        sink.0
    }

    type Case<'a> = (&'a [(&'a [u8], bool)], &'a [u8], &'a [u8]);

    #[test]
    fn bsd_and_gnu_layouts_match_host_reference() {
        let cases: &[Case<'_>] = &[
            (&[], b"       0\n", b"0\n"),
            (&[(b"", true)], b"       1\n", b"1\n"),
            (&[(b"a", false)], b"       0\n", b"0\n"),
            (
                &[(b"a", true), (b"a\0", true), (b"b", false)],
                b"       2\n",
                b"2\n",
            ),
        ];
        for (records, bsd, gnu) in cases {
            assert_eq!(run(Flavor::Bsd, records), *bsd);
            assert_eq!(run(Flavor::Gnu, records), *gnu);
        }
        let many: Vec<(&[u8], bool)> = (0..12345).map(|_| (&b"x"[..], true)).collect();
        assert_eq!(run(Flavor::Bsd, &many), b"   12345\n");
        assert_eq!(run(Flavor::Gnu, &many), b"12345\n");
    }
}
