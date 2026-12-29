//! JSON values parsed with `simd-json` validation, preserving key order and number lexemes.

use crate::jq_number::{format_infinity, format_number};

/// jq numeric special literals preserved as numbers for path semantics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SpecialNumber {
    Nan,
    Infinity,
    NegativeInfinity,
}

/// JSON value with raw number lexemes and insertion-ordered unique keys.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum JValue {
    Null,
    Bool(bool),
    Number(Vec<u8>),
    SpecialNumber(SpecialNumber),
    String(String),
    Array(Vec<Self>),
    Object(Vec<(String, Self)>),
}

type Members = Vec<(String, JValue)>;

/// Host jq 1.7.1 parser-stack limit in stack slots.
pub(crate) const JQ_MAX_PARSING_DEPTH: usize = 256;

/// Parser-stack slot counter shared by JSON parsing and streaming scanners.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct DepthCounter {
    slots: usize,
}

impl DepthCounter {
    /// Fresh counter at zero stack slots.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Reserve one container slot, rejecting before push at the depth limit.
    pub(crate) fn push_container(&mut self) -> Result<(), ()> {
        if self.slots >= JQ_MAX_PARSING_DEPTH {
            return Err(());
        }
        self.slots += 1;
        Ok(())
    }

    /// Release one container slot.
    pub(crate) fn pop_container(&mut self) {
        self.slots = self.slots.saturating_sub(1);
    }

    /// Reserve the object member key slot while its value is parsed.
    pub(crate) fn push_key(&mut self) {
        self.slots += 1;
    }

    /// Release the object member key slot.
    pub(crate) fn pop_key(&mut self) {
        self.slots = self.slots.saturating_sub(1);
    }
}

const EXT_LARGE_NUMBER: u8 = 1 << 0;
const EXT_LONE_SURROGATE: u8 = 1 << 1;
const EXT_INVALID_UTF8: u8 = 1 << 2;
const EXT_SPECIAL_NUMBER: u8 = 1 << 3;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct JqExtensions(u8);

impl JqExtensions {
    fn set(&mut self, flag: u8) {
        self.0 |= flag;
    }

    fn has(self, flag: u8) -> bool {
        self.0 & flag != 0
    }

    fn any(self) -> bool {
        self.0 != 0
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
    extensions: JqExtensions,
    large_number_spans: Vec<(usize, usize)>,
    special_number_spans: Vec<(usize, usize)>,
    depth: DepthCounter,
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

const REPLACEMENT_CHAR: char = '\u{fffd}';

fn is_continuation(byte: u8) -> bool {
    (0x80..=0xBF).contains(&byte)
}

fn push_replacement(out: &mut String, next: usize) -> (usize, bool) {
    out.push(REPLACEMENT_CHAR);
    (next, true)
}

fn decode_two(raw: &[u8], index: usize, out: &mut String) -> (usize, bool) {
    if raw.len() - index < 2 {
        return push_replacement(out, raw.len());
    }
    let lead = raw[index];
    let first = raw[index + 1];
    if !is_continuation(first) {
        return push_replacement(out, index + 1);
    }
    let code = (u32::from(lead & 0x1F) << 6) | u32::from(first & 0x3F);
    let Some(ch) = char::from_u32(code) else {
        return push_replacement(out, index + 2);
    };
    out.push(ch);
    (index + 2, false)
}

fn decode_three(raw: &[u8], index: usize, out: &mut String) -> (usize, bool) {
    if raw.len() - index < 3 {
        return push_replacement(out, raw.len());
    }
    let lead = raw[index];
    let first = raw[index + 1];
    if !is_continuation(first) {
        return push_replacement(out, index + 1);
    }
    let second = raw[index + 2];
    if !is_continuation(second) {
        return push_replacement(out, index + 2);
    }
    if (lead == 0xE0 && first < 0xA0) || (lead == 0xED && first > 0x9F) {
        return push_replacement(out, index + 3);
    }
    let code =
        (u32::from(lead & 0x0F) << 12) | (u32::from(first & 0x3F) << 6) | u32::from(second & 0x3F);
    let Some(ch) = char::from_u32(code) else {
        return push_replacement(out, index + 3);
    };
    out.push(ch);
    (index + 3, false)
}

fn decode_four(raw: &[u8], index: usize, out: &mut String) -> (usize, bool) {
    if raw.len() - index < 4 {
        return push_replacement(out, raw.len());
    }
    let lead = raw[index];
    let first = raw[index + 1];
    if !is_continuation(first) {
        return push_replacement(out, index + 1);
    }
    let second = raw[index + 2];
    if !is_continuation(second) {
        return push_replacement(out, index + 2);
    }
    let third = raw[index + 3];
    if !is_continuation(third) {
        return push_replacement(out, index + 3);
    }
    if (lead == 0xF0 && first < 0x90) || (lead == 0xF4 && first > 0x8F) {
        return push_replacement(out, index + 4);
    }
    let code = (u32::from(lead & 0x07) << 18)
        | (u32::from(first & 0x3F) << 12)
        | (u32::from(second & 0x3F) << 6)
        | u32::from(third & 0x3F);
    let Some(ch) = char::from_u32(code) else {
        return push_replacement(out, index + 4);
    };
    out.push(ch);
    (index + 4, false)
}

/// Decode raw string bytes with host jq 1.7.1's invalid UTF-8 replacement rules.
fn decode_jq_utf8(raw: &[u8]) -> (String, bool) {
    let mut out = String::new();
    let mut index = 0;
    let mut invalid = false;
    while index < raw.len() {
        let byte = raw[index];
        let (next, bad) = match byte {
            0x00..=0x7F => {
                out.push(char::from(byte));
                (index + 1, false)
            }
            0xC2..=0xDF => decode_two(raw, index, &mut out),
            0xE0..=0xEF => decode_three(raw, index, &mut out),
            0xF0..=0xF4 => decode_four(raw, index, &mut out),
            _ => push_replacement(&mut out, index + 1),
        };
        invalid |= bad;
        index = next;
    }
    (out, invalid)
}

fn hex4_at(bytes: &[u8], start: usize) -> Option<u16> {
    let slice = bytes.get(start..start + 4)?;
    let mut value = 0_u16;
    for &byte in slice {
        value = (value << 4) | hex_value(byte)?;
    }
    Some(value)
}

fn is_low_surrogate_escape(bytes: &[u8], index: usize) -> bool {
    if bytes.get(index) != Some(&b'\\') || bytes.get(index + 1) != Some(&b'u') {
        return false;
    }
    hex4_at(bytes, index + 2).is_some_and(|value| (0xDC00..=0xDFFF).contains(&value))
}

fn sanitize_lone_surrogates(bytes: &mut [u8]) {
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != b'\\' {
            index += 1;
            continue;
        }
        if bytes.get(index + 1) != Some(&b'u') {
            index += 2;
            continue;
        }
        let Some(value) = hex4_at(bytes, index + 2) else {
            index += 2;
            continue;
        };
        if (0xD800..=0xDBFF).contains(&value) {
            index += 6;
            if is_low_surrogate_escape(bytes, index) {
                index += 6;
            }
            continue;
        }
        if (0xDC00..=0xDFFF).contains(&value) && index + 6 <= bytes.len() {
            bytes[index + 2..index + 6].copy_from_slice(b"fffd");
        }
        index += 6;
    }
}

fn sanitize_number_spans(bytes: &mut [u8], spans: &[(usize, usize)]) {
    for &(start, end) in spans {
        if start < end && end <= bytes.len() {
            bytes[start] = b'0';
            for byte in &mut bytes[start + 1..end] {
                *byte = b' ';
            }
        }
    }
}

fn sanitize_for_simd(slice: &[u8], parser: &Parser<'_>) -> Vec<u8> {
    let mut bytes = slice.to_vec();
    if parser.extensions.has(EXT_INVALID_UTF8) {
        for byte in &mut bytes {
            if *byte >= 0x80 {
                *byte = b'?';
            }
        }
    }
    if parser.extensions.has(EXT_LONE_SURROGATE) {
        sanitize_lone_surrogates(&mut bytes);
    }
    if parser.extensions.has(EXT_LARGE_NUMBER) {
        sanitize_number_spans(&mut bytes, &parser.large_number_spans);
    }
    if parser.extensions.has(EXT_SPECIAL_NUMBER) {
        sanitize_number_spans(&mut bytes, &parser.special_number_spans);
    }
    bytes
}

impl<'a> Parser<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            pos: 0,
            extensions: JqExtensions::default(),
            large_number_spans: Vec::new(),
            special_number_spans: Vec::new(),
            depth: DepthCounter::new(),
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
                self.extensions.set(EXT_LONE_SURROGATE);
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
        let (text, invalid) = decode_jq_utf8(&out);
        if invalid {
            self.extensions.set(EXT_INVALID_UTF8);
        }
        Ok(text)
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
        let raw = &self.bytes[start..self.pos];
        if number_outside_simd_range(raw) {
            self.extensions.set(EXT_LARGE_NUMBER);
            self.large_number_spans.push((start, self.pos));
        }
        Ok(JValue::Number(raw.to_vec()))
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
        self.depth.push_container()?;
        self.expect(b'{')?;
        let value = self.parse_object_body();
        self.depth.pop_container();
        value
    }

    fn parse_object_body(&mut self) -> Result<JValue, ()> {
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
            let value = self.parse_member_value()?;
            Self::insert_member(&mut members, key, value);
            self.skip_ws();
            match self.next()? {
                b',' => {}
                b'}' => return Ok(JValue::Object(members)),
                _ => return Err(()),
            }
        }
    }

    fn parse_member_value(&mut self) -> Result<JValue, ()> {
        self.expect(b':')?;
        self.skip_ws();
        self.depth.push_key();
        let value = self.parse_value();
        self.depth.pop_key();
        value
    }

    fn parse_array(&mut self) -> Result<JValue, ()> {
        self.depth.push_container()?;
        self.expect(b'[')?;
        let value = self.parse_array_body();
        self.depth.pop_container();
        value
    }

    fn parse_array_body(&mut self) -> Result<JValue, ()> {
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

    fn special_literal_at(&self) -> Option<(SpecialNumber, usize)> {
        let bytes = &self.bytes[self.pos..];
        let (negative_sign, rest_start) = match bytes.first() {
            Some(b'+') => (false, 1),
            Some(b'-') => (true, 1),
            _ => (false, 0),
        };
        let rest = bytes.get(rest_start..)?;
        if rest.len() >= 3 && rest[..3].eq_ignore_ascii_case(b"nan") {
            let mut len = rest_start + 3;
            while bytes.get(len).is_some_and(u8::is_ascii_digit) {
                len += 1;
            }
            return Some((SpecialNumber::Nan, len));
        }
        let inf_len = if rest.len() >= 8 && rest[..8].eq_ignore_ascii_case(b"infinity") {
            8
        } else if rest.len() >= 3 && rest[..3].eq_ignore_ascii_case(b"inf") {
            3
        } else {
            return None;
        };
        let value = if negative_sign {
            SpecialNumber::NegativeInfinity
        } else {
            SpecialNumber::Infinity
        };
        Some((value, rest_start + inf_len))
    }

    fn parse_special(&mut self, value: SpecialNumber, len: usize) -> JValue {
        let start = self.pos;
        self.pos += len;
        self.extensions.set(EXT_SPECIAL_NUMBER);
        self.special_number_spans.push((start, self.pos));
        JValue::SpecialNumber(value)
    }

    fn parse_value(&mut self) -> Result<JValue, ()> {
        if let Some((value, len)) = self.special_literal_at() {
            return Ok(self.parse_special(value, len));
        }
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

/// Parse one strict JSON value, validated with `simd-json` plus jq extensions.
pub(crate) fn parse_json(slice: &[u8]) -> Result<JValue, ()> {
    let simd_ok = validate_simd_json(slice);
    let mut parser = Parser::new(slice);
    let value = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos != slice.len() {
        return Err(());
    }
    if simd_ok {
        return Ok(value);
    }
    if !parser.extensions.any() {
        return Err(());
    }
    let sanitized = sanitize_for_simd(slice, &parser);
    if validate_simd_json(&sanitized) {
        Ok(value)
    } else {
        Err(())
    }
}

fn is_json_ws(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r')
}

fn consumed_string(bytes: &[u8], start: usize) -> Option<usize> {
    let mut index = start + 1;
    let mut escaped = false;
    while let Some(&byte) = bytes.get(index) {
        index += 1;
        if escaped {
            escaped = false;
        } else if byte == b'\\' {
            escaped = true;
        } else if byte == b'"' {
            return Some(index);
        }
    }
    None
}

fn scan_string(bytes: &[u8], eof: bool) -> Result<Option<usize>, ()> {
    match consumed_string(bytes, 0) {
        Some(end) => Ok(Some(end)),
        None if eof => Err(()),
        None => Ok(None),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScanFrame {
    ArrayValueOrEnd,
    ArrayAfterValue,
    ObjectKeyOrEnd,
    ObjectColon,
    ObjectValue,
    ObjectAfterValue,
}

enum ScanStep {
    Continue(usize),
    End(usize),
    Incomplete,
}

fn skip_scan_ws(bytes: &[u8], mut index: usize) -> usize {
    while bytes.get(index).is_some_and(|byte| is_json_ws(*byte)) {
        index += 1;
    }
    index
}

fn push_scan_frame(
    byte: u8,
    stack: &mut Vec<ScanFrame>,
    depth: &mut DepthCounter,
) -> Result<(), ()> {
    let frame = match byte {
        b'[' => ScanFrame::ArrayValueOrEnd,
        b'{' => ScanFrame::ObjectKeyOrEnd,
        _ => return Err(()),
    };
    depth.push_container()?;
    stack.push(frame);
    Ok(())
}

fn complete_scan_value(stack: &mut [ScanFrame], depth: &mut DepthCounter) {
    match stack.last_mut() {
        Some(frame @ ScanFrame::ArrayValueOrEnd) => *frame = ScanFrame::ArrayAfterValue,
        Some(frame @ ScanFrame::ObjectValue) => {
            depth.pop_key();
            *frame = ScanFrame::ObjectAfterValue;
        }
        _ => {}
    }
}

fn set_scan_state(stack: &mut [ScanFrame], state: ScanFrame) {
    if let Some(frame) = stack.last_mut() {
        *frame = state;
    }
}

fn close_scan_frame(
    index: usize,
    stack: &mut Vec<ScanFrame>,
    depth: &mut DepthCounter,
) -> ScanStep {
    stack.pop();
    depth.pop_container();
    if stack.is_empty() {
        return ScanStep::End(index + 1);
    }
    complete_scan_value(stack, depth);
    ScanStep::Continue(index + 1)
}

fn token_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut index = start;
    while let Some(&byte) = bytes.get(index) {
        if is_json_ws(byte) || matches!(byte, b'{' | b'}' | b'[' | b']' | b'"' | b',' | b':') {
            return Some(index);
        }
        index += 1;
    }
    None
}

fn scan_value(
    bytes: &[u8],
    index: usize,
    eof: bool,
    stack: &mut Vec<ScanFrame>,
    depth: &mut DepthCounter,
) -> Result<ScanStep, ()> {
    let byte = bytes[index];
    if matches!(byte, b'{' | b'[') {
        push_scan_frame(byte, stack, depth)?;
        return Ok(ScanStep::Continue(index + 1));
    }
    if byte == b'"' {
        let Some(end) = consumed_string(bytes, index) else {
            return if eof {
                Err(())
            } else {
                Ok(ScanStep::Incomplete)
            };
        };
        complete_scan_value(stack, depth);
        return Ok(ScanStep::Continue(end));
    }
    let Some(end) = token_end(bytes, index) else {
        return if eof {
            Err(())
        } else {
            Ok(ScanStep::Incomplete)
        };
    };
    if end == index {
        return Err(());
    }
    complete_scan_value(stack, depth);
    Ok(ScanStep::Continue(end))
}

fn scan_array_state(
    frame: ScanFrame,
    bytes: &[u8],
    index: usize,
    eof: bool,
    stack: &mut Vec<ScanFrame>,
    depth: &mut DepthCounter,
) -> Result<ScanStep, ()> {
    match frame {
        ScanFrame::ArrayValueOrEnd if bytes[index] == b']' => {
            Ok(close_scan_frame(index, stack, depth))
        }
        ScanFrame::ArrayValueOrEnd => scan_value(bytes, index, eof, stack, depth),
        ScanFrame::ArrayAfterValue if bytes[index] == b',' => {
            set_scan_state(stack, ScanFrame::ArrayValueOrEnd);
            Ok(ScanStep::Continue(index + 1))
        }
        ScanFrame::ArrayAfterValue if bytes[index] == b']' => {
            Ok(close_scan_frame(index, stack, depth))
        }
        _ => Err(()),
    }
}

fn scan_object_key(
    bytes: &[u8],
    index: usize,
    eof: bool,
    stack: &mut [ScanFrame],
) -> Result<ScanStep, ()> {
    if bytes[index] != b'"' {
        return Err(());
    }
    let Some(end) = consumed_string(bytes, index) else {
        return if eof {
            Err(())
        } else {
            Ok(ScanStep::Incomplete)
        };
    };
    set_scan_state(stack, ScanFrame::ObjectColon);
    Ok(ScanStep::Continue(end))
}

fn scan_object_state(
    frame: ScanFrame,
    bytes: &[u8],
    index: usize,
    eof: bool,
    stack: &mut Vec<ScanFrame>,
    depth: &mut DepthCounter,
) -> Result<ScanStep, ()> {
    match frame {
        ScanFrame::ObjectKeyOrEnd if bytes[index] == b'}' => {
            Ok(close_scan_frame(index, stack, depth))
        }
        ScanFrame::ObjectKeyOrEnd => scan_object_key(bytes, index, eof, stack),
        ScanFrame::ObjectColon if bytes[index] == b':' => {
            depth.push_key();
            set_scan_state(stack, ScanFrame::ObjectValue);
            Ok(ScanStep::Continue(index + 1))
        }
        ScanFrame::ObjectValue => scan_value(bytes, index, eof, stack, depth),
        ScanFrame::ObjectAfterValue if bytes[index] == b',' => {
            set_scan_state(stack, ScanFrame::ObjectKeyOrEnd);
            Ok(ScanStep::Continue(index + 1))
        }
        ScanFrame::ObjectAfterValue if bytes[index] == b'}' => {
            Ok(close_scan_frame(index, stack, depth))
        }
        _ => Err(()),
    }
}

fn scan_container(bytes: &[u8], eof: bool) -> Result<Option<usize>, ()> {
    let root = *bytes.first().ok_or(())?;
    let mut stack = Vec::new();
    let mut depth = DepthCounter::new();
    push_scan_frame(root, &mut stack, &mut depth)?;
    let mut index = 1;
    while index < bytes.len() {
        index = skip_scan_ws(bytes, index);
        if index >= bytes.len() {
            break;
        }
        let Some(&frame) = stack.last() else {
            return Err(());
        };
        let step = if matches!(
            frame,
            ScanFrame::ArrayValueOrEnd | ScanFrame::ArrayAfterValue
        ) {
            scan_array_state(frame, bytes, index, eof, &mut stack, &mut depth)?
        } else {
            scan_object_state(frame, bytes, index, eof, &mut stack, &mut depth)?
        };
        match step {
            ScanStep::Continue(next) => index = next,
            ScanStep::End(end) => return Ok(Some(end)),
            ScanStep::Incomplete => return Ok(None),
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
        JValue::Null | JValue::SpecialNumber(SpecialNumber::Nan) => {
            out.extend_from_slice(b"null");
        }
        JValue::Bool(true) => out.extend_from_slice(b"true"),
        JValue::Bool(false) => out.extend_from_slice(b"false"),
        JValue::Number(raw) => {
            let text = format_number(raw).ok_or(())?;
            out.extend_from_slice(text.as_bytes());
        }
        JValue::SpecialNumber(SpecialNumber::Infinity) => {
            out.extend_from_slice(format_infinity(false).as_bytes());
        }
        JValue::SpecialNumber(SpecialNumber::NegativeInfinity) => {
            out.extend_from_slice(format_infinity(true).as_bytes());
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
    fn invalid_utf8_decoder_matches_host_jq_vectors() {
        let replacement = "\u{fffd}";
        let cases: &[(&[u8], &str)] = &[
            (b"\xff", replacement),
            (b"\xe2\x82", replacement),
            (b"\xc0\xaf", "\u{fffd}\u{fffd}"),
            (b"\xf0\x9f\x41", replacement),
            (b"\xf0\x9f\x41\x42", "\u{fffd}AB"),
            (b"\xf0\x80\x80\x80", replacement),
            (b"\xed\xa0\x80", replacement),
            (b"\xe0\x80\x80", replacement),
            (b"\xf0\xc3\xa9", replacement),
            ("é😀".as_bytes(), "é😀"),
        ];
        for (raw, expected) in cases {
            let (decoded, invalid) = decode_jq_utf8(raw);
            assert_eq!(decoded, *expected, "raw {raw:?}");
            assert_eq!(invalid, *raw != "é😀".as_bytes());
        }
        assert_eq!(
            parse_json(b"{\"a\":\"\xff\"}"),
            Ok(JValue::Object(vec![(
                "a".to_owned(),
                JValue::String(replacement.to_owned())
            )]))
        );
    }

    const ACCEPTED_SPECIALS: &[(&str, SpecialNumber)] = &[
        ("nan", SpecialNumber::Nan),
        ("NaN", SpecialNumber::Nan),
        ("NAN", SpecialNumber::Nan),
        ("-NaN", SpecialNumber::Nan),
        ("+NaN", SpecialNumber::Nan),
        ("nan1", SpecialNumber::Nan),
        ("NAN123", SpecialNumber::Nan),
        ("+nan1", SpecialNumber::Nan),
        ("-NaN9", SpecialNumber::Nan),
        ("nan01", SpecialNumber::Nan),
        ("inf", SpecialNumber::Infinity),
        ("-inf", SpecialNumber::NegativeInfinity),
        ("+inf", SpecialNumber::Infinity),
        ("Infinity", SpecialNumber::Infinity),
        ("INFINITY", SpecialNumber::Infinity),
        ("+Infinity", SpecialNumber::Infinity),
        ("-Infinity", SpecialNumber::NegativeInfinity),
        ("+infinity", SpecialNumber::Infinity),
        ("infinity", SpecialNumber::Infinity),
    ];

    #[test]
    fn special_numbers_accept_spellings_direct_and_nested() {
        for (literal, expected) in ACCEPTED_SPECIALS {
            assert_eq!(
                parse_json(literal.as_bytes()),
                Ok(JValue::SpecialNumber(*expected)),
                "{literal}"
            );
            let nested = format!("{{\"a\":{literal}}}");
            assert_eq!(
                select_path(parse(&nested), &["a".to_owned()]),
                Ok(JValue::SpecialNumber(*expected)),
                "{literal}"
            );
        }
    }

    #[test]
    fn special_numbers_reject_trailing_garbage_and_root_paths() {
        for rejected in [
            "nanx",
            "nan-1",
            "nan.5",
            "inf1",
            "infinity1",
            "+inf1",
            "-inf9",
        ] {
            assert!(parse_json(rejected.as_bytes()).is_err(), "{rejected}");
            let nested = format!("{{\"a\":{rejected}}}");
            assert!(parse_json(nested.as_bytes()).is_err(), "{rejected}");
        }
        for special in [
            SpecialNumber::Nan,
            SpecialNumber::Infinity,
            SpecialNumber::NegativeInfinity,
        ] {
            assert!(select_path(JValue::SpecialNumber(special), &["a".to_owned()]).is_err());
        }
    }

    #[test]
    fn special_numbers_serialize_like_jq() {
        let cases: &[(&str, &[u8])] = &[
            ("NaN", b"null\n"),
            ("Infinity", b"1.7976931348623157e+308\n"),
            ("-Infinity", b"-1.7976931348623157e+308\n"),
        ];
        for (literal, expected) in cases {
            let mut out = Vec::new();
            render_result(&parse(literal), &mut out).expect("render");
            assert_eq!(out, *expected, "{literal}");
        }
        let nested = parse("{\"a\":{\"b\":NaN}}");
        let selected = select_path(nested, &["a".to_owned()]).expect("select");
        let mut out = Vec::new();
        render_result(&selected, &mut out).expect("render nested");
        assert_eq!(out, b"{\n  \"b\": null\n}\n");
    }

    #[test]
    fn malformed_documents_with_extensions_still_reject() {
        for bad in [
            b"{\"a\":\"\xff\",}".as_slice(),
            b"{\"a\":\"\\udc00\",}".as_slice(),
            b"{\"a\":1e309,}".as_slice(),
            b"{\"a\":NaN,}".as_slice(),
            b"{\"a\":Infinity \"b\":1}".as_slice(),
            b"{\"a\":\"\xff\" \"b\":1}".as_slice(),
        ] {
            assert!(parse_json(bad).is_err(), "raw {bad:?}");
        }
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

    fn nested_arrays(depth: usize) -> Vec<u8> {
        let mut out = vec![b'['; depth];
        out.push(b'1');
        out.extend(std::iter::repeat_n(b']', depth));
        out
    }

    fn object_wrapping_arrays(depth: usize) -> Vec<u8> {
        let mut out = b"{\"a\":".to_vec();
        out.extend_from_slice(&nested_arrays(depth));
        out.push(b'}');
        out
    }

    fn nested_objects(depth: usize) -> Vec<u8> {
        let mut out = Vec::new();
        for _ in 0..depth {
            out.extend_from_slice(b"{\"a\":");
        }
        out.push(b'1');
        out.extend(std::iter::repeat_n(b'}', depth));
        out
    }

    fn arrays_around_empty_object(depth: usize) -> Vec<u8> {
        let mut out = vec![b'['; depth];
        out.extend_from_slice(b"{}");
        out.extend(std::iter::repeat_n(b']', depth));
        out
    }

    fn scans_whole_value(bytes: &[u8]) -> bool {
        matches!(find_value_end(bytes, true), Ok(Some(end)) if end == bytes.len())
    }

    fn arrays_with_member(member: &[u8]) -> Vec<u8> {
        let mut out = vec![b'['; 255];
        out.extend_from_slice(member);
        out.extend(std::iter::repeat_n(b']', 255));
        out
    }

    fn assert_depth_case(bytes: &[u8], accepted: bool) {
        assert_eq!(parse_json(bytes).is_ok(), accepted);
        assert_eq!(scans_whole_value(bytes), accepted);
        assert_eq!(find_value_end(bytes, false).is_err(), !accepted);
    }

    #[test]
    fn parser_depth_matches_host_stack_slot_matrix() {
        assert_depth_case(&nested_arrays(256), true);
        assert_depth_case(&nested_arrays(257), false);
        assert_depth_case(&object_wrapping_arrays(254), true);
        assert_depth_case(&object_wrapping_arrays(255), false);
        assert_depth_case(&nested_objects(128), true);
        assert_depth_case(&nested_objects(129), false);
        assert_depth_case(&arrays_around_empty_object(255), true);
        assert_depth_case(&arrays_around_empty_object(256), false);
        assert_depth_case(&arrays_with_member(b"{\"a\":1}"), true);
        assert_depth_case(&arrays_with_member(b"{\"a\":{}}"), false);
    }

    #[test]
    fn scanner_uses_same_depth_cap_before_buffering() {
        assert!(find_value_end(&vec![b'['; 100_000], false).is_err());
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
