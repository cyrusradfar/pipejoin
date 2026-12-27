//! `cut` field projector: adapter and Tier 1 operator.

use pipejoin_ir::{FieldRange, ProjectSpec, StageOp};

use crate::adapter::{CommandAdapter, CommandParse};
use crate::operator::{Emit, Flow, Operator, OperatorError, Record};

/// Exact `cut` adapter for `cut [-d C] -f LIST`.
pub struct CutAdapter;

fn parse_positive(text: &str) -> Option<usize> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let value: usize = text.parse().ok()?;
    (value != 0).then_some(value)
}

fn parse_item(item: &str) -> Option<FieldRange> {
    if let Some((start, end)) = item.split_once('-') {
        let start = parse_positive(start)?;
        let end = parse_positive(end)?;
        return Some(FieldRange { start, end });
    }
    let value = parse_positive(item)?;
    Some(FieldRange {
        start: value,
        end: value,
    })
}

fn merge_ranges(ranges: Vec<FieldRange>) -> Vec<FieldRange> {
    let mut sorted: Vec<FieldRange> = Vec::new();
    let mut invalid: Vec<FieldRange> = Vec::new();
    for range in ranges {
        if range.start <= range.end {
            sorted.push(range);
        } else {
            // Keep decreasing ranges so GNU cut's invalid-range error can be reproduced
            // without falling back; BSD cut simply treats them as selecting nothing.
            invalid.push(range);
        }
    }
    sorted.sort_by_key(|range| range.start);
    let mut merged: Vec<FieldRange> = Vec::new();
    for range in sorted {
        match merged.last_mut() {
            Some(last) if range.start <= last.end.saturating_add(1) => {
                last.end = last.end.max(range.end);
            }
            _ => merged.push(range),
        }
    }
    merged.extend(invalid);
    merged
}

fn parse_field_list(list: &str) -> Option<Vec<FieldRange>> {
    if list.is_empty() {
        return None;
    }
    let mut ranges = Vec::new();
    for item in list.split(',') {
        ranges.push(parse_item(item)?);
    }
    Some(merge_ranges(ranges))
}

struct CutBuilder {
    delimiter: u8,
    delimiter_seen: bool,
    fields: Option<Vec<FieldRange>>,
}

impl CutBuilder {
    fn new() -> Self {
        Self {
            delimiter: b'\t',
            delimiter_seen: false,
            fields: None,
        }
    }

    fn set_delimiter(&mut self, value: &str) -> Option<()> {
        if self.delimiter_seen {
            return None;
        }
        let bytes = value.as_bytes();
        if bytes.len() != 1 {
            return None;
        }
        self.delimiter = bytes[0];
        self.delimiter_seen = true;
        Some(())
    }

    fn set_fields(&mut self, value: &str) -> Option<()> {
        if self.fields.is_some() {
            return None;
        }
        self.fields = Some(parse_field_list(value)?);
        Some(())
    }

    fn step(&mut self, args: &[String], index: &mut usize) -> Option<()> {
        let arg = args.get(*index)?;
        if arg == "-d" {
            self.set_delimiter(args.get(*index + 1)?)?;
            *index += 2;
        } else if arg == "-f" {
            self.set_fields(args.get(*index + 1)?)?;
            *index += 2;
        } else if let Some(value) = arg.strip_prefix("-d") {
            self.set_delimiter(value)?;
            *index += 1;
        } else if let Some(value) = arg.strip_prefix("-f") {
            self.set_fields(value)?;
            *index += 1;
        } else {
            return None;
        }
        Some(())
    }
}

fn parse_cut_args(args: &[String]) -> Option<(u8, Vec<FieldRange>)> {
    let mut builder = CutBuilder::new();
    let mut index = 0;
    while index < args.len() {
        builder.step(args, &mut index)?;
    }
    let fields = builder.fields?;
    Some((builder.delimiter, fields))
}

impl CommandAdapter for CutAdapter {
    fn name(&self) -> &'static str {
        "cut"
    }

    fn parse(&self, words: &[String]) -> CommandParse {
        if words.first().map(String::as_str) != Some("cut") {
            return CommandParse::Unsupported;
        }
        let Some((delimiter, fields)) = parse_cut_args(&words[1..]) else {
            return CommandParse::Unsupported;
        };
        CommandParse::Stage(StageOp::Project(ProjectSpec::Cut { delimiter, fields }))
    }
}

fn selected(fields: &[FieldRange], index: usize) -> bool {
    fields
        .iter()
        .any(|range| range.start <= index && index <= range.end)
}

/// `cut` field-selection operator.
pub struct CutOp {
    delimiter: u8,
    fields: Vec<FieldRange>,
    scratch: Vec<u8>,
    invalid_range: bool,
}

impl CutOp {
    /// Construct a cut operator.
    #[must_use]
    pub fn new(delimiter: u8, fields: Vec<FieldRange>) -> Self {
        let invalid_range =
            cfg!(target_os = "linux") && fields.iter().any(|range| range.start > range.end);
        Self {
            delimiter,
            fields,
            scratch: Vec::new(),
            invalid_range,
        }
    }

    fn select_line(&mut self, bytes: &[u8]) {
        self.scratch.clear();
        let mut emitted = false;
        for (offset, field) in bytes.split(|byte| *byte == self.delimiter).enumerate() {
            if selected(&self.fields, offset + 1) {
                if emitted {
                    self.scratch.push(self.delimiter);
                }
                self.scratch.extend_from_slice(field);
                emitted = true;
            }
        }
    }
}

impl Operator for CutOp {
    fn push(&mut self, record: Record<'_>, out: &mut dyn Emit) -> Result<Flow, OperatorError> {
        if self.invalid_range {
            // GNU cut rejects decreasing ranges before writing any output.
            return Ok(Flow::Continue);
        }
        if !record.bytes.contains(&self.delimiter) {
            // GNU cut appends a newline to an unterminated final line; BSD cut preserves it.
            let terminated = record.terminated || cfg!(target_os = "linux");
            out.emit(Record {
                bytes: record.bytes,
                terminated,
            })?;
            return Ok(Flow::Continue);
        }
        self.select_line(record.bytes);
        out.emit(Record {
            bytes: &self.scratch,
            terminated: true,
        })?;
        Ok(Flow::Continue)
    }

    fn finish(&mut self, _out: &mut dyn Emit) -> Result<(), OperatorError> {
        Ok(())
    }

    fn status(&self) -> i32 {
        i32::from(self.invalid_range)
    }
}
