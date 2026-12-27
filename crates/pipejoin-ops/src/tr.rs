//! `tr` byte translator/delete/squeeze: adapter, byte-set parser, operator, tests.

use pipejoin_ir::{StageOp, TrMode, TrSpec};

use crate::adapter::{CommandAdapter, CommandParse};
use crate::operator::{Emit, Flow, Operator, OperatorError, Record};

/// Exact `tr` adapter for `SET1 SET2`, `-d SET1`, and `-s SET1`.
pub struct TrAdapter;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SetToken {
    Byte(u8),
    Dash,
}

fn is_option_like(word: &str) -> bool {
    word.starts_with('-') && word != "-"
}

fn parse_escape(bytes: &[u8], index: usize) -> Option<(SetToken, usize)> {
    match bytes.get(index)? {
        b'\\' => Some((SetToken::Byte(b'\\'), index + 1)),
        b'n' => Some((SetToken::Byte(b'\n'), index + 1)),
        b't' => Some((SetToken::Byte(b'\t'), index + 1)),
        b'r' => Some((SetToken::Byte(b'\r'), index + 1)),
        b'0'..=b'7' => {
            let mut value: u32 = 0;
            let mut next = index;
            while next < bytes.len() && next < index + 3 {
                let byte = bytes[next];
                let Some(digit) = (b'0'..=b'7').contains(&byte).then(|| byte - b'0') else {
                    break;
                };
                value = value * 8 + u32::from(digit);
                next += 1;
            }
            let byte = u8::try_from(value).ok()?;
            Some((SetToken::Byte(byte), next))
        }
        _ => None,
    }
}

fn tokenize_set(text: &str) -> Option<Vec<SetToken>> {
    let bytes = text.as_bytes();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\\' {
            let (token, next) = parse_escape(bytes, index + 1)?;
            tokens.push(token);
            index = next;
        } else {
            tokens.push(if byte == b'-' {
                SetToken::Dash
            } else {
                SetToken::Byte(byte)
            });
            index += 1;
        }
    }
    Some(tokens)
}

fn expand_set(tokens: &[SetToken]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
        match tokens[index] {
            SetToken::Dash => {
                out.push(b'-');
                index += 1;
            }
            SetToken::Byte(start) => {
                let range = index + 2 < tokens.len() && tokens[index + 1] == SetToken::Dash;
                if !range {
                    out.push(start);
                    index += 1;
                    continue;
                }
                let SetToken::Byte(end) = tokens[index + 2] else {
                    return None;
                };
                if start > end {
                    return None;
                }
                for value in start..=end {
                    out.push(value);
                }
                index += 3;
            }
        }
    }
    Some(out)
}

fn has_posix_class(text: &str) -> bool {
    text.as_bytes()
        .windows(2)
        .any(|pair| pair[0] == b'[' && matches!(pair[1], b':' | b'=' | b'.'))
}

fn has_repeat_expression(text: &str) -> bool {
    let bytes = text.as_bytes();
    for index in 0..bytes.len() {
        if bytes[index] == b'['
            && bytes.get(index + 2) == Some(&b'*')
            && bytes[index + 3..].contains(&b']')
        {
            return true;
        }
    }
    false
}

fn parse_set(text: &str) -> Option<Vec<u8>> {
    if has_posix_class(text) || has_repeat_expression(text) {
        return None;
    }
    let tokens = tokenize_set(text)?;
    expand_set(&tokens)
}

fn parse_unary(mode: TrMode, set: &str) -> Option<TrSpec> {
    if is_option_like(set) {
        return None;
    }
    let set1 = parse_set(set)?;
    Some(TrSpec {
        mode,
        set1,
        set2: Vec::new(),
    })
}

fn parse_translate(set1: &str, set2: &str) -> Option<TrSpec> {
    if is_option_like(set1) {
        return None;
    }
    let set1 = parse_set(set1)?;
    let set2 = parse_set(set2)?;
    if set2.is_empty() {
        return None;
    }
    Some(TrSpec {
        mode: TrMode::Translate,
        set1,
        set2,
    })
}

impl CommandAdapter for TrAdapter {
    fn name(&self) -> &'static str {
        "tr"
    }

    fn parse(&self, words: &[String]) -> CommandParse {
        if words.first().map(String::as_str) != Some("tr") {
            return CommandParse::Unsupported;
        }
        let spec = match &words[1..] {
            [flag, set] if flag == "-d" => parse_unary(TrMode::Delete, set),
            [flag, set] if flag == "-s" => parse_unary(TrMode::Squeeze, set),
            [set1, set2] => parse_translate(set1, set2),
            _ => None,
        };
        spec.map_or(CommandParse::Unsupported, |spec| {
            CommandParse::Stage(StageOp::Map(spec))
        })
    }
}

fn membership(set: &[u8]) -> [bool; 256] {
    let mut table = [false; 256];
    for &byte in set {
        table[usize::from(byte)] = true;
    }
    table
}

fn translation_map(spec: &TrSpec) -> Result<[u8; 256], OperatorError> {
    let Some(&last) = spec.set2.last() else {
        return Err(OperatorError::Message("empty tr SET2".to_owned()));
    };
    let mut map = std::array::from_fn(|index| u8::try_from(index).unwrap_or(0));
    for (index, &from) in spec.set1.iter().enumerate() {
        let to = spec.set2.get(index).copied().unwrap_or(last);
        map[usize::from(from)] = to;
    }
    Ok(map)
}

/// Streaming `tr` operator with byte-accurate record re-splitting.
pub struct TrOp {
    mode: TrMode,
    map: [u8; 256],
    member: [bool; 256],
    last: Option<u8>,
    pending: Vec<u8>,
}

impl TrOp {
    /// Construct a `tr` operator from an expanded spec.
    pub fn new(spec: &TrSpec) -> Result<Self, OperatorError> {
        let map = if spec.mode == TrMode::Translate {
            translation_map(spec)?
        } else {
            [0; 256]
        };
        Ok(Self {
            mode: spec.mode,
            map,
            member: membership(&spec.set1),
            last: None,
            pending: Vec::new(),
        })
    }

    fn output_byte(&mut self, byte: u8, out: &mut dyn Emit) -> Result<(), OperatorError> {
        if byte == b'\n' {
            out.emit(Record {
                bytes: &self.pending,
                terminated: true,
            })?;
            self.pending.clear();
        } else {
            self.pending.push(byte);
        }
        Ok(())
    }

    fn push_translate(
        &mut self,
        record: Record<'_>,
        out: &mut dyn Emit,
    ) -> Result<(), OperatorError> {
        for &byte in record.bytes {
            self.output_byte(self.map[usize::from(byte)], out)?;
        }
        if record.terminated {
            self.output_byte(self.map[usize::from(b'\n')], out)?;
        }
        Ok(())
    }

    fn push_delete(&mut self, record: Record<'_>, out: &mut dyn Emit) -> Result<(), OperatorError> {
        for &byte in record.bytes {
            if !self.member[usize::from(byte)] {
                self.output_byte(byte, out)?;
            }
        }
        if record.terminated && !self.member[usize::from(b'\n')] {
            self.output_byte(b'\n', out)?;
        }
        Ok(())
    }

    fn push_squeeze(
        &mut self,
        record: Record<'_>,
        out: &mut dyn Emit,
    ) -> Result<(), OperatorError> {
        let bytes = record
            .bytes
            .iter()
            .copied()
            .chain(record.terminated.then_some(b'\n'));
        for byte in bytes {
            if self.member[usize::from(byte)] && self.last == Some(byte) {
                continue;
            }
            self.last = Some(byte);
            self.output_byte(byte, out)?;
        }
        Ok(())
    }
}

impl Operator for TrOp {
    fn push(&mut self, record: Record<'_>, out: &mut dyn Emit) -> Result<Flow, OperatorError> {
        match self.mode {
            TrMode::Translate => self.push_translate(record, out)?,
            TrMode::Delete => self.push_delete(record, out)?,
            TrMode::Squeeze => self.push_squeeze(record, out)?,
        }
        Ok(Flow::Continue)
    }

    fn finish(&mut self, out: &mut dyn Emit) -> Result<(), OperatorError> {
        if !self.pending.is_empty() {
            out.emit(Record {
                bytes: &self.pending,
                terminated: false,
            })?;
            self.pending.clear();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_spec(mode: TrMode, set1: &str, set2: &str) -> TrSpec {
        TrSpec {
            mode,
            set1: parse_set(set1).expect("set1"),
            set2: if mode == TrMode::Translate {
                parse_set(set2).expect("set2")
            } else {
                Vec::new()
            },
        }
    }

    fn expect_sets(cases: &[(&str, &[u8])]) {
        for (input, expected) in cases {
            assert_eq!(parse_set(input).as_deref(), Some(*expected), "{input}");
        }
    }

    fn reject_sets(inputs: &[&str]) {
        for input in inputs {
            assert_eq!(parse_set(input), None, "{input}");
        }
    }

    #[test]
    fn set_parser_accepts_supported_syntax() {
        let alphabet: Vec<u8> = (b'a'..=b'z').collect();
        let lower_octal: Vec<u8> = (b'A'..=b'C').collect();
        expect_sets(&[
            ("a-z", &alphabet),
            (r"\101-\103", &lower_octal),
            (r"\n\t\r\\", b"\n\t\r\\"),
            (r"\000", &[0]),
            (r"\1", &[1]),
            (r"\12", &[10]),
            ("a-", b"a-"),
            ("-a", b"-a"),
            ("a-c-e", b"abc-e"),
        ]);
    }

    #[test]
    fn set_parser_rejects_unsupported_syntax() {
        reject_sets(&["c-a", r"\400", r"\410", r"\x41", r"\a", "a--", "abc\\"]);
    }

    #[test]
    fn adapter_accepts_supported_forms() {
        let adapter = TrAdapter;
        let words = |items: &[&str]| items.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        for argv in [
            &["tr", "abc", "xyz"][..],
            &["tr", "-d", "abc"],
            &["tr", "-s", "a-z"],
            &["tr", "abc", "-x"],
            &["tr", "-", "x"],
        ] {
            assert!(
                matches!(
                    adapter.parse(&words(argv)),
                    CommandParse::Stage(StageOp::Map(_))
                ),
                "{argv:?}"
            );
        }
    }

    #[test]
    fn adapter_rejects_unsupported_forms() {
        let adapter = TrAdapter;
        let words = |items: &[&str]| items.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        for argv in [
            &["tr", "-ds", "a"][..],
            &["tr", "-c", "a"],
            &["tr", "-C", "a"],
            &["tr", "a", "x", "y"],
            &["tr", "-d", "-a"],
            &["tr", "[:space:]", "x"],
            &["tr", "[=a=]", "x"],
            &["tr", "[.a.]", "x"],
            &["tr", "abcd", "[]*]"],
            &["tr", "abc", "[x*]y"],
            &["tr", "abc", "[b*0]"],
            &["tr", "abc", ""],
            &["tr", "--", "a", "x"],
            &["tr", "a"],
        ] {
            assert_eq!(
                adapter.parse(&words(argv)),
                CommandParse::Unsupported,
                "{argv:?}"
            );
        }
    }

    #[test]
    fn translation_map_last_duplicate_wins_and_pads() {
        let duplicate = make_spec(TrMode::Translate, "aa", "XY");
        let map = translation_map(&duplicate).expect("map");
        assert_eq!(map[usize::from(b'a')], b'Y');
        let padded = translation_map(&make_spec(TrMode::Translate, "abc", "x")).expect("map");
        assert_eq!(padded[usize::from(b'b')], b'x');
        assert_eq!(padded[usize::from(b'c')], b'x');
        let nul_pad = translation_map(&make_spec(TrMode::Translate, "ab", r"x\000")).expect("map");
        assert_eq!(nul_pad[usize::from(b'a')], b'x');
        assert_eq!(nul_pad[usize::from(b'b')], 0);
    }
}
