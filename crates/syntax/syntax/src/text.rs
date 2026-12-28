// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

pub(crate) use xxmi_expr::scan::is_space;

use crate::Span;

const BOM: &[u8] = &[0xEF, 0xBB, 0xBF];

pub(crate) struct Raw {
    pub at: Span,
    pub text: Span,
}

/// The lines the loader reads, one at a time, and where its reading stops.
pub(crate) struct Lines<'a> {
    source: &'a [u8],
    from: usize,
    content: usize,
    pub read_to: usize,
}

pub(crate) fn lines(source: &[u8]) -> Lines<'_> {
    let start = if source.starts_with(BOM) { BOM.len() } else { 0 };
    Lines { source, from: 0, content: start, read_to: start + readable(&source[start..]) }
}

impl Lines<'_> {
    pub(crate) fn estimate(&self) -> usize {
        // Most lines are longer than 16 bytes, so this is seldom too few.
        self.read_to / 16 + 1
    }
}

impl Iterator for Lines<'_> {
    type Item = Raw;

    fn next(&mut self) -> Option<Raw> {
        if self.from >= self.read_to {
            return None;
        }
        let (content, end) = (self.content, self.read_to);
        let raw = match find(b'\n', &self.source[content..end]) {
            Some(offset) => {
                let newline = content + offset;
                let stop = if newline > content && self.source[newline - 1] == b'\r' { newline - 1 } else { newline };
                let raw = Raw { at: Span::new(self.from, newline + 1), text: trim(self.source, content, stop) };
                self.from = newline + 1;
                raw
            }
            None => {
                let raw = Raw { at: Span::new(self.from, end), text: trim(self.source, content, end) };
                self.from = end;
                raw
            }
        };
        self.content = self.from;
        Some(raw)
    }
}

// The lowest and the highest bit of each of eight bytes.
const LOW: u64 = 0x0101_0101_0101_0101;
const HIGH: u64 = 0x8080_8080_8080_8080;

/// The first `needle` in `bytes`, eight bytes at a time.
pub(crate) fn find(needle: u8, bytes: &[u8]) -> Option<usize> {
    let pattern = LOW * u64::from(needle);
    let mut at = 0;
    while at + 8 <= bytes.len() {
        let word = u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap_or([0; 8])) ^ pattern;
        let zero = word.wrapping_sub(LOW) & !word & HIGH;
        if zero != 0 {
            return Some(at + (zero.trailing_zeros() / 8) as usize);
        }
        at += 8;
    }
    bytes[at..].iter().position(|&b| b == needle).map(|p| at + p)
}

/// How far the loader's decoding gets: MSVC's `codecvt_utf8` stops at a sequence it cannot decode or
/// a code point above U+10FFFF, and text mode stops at CTRL+Z. Overlong forms and surrogates decode.
fn readable(bytes: &[u8]) -> usize {
    let valid = std::str::from_utf8(bytes).map_or_else(|error| error.valid_up_to(), |_| bytes.len());
    if let Some(stop) = find(0x1A, &bytes[..valid]) {
        return stop;
    }
    let mut at = valid;
    while at < bytes.len() {
        let lead = bytes[at];
        let (bits, extra) = match lead {
            0x1A => return at,
            0x00..=0x7F => (u32::from(lead), 0),
            0x80..=0xBF => return at,
            0xC0..=0xDF => (u32::from(lead & 0x1F), 1),
            0xE0..=0xEF => (u32::from(lead & 0x0F), 2),
            0xF0..=0xF7 => (u32::from(lead & 0x07), 3),
            0xF8..=0xFB => (u32::from(lead & 0x03), 4),
            _ => (u32::from(lead & 0x03), 5),
        };
        if bytes.len() - at < extra + 1 {
            return at;
        }
        let mut code = u64::from(bits);
        for &next in &bytes[at + 1..at + 1 + extra] {
            if !(0x80..0xC0).contains(&next) {
                return at;
            }
            code = code << 6 | u64::from(next & 0x3F);
        }
        if code > 0x10_FFFF {
            return at;
        }
        at += extra + 1;
    }
    at
}

pub(crate) fn is_blank(byte: u8) -> bool {
    byte == b' ' || byte == b'\t'
}

pub(crate) fn trim(source: &[u8], mut from: usize, mut to: usize) -> Span {
    while from < to && is_blank(source[from]) {
        from += 1;
    }
    while to > from && is_blank(source[to - 1]) {
        to -= 1;
    }
    Span::new(from, to)
}

#[cfg(test)]
mod tests {
    use super::find;

    #[test]
    fn a_byte_is_found_across_word_boundaries_and_in_the_tail() {
        let bytes = b"0123456789abcdef\nxyz=";
        assert_eq!(find(b'\n', bytes), Some(16));
        assert_eq!(find(b'=', bytes), Some(20));
        assert_eq!(find(b'!', bytes), None);
        assert_eq!(find(b'\x80', b"\x7f\x7f\x7f\x7f\x7f\x7f\x7f\x80"), Some(7));
    }
}
