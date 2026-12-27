//! Tier 1 `awk '{print $N}'` field projection adapter and operator.

use pipejoin_ir::{ProjectSpec, StageOp};

use crate::adapter::{CommandAdapter, CommandParse};
use crate::operator::{Emit, Flow, Operator, OperatorError, Record};

/// Exact `awk` adapter for print-field programs.
pub struct AwkAdapter;

fn is_blank(byte: u8) -> bool {
    byte == b' ' || byte == b'\t'
}

fn trim_blanks(text: &str) -> &str {
    text.trim_matches(|ch: char| ch == ' ' || ch == '\t')
}

fn parse_field_ref(part: &str) -> Option<usize> {
    let digits = part.strip_prefix('$')?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let value: usize = digits.parse().ok()?;
    (value >= 1).then_some(value)
}

fn parse_print_program(program: &str) -> Option<Vec<usize>> {
    let body = trim_blanks(program).strip_prefix('{')?.strip_suffix('}')?;
    let body = trim_blanks(body);
    let rest = body.strip_prefix("print")?;
    if !rest.starts_with([' ', '\t']) {
        return None;
    }
    let mut fields = Vec::new();
    for part in rest.split(',') {
        fields.push(parse_field_ref(trim_blanks(part))?);
    }
    (!fields.is_empty()).then_some(fields)
}

impl CommandAdapter for AwkAdapter {
    fn name(&self) -> &'static str {
        "awk"
    }

    fn parse(&self, words: &[String]) -> CommandParse {
        if words.first().map(String::as_str) != Some("awk") || words.len() != 2 {
            return CommandParse::Unsupported;
        }
        let Some(fields) = parse_print_program(&words[1]) else {
            return CommandParse::Unsupported;
        };
        CommandParse::Stage(StageOp::Project(ProjectSpec::AwkPrint { fields }))
    }
}

fn split_fields(bytes: &[u8], offsets: &mut Vec<(usize, usize)>) {
    offsets.clear();
    let mut index = 0;
    while index < bytes.len() {
        while index < bytes.len() && is_blank(bytes[index]) {
            index += 1;
        }
        if index >= bytes.len() {
            break;
        }
        let start = index;
        while index < bytes.len() && !is_blank(bytes[index]) {
            index += 1;
        }
        offsets.push((start, index));
    }
}

/// Default-whitespace `awk` field print operator.
pub struct AwkPrintOp {
    fields: Vec<usize>,
    offsets: Vec<(usize, usize)>,
    scratch: Vec<u8>,
}

impl AwkPrintOp {
    /// Construct a print-field operator.
    #[must_use]
    pub fn new(fields: Vec<usize>) -> Self {
        Self {
            fields,
            offsets: Vec::new(),
            scratch: Vec::new(),
        }
    }
}

impl Operator for AwkPrintOp {
    fn push(&mut self, record: Record<'_>, out: &mut dyn Emit) -> Result<Flow, OperatorError> {
        split_fields(record.bytes, &mut self.offsets);
        self.scratch.clear();
        for (position, &field) in self.fields.iter().enumerate() {
            if position > 0 {
                self.scratch.push(b' ');
            }
            let bounds = field
                .checked_sub(1)
                .and_then(|index| self.offsets.get(index).copied());
            if let Some((start, end)) = bounds {
                self.scratch.extend_from_slice(&record.bytes[start..end]);
            }
        }
        out.emit(Record {
            bytes: &self.scratch,
            terminated: true,
        })?;
        Ok(Flow::Continue)
    }

    fn finish(&mut self, _out: &mut dyn Emit) -> Result<(), OperatorError> {
        Ok(())
    }
}
