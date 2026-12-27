//! `uniq` adjacent-collapse aggregate: adapter, host-flavor operator, and tests.

use pipejoin_ir::{AggregateSpec, StageOp};

use crate::adapter::{CommandAdapter, CommandParse};
use crate::count_format::append_number;
use crate::operator::{Emit, Flow, Operator, OperatorError, Record};

/// Whether the host follows BSD/macOS or GNU coreutils `uniq` behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flavor {
    /// macOS/BSD layout (`%4d `, C-string lines, preserved final newline).
    Bsd,
    /// GNU coreutils layout (`%7d `, binary safe, always final newline).
    Gnu,
}

const HOST_FLAVOR: Flavor = if cfg!(target_os = "macos") {
    Flavor::Bsd
} else {
    Flavor::Gnu
};

/// Exact `uniq` adapter for bare `uniq` and `uniq -c`.
pub struct UniqAdapter;

impl CommandAdapter for UniqAdapter {
    fn name(&self) -> &'static str {
        "uniq"
    }

    fn parse(&self, words: &[String]) -> CommandParse {
        if words.first().map(String::as_str) != Some("uniq") {
            return CommandParse::Unsupported;
        }
        let count = match words.get(1..) {
            Some([]) => false,
            Some([flag]) if flag == "-c" => true,
            _ => return CommandParse::Unsupported,
        };
        CommandParse::Stage(StageOp::Aggregate(AggregateSpec::Uniq { count }))
    }
}

struct Run {
    bytes: Vec<u8>,
    terminated: bool,
    count: u64,
}

fn c_prefix(bytes: &[u8]) -> &[u8] {
    match memchr::memchr(0, bytes) {
        Some(index) => &bytes[..index],
        None => bytes,
    }
}

fn same_key(flavor: Flavor, left: &[u8], right: &[u8]) -> bool {
    match flavor {
        Flavor::Gnu => left == right,
        Flavor::Bsd => c_prefix(left) == c_prefix(right),
    }
}

fn count_width(flavor: Flavor) -> usize {
    match flavor {
        Flavor::Bsd => 4,
        Flavor::Gnu => 7,
    }
}

/// `uniq` adjacent-collapse operator with host-pinned layout.
pub struct UniqOp {
    count: bool,
    flavor: Flavor,
    current: Option<Run>,
    scratch: Vec<u8>,
}

impl UniqOp {
    /// Construct a host-native uniq operator.
    #[must_use]
    pub fn new(count: bool) -> Self {
        Self::with_flavor(count, HOST_FLAVOR)
    }

    fn with_flavor(count: bool, flavor: Flavor) -> Self {
        Self {
            count,
            flavor,
            current: None,
            scratch: Vec::new(),
        }
    }

    fn flush_run(&mut self, out: &mut dyn Emit) -> Result<(), OperatorError> {
        let Some(run) = self.current.take() else {
            return Ok(());
        };
        self.scratch.clear();
        if self.count {
            append_number(&mut self.scratch, run.count, count_width(self.flavor));
            self.scratch.push(b' ');
        }
        let terminated = match self.flavor {
            Flavor::Gnu => {
                self.scratch.extend_from_slice(&run.bytes);
                true
            }
            Flavor::Bsd => {
                if let Some(index) = memchr::memchr(0, &run.bytes) {
                    self.scratch.extend_from_slice(&run.bytes[..index]);
                    false
                } else {
                    self.scratch.extend_from_slice(&run.bytes);
                    run.terminated
                }
            }
        };
        out.emit(Record {
            bytes: &self.scratch,
            terminated,
        })
    }
}

impl Operator for UniqOp {
    fn push(&mut self, record: Record<'_>, out: &mut dyn Emit) -> Result<Flow, OperatorError> {
        let repeats = self
            .current
            .as_ref()
            .is_some_and(|run| same_key(self.flavor, &run.bytes, record.bytes));
        if repeats {
            if let Some(run) = self.current.as_mut() {
                run.count += 1;
            }
            return Ok(Flow::Continue);
        }
        self.flush_run(out)?;
        self.current = Some(Run {
            bytes: record.bytes.to_vec(),
            terminated: record.terminated,
            count: 1,
        });
        Ok(Flow::Continue)
    }

    fn finish(&mut self, out: &mut dyn Emit) -> Result<(), OperatorError> {
        self.flush_run(out)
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

    fn run(flavor: Flavor, count: bool, records: &[(&[u8], bool)]) -> Vec<u8> {
        let mut op = UniqOp::with_flavor(count, flavor);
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

    #[test]
    fn bsd_flavor_matches_host_quirks() {
        let records: &[(&[u8], bool)] = &[(b"a\0", true), (b"b", true), (b"a\0", true)];
        assert_eq!(run(Flavor::Bsd, false, records), b"ab\na");
        assert_eq!(run(Flavor::Bsd, true, records), b"   1 a   1 b\n   1 a");
        let no_nl: &[(&[u8], bool)] = &[(b"a", true), (b"a", true), (b"b", false)];
        assert_eq!(run(Flavor::Bsd, false, no_nl), b"a\nb");
        assert_eq!(run(Flavor::Bsd, true, no_nl), b"   2 a\n   1 b");
        let nul_start: &[(&[u8], bool)] = &[(b"\0a", true), (b"\0b", true)];
        assert_eq!(run(Flavor::Bsd, false, nul_start), b"");
        assert_eq!(run(Flavor::Bsd, true, nul_start), b"   2 ");
        let many: &[(&[u8], bool)] = &[(b"a", true), (b"a", true), (b"a", true)];
        assert_eq!(run(Flavor::Bsd, true, many), b"   3 a\n");
    }

    #[test]
    fn gnu_flavor_matches_host_reference() {
        let records: &[(&[u8], bool)] = &[(b"a\0", true), (b"b", true), (b"a\0", true)];
        assert_eq!(run(Flavor::Gnu, false, records), b"a\0\nb\na\0\n");
        assert_eq!(
            run(Flavor::Gnu, true, records),
            b"      1 a\0\n      1 b\n      1 a\0\n"
        );
        let no_nl: &[(&[u8], bool)] = &[(b"a", true), (b"a", true), (b"b", false)];
        assert_eq!(run(Flavor::Gnu, false, no_nl), b"a\nb\n");
        assert_eq!(run(Flavor::Gnu, true, no_nl), b"      2 a\n      1 b\n");
        let nul_start: &[(&[u8], bool)] = &[(b"\0a", true), (b"\0b", true)];
        assert_eq!(run(Flavor::Gnu, false, nul_start), b"\0a\n\0b\n");
        assert_eq!(
            run(Flavor::Gnu, true, nul_start),
            b"      1 \0a\n      1 \0b\n"
        );
    }
}
