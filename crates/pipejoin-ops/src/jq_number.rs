//! jq 1.7.1 (decNumber) number formatting from raw JSON lexemes.

fn parse_exponent(raw: &[u8], index: &mut usize) -> Option<i64> {
    if !matches!(raw.get(*index), Some(b'e' | b'E')) {
        return Some(0);
    }
    *index += 1;
    let negative = match raw.get(*index) {
        Some(b'+') => {
            *index += 1;
            false
        }
        Some(b'-') => {
            *index += 1;
            true
        }
        _ => false,
    };
    let start = *index;
    while raw.get(*index).is_some_and(u8::is_ascii_digit) {
        *index += 1;
    }
    if start == *index {
        return None;
    }
    let text = std::str::from_utf8(&raw[start..*index]).ok()?;
    let value: i64 = text.parse().ok()?;
    Some(if negative { -value } else { value })
}

fn coefficient(digits: &[u8]) -> Vec<u8> {
    let first = digits.iter().position(|byte| *byte != b'0');
    match first {
        Some(index) => digits[index..].to_vec(),
        None => vec![b'0'],
    }
}

fn plain_notation(negative: bool, digits: &[u8], exponent: i64) -> Option<String> {
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    let len = i64::try_from(digits.len()).ok()?;
    if exponent == 0 {
        out.push_str(std::str::from_utf8(digits).ok()?);
        return Some(out);
    }
    let point = len.checked_add(exponent)?;
    if point > 0 {
        let split = usize::try_from(point).ok()?;
        out.push_str(std::str::from_utf8(&digits[..split]).ok()?);
        out.push('.');
        out.push_str(std::str::from_utf8(&digits[split..]).ok()?);
    } else {
        out.push_str("0.");
        let zeros = usize::try_from(point.checked_neg()?).ok()?;
        for _ in 0..zeros {
            out.push('0');
        }
        out.push_str(std::str::from_utf8(digits).ok()?);
    }
    Some(out)
}

fn scientific_notation(negative: bool, digits: &[u8], adjusted: i64) -> Option<String> {
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    out.push(char::from(*digits.first()?));
    if digits.len() > 1 {
        out.push('.');
        out.push_str(std::str::from_utf8(&digits[1..]).ok()?);
    }
    out.push('E');
    if adjusted >= 0 {
        out.push('+');
    } else {
        out.push('-');
    }
    out.push_str(&adjusted.unsigned_abs().to_string());
    Some(out)
}

fn scan_coefficient(raw: &[u8], start: usize) -> Option<(Vec<u8>, i64, usize)> {
    let mut index = start;
    let int_start = index;
    while raw.get(index).is_some_and(u8::is_ascii_digit) {
        index += 1;
    }
    let int = &raw[int_start..index];
    let mut frac: &[u8] = &[];
    if raw.get(index) == Some(&b'.') {
        index += 1;
        let frac_start = index;
        while raw.get(index).is_some_and(u8::is_ascii_digit) {
            index += 1;
        }
        frac = &raw[frac_start..index];
    }
    if int.is_empty() && frac.is_empty() {
        return None;
    }
    let frac_len = i64::try_from(frac.len()).ok()?;
    let digits: Vec<u8> = int.iter().chain(frac.iter()).copied().collect();
    Some((digits, frac_len, index))
}

fn parse_lexeme(raw: &[u8]) -> Option<(bool, Vec<u8>, i64)> {
    let negative = raw.first() == Some(&b'-');
    let start = usize::from(negative);
    let (raw_digits, frac_len, mut index) = scan_coefficient(raw, start)?;
    let exp = parse_exponent(raw, &mut index)?;
    if index != raw.len() {
        return None;
    }
    let exponent = exp.checked_sub(frac_len)?;
    Some((negative, coefficient(&raw_digits), exponent))
}

/// Serialize an infinite jq number with jq 1.7.1's lowercase exponent format.
pub(crate) fn format_infinity(negative: bool) -> &'static str {
    if negative {
        "-1.7976931348623157e+308"
    } else {
        "1.7976931348623157e+308"
    }
}

/// Format a validated JSON number literal exactly as jq 1.7.1 prints it.
pub(crate) fn format_number(raw: &[u8]) -> Option<String> {
    let (negative, digits, exponent) = parse_lexeme(raw)?;
    let len = i64::try_from(digits.len()).ok()?;
    let adjusted = exponent.checked_add(len.checked_sub(1)?)?;
    if exponent <= 0 && adjusted >= -6 {
        plain_notation(negative, &digits, exponent)
    } else {
        scientific_notation(negative, &digits, adjusted)
    }
}

#[cfg(test)]
mod tests {
    fn check(cases: &[(&str, &str)]) {
        for (raw, expected) in cases {
            assert_eq!(
                super::format_number(raw.as_bytes()).as_deref(),
                Some(*expected),
                "{raw}"
            );
        }
    }

    #[test]
    fn plain_notation_matches_jq() {
        check(&[
            ("1.00", "1.00"),
            ("1e-3", "0.001"),
            ("1.0e-3", "0.0010"),
            ("123.45e2", "12345"),
            ("12300e-2", "123.00"),
            ("0.0010", "0.0010"),
            ("0.000001", "0.000001"),
            ("0e0", "0"),
            ("-0e0", "-0"),
            ("-0.00", "-0.00"),
            ("10.00e-2", "0.1000"),
            ("100e-2", "1.00"),
            ("100e+0", "100"),
            ("1e0", "1"),
            ("1e-1", "0.1"),
            ("1e-6", "0.000001"),
            (
                "123456789012345678901234567890e-5",
                "1234567890123456789012345.67890",
            ),
            ("9.999999999999999999e10", "99999999999.99999999"),
            ("0.1", "0.1"),
            ("0.10", "0.10"),
            ("1E-0", "1"),
            ("10e0", "10"),
            ("-10e-1", "-1.0"),
            ("1.20e-3", "0.00120"),
            ("0.000000", "0.000000"),
            ("1.234567890123456789", "1.234567890123456789"),
            (
                "123456789012345678901234567890",
                "123456789012345678901234567890",
            ),
            ("100000000000000000000.0", "100000000000000000000.0"),
        ]);
    }

    #[test]
    fn infinity_serialization_matches_jq() {
        assert_eq!(super::format_infinity(false), "1.7976931348623157e+308");
        assert_eq!(super::format_infinity(true), "-1.7976931348623157e+308");
    }

    #[test]
    fn scientific_notation_matches_jq() {
        check(&[
            ("1e3", "1E+3"),
            ("1E+3", "1E+3"),
            ("1e+03", "1E+3"),
            ("1.0e3", "1.0E+3"),
            ("0.0000001", "1E-7"),
            ("0.0000000", "0E-7"),
            ("0.00000000", "0E-8"),
            ("0e-7", "0E-7"),
            ("0.00e-7", "0E-9"),
            ("1e1", "1E+1"),
            ("1e-7", "1E-7"),
            ("-1e3", "-1E+3"),
            ("1e+308", "1E+308"),
            ("1e309", "1E+309"),
            ("1e-400", "1E-400"),
            ("12345e2", "1.2345E+6"),
            ("1.2e+3", "1.2E+3"),
            ("1.20e+3", "1.20E+3"),
            ("1.2e-3", "0.0012"),
            ("120e-2", "1.20"),
            ("120e-3", "0.120"),
            ("-0.0000000", "-0E-7"),
            ("10e1", "1.0E+2"),
            ("0e999999999", "0E+999999999"),
        ]);
    }
}
