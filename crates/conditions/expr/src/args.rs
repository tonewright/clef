// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::scan::is_space;

/// Bytes that can change a token's state or end it; every other byte only extends it.
pub const SPECIAL: [bool; 256] = {
    let mut table = [false; 256];
    let special = b"\\\"[](), \t\n\x0B\x0C\r";
    let mut i = 0;
    while i < special.len() {
        table[special[i] as usize] = true;
        i += 1;
    }
    table
};

/// Where a token ends outside brackets and quotes: at a comma or a space, or for an argument at a comma only.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Token,
    Argument,
}

/// The loader's `CommandArgumentReader` over one value.
pub struct Args<'a> {
    bytes: &'a [u8],
    base: usize,
    at: usize,
}

impl<'a> Args<'a> {
    /// A reader over `bytes`, which begin at `base` in the source.
    pub fn new(bytes: &'a [u8], base: usize) -> Self {
        Self { bytes, base, at: 0 }
    }

    /// The next token as an absolute range, without consuming it.
    pub fn peek(&self, mode: Mode) -> Option<(usize, usize)> {
        let (from, to) = self.token(mode)?;
        Some((self.base + from, self.base + to))
    }

    /// The next token as an absolute range, consumed.
    pub fn next(&mut self, mode: Mode) -> Option<(usize, usize)> {
        let (from, to) = self.token(mode)?;
        self.at = to;
        Some((self.base + from, self.base + to))
    }

    /// Consume up to the absolute end of a token already peeked.
    pub fn advance(&mut self, to: usize) {
        self.at = to - self.base;
    }

    /// Consume a comma and the space around it, where one is next.
    pub fn comma(&mut self) -> bool {
        self.skip_space();
        if self.bytes.get(self.at) != Some(&b',') {
            return false;
        }
        self.at += 1;
        self.skip_space();
        true
    }

    /// Consume the space next, saying whether there was any.
    pub fn space(&mut self) -> bool {
        let before = self.at;
        self.skip_space();
        self.at > before
    }

    /// Whether nothing but space is left.
    pub fn finished(&self) -> bool {
        self.bytes[self.at..].iter().all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
    }

    fn skip_space(&mut self) {
        while self.at < self.bytes.len() && matches!(self.bytes[self.at], b' ' | b'\t' | b'\r' | b'\n') {
            self.at += 1;
        }
    }

    fn token(&self, mode: Mode) -> Option<(usize, usize)> {
        let bytes = self.bytes;
        let mut at = self.at;
        while at < bytes.len() && is_space(bytes[at]) {
            at += 1;
        }
        let start = at;
        let (mut square, mut paren) = (0usize, 0usize);
        let (mut escaped, mut quoted) = (false, false);
        while at < bytes.len() {
            if !escaped && !quoted && square == 0 && paren == 0 {
                while at < bytes.len() && !SPECIAL[bytes[at] as usize] {
                    at += 1;
                }
                if at >= bytes.len() {
                    break;
                }
            }
            let byte = bytes[at];
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                quoted = !quoted;
            } else if !quoted {
                match byte {
                    b'[' => square += 1,
                    b']' => square = square.saturating_sub(1),
                    b'(' => paren += 1,
                    b')' => paren = paren.saturating_sub(1),
                    _ if square == 0 && paren == 0 => {
                        let stops = match mode {
                            Mode::Token => byte == b',' || is_space(byte),
                            Mode::Argument => byte == b',',
                        };
                        if stops {
                            break;
                        }
                    }
                    _ => {}
                }
            }
            at += 1;
        }
        if quoted || square > 0 || paren > 0 {
            return None;
        }
        let mut end = at;
        while end > start && is_space(bytes[end - 1]) {
            end -= 1;
        }
        (end > start).then_some((start, end))
    }
}

#[cfg(test)]
mod tests {
    use super::{Args, Mode};

    #[test]
    fn a_token_stops_at_whitespace_and_an_argument_only_at_a_comma() {
        let args = Args::new(b"ref ResourceFoo, 1", 10);
        assert_eq!(args.peek(Mode::Token), Some((10, 13)));
        assert_eq!(args.peek(Mode::Argument), Some((10, 25)));
    }

    #[test]
    fn brackets_and_quotes_hold_a_token_together() {
        let mut args = Args::new(b"PoolFoo[$a, $b] \"x y\"", 0);
        assert_eq!(args.next(Mode::Token), Some((0, 15)));
        assert!(args.space());
        assert_eq!(args.next(Mode::Token), Some((16, 21)));
        assert!(args.finished());
    }

    #[test]
    fn an_unbalanced_bracket_yields_no_token() {
        assert_eq!(Args::new(b"PoolFoo[$a", 0).peek(Mode::Token), None);
    }
}
