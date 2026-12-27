//! Decimal count formatting with optional minimum width.

/// Append a base-10 unsigned count, right-aligned to `min_width`.
pub(crate) fn append_number(scratch: &mut Vec<u8>, value: u64, min_width: usize) {
    let mut digits = [0_u8; 20];
    let mut pos = digits.len();
    let mut remaining = value;
    loop {
        pos -= 1;
        let digit = u8::try_from(remaining % 10).unwrap_or(0);
        digits[pos] = b'0' + digit;
        remaining /= 10;
        if remaining == 0 {
            break;
        }
    }
    let text = &digits[pos..];
    for _ in text.len()..min_width {
        scratch.push(b' ');
    }
    scratch.extend_from_slice(text);
}
