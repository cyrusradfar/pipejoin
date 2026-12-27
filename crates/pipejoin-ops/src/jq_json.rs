//! JSON values parsed with `simd-json` validation, preserving key order and number lexemes.

use crate::jq_number::format_number;

/// JSON value with raw number lexemes and insertion-ordered unique keys.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum JValue {
    Null,
    Bool(bool),
    Number(Vec<u8>),
    String(String),
    Array(Vec<Self>),
    Object(Vec<(String, Self)>),
}

type Members = Vec<(String, JValue)>;

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
    jq_extension: bool,
}

fn number_outside_simd_range(raw: &[u8]) -> bool {
    let exponent_pos = raw.iter().position(|byte| matches!(byte, b'e' | b'E'));
    let mantissa = exponent_pos.map_or(raw, |pos| &raw[..pos]);
    let mantissa_digits = mantissa.iter().filter(|byte| byte.is_ascii_digit()).count();
    if mantissa_digits > 18 {
        return true;
    }
    let Some(pos) = exponent_pos else {
        return false;
    };
    let mut rest = &raw[pos + 1..];
    if rest
        .first()
        .is_some_and(|first| matches!(first, b'+' | b'-'))
    {
        rest = &rest[1..];
    }
    let Ok(text) = std::str::from_utf8(rest) else {
        return false;
    };
    let Ok(exponent) = text.parse::<i64>() else {
        return true;
    };
    !(-323..=308).contains(&exponent)
}

fn hex_value(byte: u8) -> Option<u16> {
    match byte {
        b'0'..=b'9' => Some(u16::from(byte - b'0')),
        b'a'..=b'f' => Some(u16::from(byte - b'a' + 10)),
        b'A'..=b'F' => Some(u16::from(byte - b'A' + 10)),
        _ => None,
    }
}

fn append_char(out: &mut Vec<u8>, code: u32) -> Result<(), ()> {
    let ch = char::from_u32(code).ok_or(())?;
    let mut buf = [0_u8; 4];
    out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
    Ok(())
}

impl<'a> Parser<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            pos: 0,
            jq_extension: false,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn next(&mut self) -> Result<u8, ()> {
        let byte = *self.bytes.get(self.pos).ok_or(())?;
        self.pos += 1;
        Ok(byte)
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn expect(&mut self, expected: u8) -> Result<(), ()> {
        if self.next()? == expected {
            Ok(())
        } else {
            Err(())
        }
    }

    fn read_hex4(&mut self) -> Result<u16, ()> {
        let mut value = 0_u16;
        for _ in 0..4 {
            value = (value << 4) | hex_value(self.next()?).ok_or(())?;
        }
        Ok(value)
    }

    fn parse_unicode_escape(&mut self, out: &mut Vec<u8>) -> Result<(), ()> {
        let first = self.read_hex4()?;
        match first {
            0xD800..=0xDBFF => {
                self.expect(b'\\')?;
                self.expect(b'u')?;
                let second = self.read_hex4()?;
                if !(0xDC00..=0xDFFF).contains(&second) {
                    return Err(());
                }
                let code =
                    0x1_0000 + ((u32::from(first) - 0xD800) << 10) + (u32::from(second) - 0xDC00);
                append_char(out, code)
            }
            0xDC00..=0xDFFF => {
                self.jq_extension = true;
                append_char(out, 0xFFFD)
            }
            _ => append_char(out, u32::from(first)),
        }
    }

    fn parse_escape(&mut self, out: &mut Vec<u8>) -> Result<(), ()> {
        match self.next()? {
            b'"' => out.push(b'"'),
            b'\\' => out.push(b'\\'),
            b'/' => out.push(b'/'),
            b'b' => out.push(0x08),
            b'f' => out.push(0x0C),
            b'n' => out.push(b'\n'),
            b'r' => out.push(b'\r'),
            b't' => out.push(b'\t'),
            b'u' => self.parse_unicode_escape(out)?,
            _ => return Err(()),
        }
        Ok(())
    }

    fn parse_string(&mut self) -> Result<String, ()> {
        self.expect(b'"')?;
        let mut out = Vec::new();
        loop {
            match self.next()? {
                b'"' => break,
                b'\\' => self.parse_escape(&mut out)?,
                byte if byte < 0x20 => return Err(()),
                byte => out.push(byte),
            }
        }
        String::from_utf8(out).map_err(|_| ())
    }

    fn scan_digits(&mut self) -> usize {
        let start = self.pos;
        while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            self.pos += 1;
        }
        self.pos - start
    }

    fn parse_number(&mut self) -> Result<JValue, ()> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.next()? {
            b'0' => {
                if self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
                    return Err(());
                }
            }
            b'1'..=b'9' => {
                self.scan_digits();
            }
            _ => return Err(()),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if self.scan_digits() == 0 {
                return Err(());
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if self.scan_digits() == 0 {
                return Err(());
            }
        }
        let raw = self.bytes[start..self.pos].to_vec();
        self.jq_extension |= number_outside_simd_range(&raw);
        Ok(JValue::Number(raw))
    }

    fn parse_literal(&mut self, text: &[u8], value: JValue) -> Result<JValue, ()> {
        if self.bytes.get(self.pos..self.pos + text.len()) != Some(text) {
            return Err(());
        }
        self.pos += text.len();
        Ok(value)
    }

    fn insert_member(members: &mut Members, key: String, value: JValue) {
        if let Some((_, existing)) = members.iter_mut().find(|(name, _)| *name == key) {
            *existing = value;
        } else {
            members.push((key, value));
        }
    }

    fn parse_object(&mut self) -> Result<JValue, ()> {
        self.expect(b'{')?;
        let mut members = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JValue::Object(members));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            self.expect(b':')?;
            self.skip_ws();
            let value = self.parse_value()?;
            Self::insert_member(&mut members, key, value);
            self.skip_ws();
            match self.next()? {
                b',' => {}
                b'}' => return Ok(JValue::Object(members)),
                _ => return Err(()),
            }
        }
    }

    fn parse_array(&mut self) -> Result<JValue, ()> {
        self.expect(b'[')?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JValue::Array(items));
        }
        loop {
            self.skip_ws();
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.next()? {
                b',' => {}
                b']' => return Ok(JValue::Array(items)),
                _ => return Err(()),
            }
        }
    }

    fn parse_value(&mut self) -> Result<JValue, ()> {
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(JValue::String),
            Some(b't') => self.parse_literal(b"true", JValue::Bool(true)),
            Some(b'f') => self.parse_literal(b"false", JValue::Bool(false)),
            Some(b'n') => self.parse_literal(b"null", JValue::Null),
            Some(_) => self.parse_number(),
            None => Err(()),
        }
    }
}

fn validate_simd_json(slice: &[u8]) -> bool {
    let mut copy = slice.to_vec();
    simd_json::to_tape(&mut copy).is_ok()
}

/// Parse one strict JSON value, validated with `simd-json`.
pub(crate) fn parse_json(slice: &[u8]) -> Result<JValue, ()> {
    let simd_ok = validate_simd_json(slice);
    let mut parser = Parser::new(slice);
    let value = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos != slice.len() {
        return Err(());
    }
    if simd_ok || parser.jq_extension {
        Ok(value)
    } else {
        Err(())
    }
}

fn is_json_ws(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r')
}

fn scan_string(bytes: &[u8], eof: bool) -> Result<Option<usize>, ()> {
    let mut index = 1;
    let mut escaped = false;
    while let Some(&byte) = bytes.get(index) {
        index += 1;
        if escaped {
            escaped = false;
        } else if byte == b'\\' {
            escaped = true;
        } else if byte == b'"' {
            return Ok(Some(index));
        }
    }
    if eof { Err(()) } else { Ok(None) }
}

fn scan_container(bytes: &[u8], eof: bool) -> Result<Option<usize>, ()> {
    let mut depth = 0_i32;
    let mut in_string = false;
    let mut escaped = false;
    for (index, &byte) in bytes.iter().enumerate() {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth -= 1;
                if depth == 0 {
                    return Ok(Some(index + 1));
                }
            }
            _ => {}
        }
    }
    if eof { Err(()) } else { Ok(None) }
}

fn scan_token(bytes: &[u8], eof: bool) -> Option<usize> {
    for (index, &byte) in bytes.iter().enumerate() {
        if is_json_ws(byte) || matches!(byte, b'{' | b'}' | b'[' | b']' | b'"') {
            return Some(index.max(1));
        }
    }
    if eof { Some(bytes.len()) } else { None }
}

/// Find the end of the next top-level JSON value in a streaming buffer.
pub(crate) fn find_value_end(bytes: &[u8], eof: bool) -> Result<Option<usize>, ()> {
    match bytes.first() {
        Some(b'{' | b'[') => scan_container(bytes, eof),
        Some(b'"') => scan_string(bytes, eof),
        Some(_) => Ok(scan_token(bytes, eof)),
        None => Ok(None),
    }
}

/// Whether a byte is JSON whitespace.
pub(crate) fn is_whitespace(byte: u8) -> bool {
    is_json_ws(byte)
}

/// Select a simple object path; `null` stands in for missing keys or null values.
pub(crate) fn select_path(value: JValue, path: &[String]) -> Result<JValue, ()> {
    let mut current = value;
    for key in path {
        current = match current {
            JValue::Null => JValue::Null,
            JValue::Object(members) => members
                .into_iter()
                .find(|(name, _)| name == key)
                .map_or(JValue::Null, |(_, value)| value),
            _ => return Err(()),
        };
    }
    Ok(current)
}

fn push_spaces(out: &mut Vec<u8>, count: usize) {
    out.extend(std::iter::repeat_n(b' ', count));
}

fn write_unicode_escape(code: u32, out: &mut Vec<u8>) {
    let text = format!("\\u{code:04x}");
    out.extend_from_slice(text.as_bytes());
}

fn write_escaped_char(ch: char, out: &mut Vec<u8>) {
    match ch {
        '"' => out.extend_from_slice(b"\\\""),
        '\\' => out.extend_from_slice(b"\\\\"),
        '\u{08}' => out.extend_from_slice(b"\\b"),
        '\u{0c}' => out.extend_from_slice(b"\\f"),
        '\n' => out.extend_from_slice(b"\\n"),
        '\r' => out.extend_from_slice(b"\\r"),
        '\t' => out.extend_from_slice(b"\\t"),
        control if u32::from(control) < 0x20 || control == '\u{7f}' => {
            write_unicode_escape(u32::from(control), out);
        }
        other => {
            let mut buf = [0_u8; 4];
            out.extend_from_slice(other.encode_utf8(&mut buf).as_bytes());
        }
    }
}

fn write_json_string(text: &str, out: &mut Vec<u8>) {
    out.push(b'"');
    for ch in text.chars() {
        write_escaped_char(ch, out);
    }
    out.push(b'"');
}

fn write_array(items: &[JValue], indent: usize, out: &mut Vec<u8>) -> Result<(), ()> {
    if items.is_empty() {
        out.extend_from_slice(b"[]");
        return Ok(());
    }
    out.extend_from_slice(b"[\n");
    let child = indent + 2;
    for (index, item) in items.iter().enumerate() {
        push_spaces(out, child);
        write_pretty(item, child, out)?;
        if index + 1 < items.len() {
            out.push(b',');
        }
        out.push(b'\n');
    }
    push_spaces(out, indent);
    out.push(b']');
    Ok(())
}

fn write_object(members: &[(String, JValue)], indent: usize, out: &mut Vec<u8>) -> Result<(), ()> {
    if members.is_empty() {
        out.extend_from_slice(b"{}");
        return Ok(());
    }
    out.extend_from_slice(b"{\n");
    let child = indent + 2;
    for (index, (key, value)) in members.iter().enumerate() {
        push_spaces(out, child);
        write_json_string(key, out);
        out.extend_from_slice(b": ");
        write_pretty(value, child, out)?;
        if index + 1 < members.len() {
            out.push(b',');
        }
        out.push(b'\n');
    }
    push_spaces(out, indent);
    out.push(b'}');
    Ok(())
}

fn write_pretty(value: &JValue, indent: usize, out: &mut Vec<u8>) -> Result<(), ()> {
    match value {
        JValue::Null => out.extend_from_slice(b"null"),
        JValue::Bool(true) => out.extend_from_slice(b"true"),
        JValue::Bool(false) => out.extend_from_slice(b"false"),
        JValue::Number(raw) => {
            let text = format_number(raw).ok_or(())?;
            out.extend_from_slice(text.as_bytes());
        }
        JValue::String(text) => write_json_string(text, out),
        JValue::Array(items) => write_array(items, indent, out)?,
        JValue::Object(members) => write_object(members, indent, out)?,
    }
    Ok(())
}

/// Render a jq `-r` result (raw string or pretty JSON) plus trailing newline.
pub(crate) fn render_result(value: &JValue, out: &mut Vec<u8>) -> Result<(), ()> {
    match value {
        JValue::String(text) => out.extend_from_slice(text.as_bytes()),
        other => write_pretty(other, 0, out)?,
    }
    out.push(b'\n');
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> JValue {
        parse_json(text.as_bytes()).expect("parse")
    }

    #[test]
    fn parser_preserves_order_duplicates_and_lexemes() {
        let value = parse(r#"{"z":1.00,"a":2,"z":3}"#);
        assert_eq!(
            value,
            JValue::Object(vec![
                ("z".to_owned(), JValue::Number(b"3".to_vec())),
                ("a".to_owned(), JValue::Number(b"2".to_vec())),
            ])
        );
        let nested = parse(r#"{"a":{"b":1e3}}"#);
        let selected = select_path(nested, &["a".to_owned(), "b".to_owned()]).expect("select");
        assert_eq!(selected, JValue::Number(b"1e3".to_vec()));
    }

    #[test]
    fn parser_decodes_strings_and_rejects_invalid() {
        let value = parse(r#""x\n\t\u0041\u00e9\u0000\ud83d\ude00""#);
        assert_eq!(value, JValue::String("x\n\tA\u{e9}\0\u{1f600}".to_owned()));
        for bad in [
            "", "{", "{\"a\":}", "[1,]", "\"\\q\"", "tru", "01", ".5", "1.",
        ] {
            assert!(parse_json(bad.as_bytes()).is_err(), "{bad}");
        }
        assert_eq!(parse_json(b"1e309"), Ok(JValue::Number(b"1e309".to_vec())));
        assert_eq!(
            parse_json(br#""\udc00""#),
            Ok(JValue::String("\u{fffd}".to_owned()))
        );
        assert!(parse_json(br#""\ud800""#).is_err());
    }

    #[test]
    fn rendering_matches_jq_layout_and_escaping() {
        let value = parse(r#"{"a":{"b":[1.00,true,null,"x\ny"],"c":{}}}"#);
        let selected = select_path(value, &["a".to_owned()]).expect("select");
        let mut out = Vec::new();
        render_result(&selected, &mut out).expect("render");
        let expected = b"{\n  \"b\": [\n    1.00,\n    true,\n    null,\n    \"x\\ny\"\n  ],\n  \"c\": {}\n}\n";
        assert_eq!(out, expected);
    }

    #[test]
    fn value_end_scanner_handles_concatenated_and_incomplete() {
        let data = br#"{"a":[1,2]}{"b":"}"} 42"#;
        let mut offset = 0;
        let mut ends = Vec::new();
        while offset < data.len() {
            while offset < data.len() && is_whitespace(data[offset]) {
                offset += 1;
            }
            if offset >= data.len() {
                break;
            }
            let end = find_value_end(&data[offset..], true)
                .expect("scan")
                .expect("end");
            ends.push(std::str::from_utf8(&data[offset..offset + end]).expect("utf8"));
            offset += end;
        }
        assert_eq!(ends, vec![r#"{"a":[1,2]}"#, r#"{"b":"}"}"#, "42"]);
        assert_eq!(find_value_end(br#"{"a":[1"#, false), Ok(None));
        assert_eq!(find_value_end(br#"{"a":[1"#, true), Err(()));
        assert_eq!(find_value_end(b"1", false), Ok(None));
        assert_eq!(find_value_end(b"1", true), Ok(Some(1)));
    }
}
