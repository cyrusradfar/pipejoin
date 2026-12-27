//! Tier 1 `awk '{print $N}'` field projection adapter and operator.

use pipejoin_ir::{AggregateSpec, ProjectSpec, StageOp};

use crate::adapter::{CommandAdapter, CommandParse};
use crate::operator::{Emit, Flow, Operator, OperatorError, Record};

/// Exact `awk` adapter for print-field and numeric-sum programs.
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

fn trim_whitespace(text: &str) -> &str {
    text.trim_matches(|ch: char| ch.is_ascii_whitespace())
}

fn valid_identifier(text: &str) -> bool {
    const RESERVED: &[&str] = &[
        "BEGIN", "END", "function", "func", "if", "else", "while", "for", "do", "break",
        "continue", "next", "nextfile", "exit", "return", "delete", "in", "getline", "print",
        "printf",
    ];
    let mut bytes = text.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return false;
    }
    if !bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_') {
        return false;
    }
    !RESERVED.contains(&text)
}

fn parse_sum_actions(first_body: &str, second_body: &str) -> Option<usize> {
    let (lhs, rhs) = first_body.split_once("+=")?;
    let variable = trim_whitespace(lhs);
    if !valid_identifier(variable) {
        return None;
    }
    let field = parse_field_ref(trim_whitespace(rhs))?;
    let printed = second_body.strip_prefix("print")?;
    if !printed.starts_with(|ch: char| ch.is_ascii_whitespace()) {
        return None;
    }
    if trim_whitespace(printed) != variable {
        return None;
    }
    Some(field)
}

fn parse_sum_program(program: &str) -> Option<usize> {
    let trimmed = trim_whitespace(program);
    let after_open = trimmed.strip_prefix('{')?;
    let close = after_open.find('}')?;
    let first_body = trim_whitespace(&after_open[..close]);
    let rest = trim_whitespace(&after_open[close + 1..]);
    let rest = rest.strip_prefix("END")?;
    let rest = trim_whitespace(rest);
    let second_body = rest.strip_prefix('{')?.strip_suffix('}')?;
    parse_sum_actions(first_body, trim_whitespace(second_body))
}

impl CommandAdapter for AwkAdapter {
    fn name(&self) -> &'static str {
        "awk"
    }

    fn parse(&self, words: &[String]) -> CommandParse {
        if words.first().map(String::as_str) != Some("awk") || words.len() != 2 {
            return CommandParse::Unsupported;
        }
        if let Some(fields) = parse_print_program(&words[1]) {
            return CommandParse::Stage(StageOp::Project(ProjectSpec::AwkPrint { fields }));
        }
        let Some(field) = parse_sum_program(&words[1]) else {
            return CommandParse::Unsupported;
        };
        CommandParse::Stage(StageOp::Aggregate(AggregateSpec::AwkSum { field }))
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

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(words: &[&str]) -> CommandParse {
        let owned: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
        AwkAdapter.parse(&owned)
    }

    #[test]
    fn sum_program_forms_are_recognized() {
        for (program, field) in [
            ("{s += $1} END {print s}", 1),
            ("{ s += $2 } END { print s }", 2),
            ("{\n\ttotal += $12\n} END { print total }", 12),
            ("{a_1 += $3}END{print a_1}", 3),
        ] {
            assert_eq!(
                parse(&["awk", program]),
                CommandParse::Stage(StageOp::Aggregate(AggregateSpec::AwkSum { field })),
                "{program}"
            );
        }
    }

    #[test]
    fn sum_program_rejects_unsupported_forms() {
        for program in [
            "{s += $0} END {print s}",
            "{s += $1} END {print t}",
            "{s += $1 + 1} END {print s}",
            "{s += $1} {print s}",
            "BEGIN {s += $1} END {print s}",
            "{s += $1} END {printf s}",
            "{s = $1} END {print s}",
            "{print += $1} END {print print}",
            "{s += $ 1} END {print s}",
            "{s += $1} END {print s} extra",
            "{s += $1} END {print s",
            "-v x=1 {s += $1} END {print s}",
        ] {
            assert_eq!(
                parse(&["awk", program]),
                CommandParse::Unsupported,
                "{program}"
            );
        }
    }
}
