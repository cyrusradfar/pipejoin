//! `sort` barrier: adapter, exact host-compatible comparator, and operator.

use std::cmp::Ordering;

use pipejoin_ir::{SortSpec, StageOp};

use crate::adapter::{CommandAdapter, CommandParse};
use crate::operator::{Emit, Flow, Operator, OperatorError, Record};

/// Exact `sort` adapter for `-n`, `-r`, `-u` short flags.
pub struct SortAdapter;

impl CommandAdapter for SortAdapter {
    fn name(&self) -> &'static str {
        "sort"
    }

    fn parse(&self, words: &[String]) -> CommandParse {
        if words.first().map(String::as_str) != Some("sort") {
            return CommandParse::Unsupported;
        }
        let mut spec = SortSpec {
            numeric: false,
            reverse: false,
            unique: false,
        };
        for arg in &words[1..] {
            let Some(flags) = arg.strip_prefix('-') else {
                return CommandParse::Unsupported;
            };
            if flags.is_empty() {
                return CommandParse::Unsupported;
            }
            for flag in flags.chars() {
                match flag {
                    'n' => spec.numeric = true,
                    'r' => spec.reverse = true,
                    'u' => spec.unique = true,
                    _ => return CommandParse::Unsupported,
                }
            }
        }
        CommandParse::Stage(StageOp::Sort(spec))
    }
}

#[derive(Debug, Clone, Copy)]
struct Decimal<'a> {
    negative: bool,
    int: &'a [u8],
    frac: &'a [u8],
}

fn is_blank(byte: u8) -> bool {
    byte == b' ' || byte == b'\t'
}

fn skip_blanks(bytes: &[u8]) -> &[u8] {
    let mut index = 0;
    while index < bytes.len() && is_blank(bytes[index]) {
        index += 1;
    }
    &bytes[index..]
}

fn count_digits(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count()
}

fn trim_leading_zeros(bytes: &[u8]) -> &[u8] {
    let first = bytes
        .iter()
        .position(|byte| *byte != b'0')
        .unwrap_or(bytes.len());
    &bytes[first..]
}

fn trim_trailing_zeros(bytes: &[u8]) -> &[u8] {
    let end = bytes
        .iter()
        .rposition(|byte| *byte != b'0')
        .map_or(0, |index| index + 1);
    &bytes[..end]
}

fn parse_decimal(bytes: &[u8]) -> Decimal<'_> {
    let rest = skip_blanks(bytes);
    let (negative, rest) = match rest.first() {
        Some(b'-') => (true, &rest[1..]),
        _ => (false, rest),
    };
    let int_len = count_digits(rest);
    let int = &rest[..int_len];
    let after_int = &rest[int_len..];
    let frac = match after_int.first() {
        Some(b'.') => {
            let after_dot = &after_int[1..];
            &after_dot[..count_digits(after_dot)]
        }
        _ => &[][..],
    };
    let int = trim_leading_zeros(int);
    let frac = trim_trailing_zeros(frac);
    let zero = int.is_empty() && frac.is_empty();
    Decimal {
        negative: negative && !zero,
        int,
        frac,
    }
}

fn compare_fraction(left: &[u8], right: &[u8]) -> Ordering {
    let len = left.len().max(right.len());
    for index in 0..len {
        let a = left.get(index).copied().unwrap_or(b'0');
        let b = right.get(index).copied().unwrap_or(b'0');
        match a.cmp(&b) {
            Ordering::Equal => {}
            other => return other,
        }
    }
    Ordering::Equal
}

fn compare_magnitude(left: &Decimal<'_>, right: &Decimal<'_>) -> Ordering {
    match left.int.len().cmp(&right.int.len()) {
        Ordering::Equal => {}
        other => return other,
    }
    match left.int.cmp(right.int) {
        Ordering::Equal => compare_fraction(left.frac, right.frac),
        other => other,
    }
}

/// Exact numeric comparison of awk/cut-style decimal prefixes (`sort -n`).
#[must_use]
pub fn compare_numeric(left: &[u8], right: &[u8]) -> Ordering {
    let a = parse_decimal(left);
    let b = parse_decimal(right);
    match (a.negative, b.negative) {
        (true, false) => return Ordering::Less,
        (false, true) => return Ordering::Greater,
        _ => {}
    }
    let magnitude = compare_magnitude(&a, &b);
    if a.negative {
        magnitude.reverse()
    } else {
        magnitude
    }
}

/// Primary key comparison (ignoring reverse and last-resort tie-break).
#[must_use]
pub fn compare_sort_primary(spec: SortSpec, left: &[u8], right: &[u8]) -> Ordering {
    if spec.numeric {
        compare_numeric(left, right)
    } else {
        left.cmp(right)
    }
}

/// Full host-pinned sort comparator, including last-resort tie-break and `-r`.
#[must_use]
pub fn compare_sort(spec: SortSpec, left: &[u8], right: &[u8]) -> Ordering {
    let primary = compare_sort_primary(spec, left, right);
    let full = if primary == Ordering::Equal {
        left.cmp(right)
    } else {
        primary
    };
    if spec.reverse { full.reverse() } else { full }
}

/// One owned record held by a sort barrier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SortRecord {
    /// Record bytes without the trailing newline.
    pub bytes: Vec<u8>,
    /// Zero-based input record index, used for `-u` retention.
    pub index: usize,
}

/// Sort records in place using the exact host-pinned comparator.
pub fn sort_records(spec: SortSpec, records: &mut [SortRecord]) {
    records.sort_by(|a, b| compare_sort(spec, &a.bytes, &b.bytes));
}

fn same_primary(spec: SortSpec, left: &[u8], right: &[u8]) -> bool {
    compare_sort_primary(spec, left, right) == Ordering::Equal
}

fn emit_unique(
    spec: SortSpec,
    records: &[SortRecord],
    out: &mut dyn Emit,
) -> Result<(), OperatorError> {
    let mut start = 0;
    while start < records.len() {
        let mut end = start + 1;
        let mut keep = start;
        while end < records.len() && same_primary(spec, &records[start].bytes, &records[end].bytes)
        {
            if records[end].index < records[keep].index {
                keep = end;
            }
            end += 1;
        }
        out.emit(Record {
            bytes: &records[keep].bytes,
            terminated: true,
        })?;
        start = end;
    }
    Ok(())
}

/// Materializing `sort` operator.
pub struct SortOp {
    spec: SortSpec,
    records: Vec<SortRecord>,
}

impl SortOp {
    /// Construct a sort operator.
    #[must_use]
    pub fn new(spec: SortSpec) -> Self {
        Self {
            spec,
            records: Vec::new(),
        }
    }
}

impl Operator for SortOp {
    fn push(&mut self, record: Record<'_>, _out: &mut dyn Emit) -> Result<Flow, OperatorError> {
        let index = self.records.len();
        self.records.push(SortRecord {
            bytes: record.bytes.to_vec(),
            index,
        });
        Ok(Flow::Continue)
    }

    fn finish(&mut self, out: &mut dyn Emit) -> Result<(), OperatorError> {
        sort_records(self.spec, &mut self.records);
        if self.spec.unique {
            return emit_unique(self.spec, &self.records, out);
        }
        for record in &self.records {
            out.emit(Record {
                bytes: &record.bytes,
                terminated: true,
            })?;
        }
        Ok(())
    }
}
