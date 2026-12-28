// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

/// The longest prefix `wcstof` reads as a float, and its value, or `None` where it reads nothing.
pub fn wcstof(bytes: &[u8]) -> Option<(usize, f32)> {
    let signed = matches!(bytes.first(), Some(b'+' | b'-'));
    let body = &bytes[signed as usize..];
    let negative = bytes.first() == Some(&b'-');
    let hex_prefix = body.len() >= 2 && body[0] == b'0' && body[1].eq_ignore_ascii_case(&b'x');
    let (len, value) = if body.first().is_some_and(u8::is_ascii_digit) && !hex_prefix {
        decimal(body)?
    } else {
        special(body).or_else(|| hexadecimal(body)).or_else(|| decimal(body))?
    };
    let value = if negative { -value } else { value };
    Some((len + signed as usize, value))
}

/// A token `ParseFloatToken` accepts: `0b` binary, or what `wcstof` reads.
pub(crate) fn float_token(bytes: &[u8]) -> Result<Option<(usize, f32)>, ()> {
    if bytes.len() >= 3 && bytes[0] == b'0' && bytes[1].eq_ignore_ascii_case(&b'b') {
        let digits = bytes[2..].iter().take_while(|b| matches!(b, b'0' | b'1')).count();
        if digits == 0 || digits > 64 {
            return Err(());
        }
        let value = bytes[2..2 + digits].iter().fold(0u64, |acc, b| (acc << 1) | u64::from(b - b'0'));
        return Ok(Some((digits + 2, value as f32)));
    }
    Ok(wcstof(bytes))
}

fn special(bytes: &[u8]) -> Option<(usize, f32)> {
    let starts = |word: &[u8]| bytes.len() >= word.len() && bytes[..word.len()].eq_ignore_ascii_case(word);
    if starts(b"infinity") {
        return Some((8, f32::INFINITY));
    }
    if starts(b"inf") {
        return Some((3, f32::INFINITY));
    }
    if starts(b"nan") {
        if bytes.get(3) == Some(&b'(') {
            let inner = bytes[4..].iter().take_while(|b| b.is_ascii_alphanumeric() || **b == b'_').count();
            if bytes.get(4 + inner) == Some(&b')') {
                return Some((5 + inner, f32::NAN));
            }
        }
        return Some((3, f32::NAN));
    }
    None
}

fn digits(bytes: &[u8], at: usize, radix: u32) -> usize {
    bytes[at.min(bytes.len())..].iter().take_while(|b| (**b as char).is_digit(radix)).count()
}

fn exponent(bytes: &[u8], at: usize, marker: u8) -> Option<(usize, i64)> {
    if !bytes.get(at).is_some_and(|b| b.eq_ignore_ascii_case(&marker)) {
        return None;
    }
    let sign = matches!(bytes.get(at + 1), Some(b'+' | b'-')) as usize;
    let count = digits(bytes, at + 1 + sign, 10);
    if count == 0 {
        return None;
    }
    let text = std::str::from_utf8(&bytes[at + 1 + sign..at + 1 + sign + count]).ok()?;
    // A quarter of the range, so that the scale it is added to cannot overflow.
    let magnitude = text.parse::<i64>().unwrap_or(i64::MAX / 4).min(i64::MAX / 4);
    let value = if bytes[at + 1] == b'-' { -magnitude } else { magnitude };
    Some((1 + sign + count, value))
}

fn decimal(bytes: &[u8]) -> Option<(usize, f32)> {
    let whole = digits(bytes, 0, 10);
    // Nine digits always fit a `u32`.
    let integer = whole > 0 && whole <= 9 && !matches!(bytes.get(whole), Some(b'.' | b'e' | b'E'));
    if integer {
        let value = bytes[..whole].iter().fold(0u32, |acc, b| acc * 10 + u32::from(b - b'0'));
        return Some((whole, value as f32));
    }
    let mut len = whole;
    let mut fraction = 0;
    if bytes.get(len) == Some(&b'.') {
        fraction = digits(bytes, len + 1, 10);
        if whole == 0 && fraction == 0 {
            return None;
        }
        len += 1 + fraction;
    } else if whole == 0 {
        return None;
    }
    if let Some((more, _)) = exponent(bytes, len, b'e') {
        len += more;
    }
    let text = std::str::from_utf8(&bytes[..len]).ok()?;
    let value: f32 = text.parse().ok()?;
    let mantissa_is_zero = bytes[..whole + if fraction > 0 { 1 + fraction } else { 0 }]
        .iter()
        .all(|b| matches!(b, b'0' | b'.'));
    let underflowed = !mantissa_is_zero && (value == 0.0 || value.is_subnormal());
    Some((len, if underflowed { f32::INFINITY } else { value }))
}

fn hexadecimal(bytes: &[u8]) -> Option<(usize, f32)> {
    if bytes.len() < 2 || bytes[0] != b'0' || !bytes[1].eq_ignore_ascii_case(&b'x') {
        return None;
    }
    let whole = digits(bytes, 2, 16);
    let mut len = 2 + whole;
    let mut fraction = 0;
    if bytes.get(len) == Some(&b'.') {
        fraction = digits(bytes, len + 1, 16);
        if whole + fraction > 0 {
            len += 1 + fraction;
        }
    }
    if whole + fraction == 0 {
        return None;
    }
    let mut mantissa = 0f64;
    let mut scale = 0i64;
    for &b in bytes[2..2 + whole].iter().chain(bytes[(2 + whole + 1).min(len)..len].iter()) {
        mantissa = mantissa * 16.0 + f64::from((b as char).to_digit(16).unwrap_or(0));
    }
    scale -= 4 * fraction as i64;
    if let Some((more, power)) = exponent(bytes, len, b'p') {
        len += more;
        scale += power;
    }
    // Far past an f32's exponents either way, and within an `i32`.
    let value = (mantissa * 2f64.powi(scale.clamp(-2000, 2000) as i32)) as f32;
    let underflowed = mantissa != 0.0 && (value == 0.0 || value.is_subnormal());
    Some((len, if underflowed { f32::INFINITY } else { value }))
}

#[cfg(test)]
mod tests {
    use super::{float_token, wcstof};

    #[test]
    fn a_decimal_reads_through_its_fraction_and_exponent() {
        assert_eq!(wcstof(b"1.5e3 + 2"), Some((5, 1500.0)));
    }

    #[test]
    fn an_exponent_without_digits_is_not_read() {
        assert_eq!(wcstof(b"2e"), Some((1, 2.0)));
    }

    #[test]
    fn a_trailing_point_belongs_to_the_number() {
        assert_eq!(wcstof(b"1."), Some((2, 1.0)));
    }

    #[test]
    fn a_lone_point_is_not_a_number() {
        assert_eq!(wcstof(b"."), None);
    }

    #[test]
    fn hexadecimal_reads_as_its_value() {
        assert_eq!(wcstof(b"0x1A"), Some((4, 26.0)));
        assert_eq!(wcstof(b"0x1p3"), Some((5, 8.0)));
    }

    #[test]
    fn a_bare_hex_prefix_reads_only_its_zero() {
        assert_eq!(wcstof(b"0xg"), Some((1, 0.0)));
    }

    #[test]
    fn infinity_is_read_in_its_longest_spelling() {
        assert_eq!(wcstof(b"infinity").map(|(l, _)| l), Some(8));
        assert_eq!(wcstof(b"info").map(|(l, _)| l), Some(3));
    }

    #[test]
    fn an_underflow_becomes_infinity_as_the_loader_maps_erange() {
        assert_eq!(wcstof(b"1e-60"), Some((5, f32::INFINITY)));
    }

    #[test]
    fn binary_needs_at_least_one_digit_and_at_most_sixty_four() {
        assert_eq!(float_token(b"0b101"), Ok(Some((5, 5.0))));
        assert_eq!(float_token(b"0b2"), Err(()));
        assert_eq!(float_token(&[b"0b".as_slice(), &[b'1'; 65]].concat()), Err(()));
    }
}
