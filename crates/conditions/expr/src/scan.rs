// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

const IDENTIFIER: [bool; 256] = {
    let mut table = [false; 256];
    let mut byte = 0;
    while byte < 256 {
        let b = byte as u8;
        table[byte] = b.is_ascii_alphanumeric() || b == b'_';
        byte += 1;
    }
    table
};

/// `iswspace` over the bytes a line can hold; non-ASCII spaces are inferred not to count.
pub fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\x0B' | b'\x0C' | b'\r')
}

/// Whether `bytes` opens with `word`, whatever the case.
pub fn starts(bytes: &[u8], word: &str) -> bool {
    bytes.len() >= word.len() && bytes[..word.len()].eq_ignore_ascii_case(word.as_bytes())
}

pub(crate) fn is_identifier(byte: u8) -> bool {
    IDENTIFIER[byte as usize]
}

pub(crate) fn is_operator(byte: u8) -> bool {
    matches!(byte, b'=' | b'&' | b'|' | b'+' | b'-' | b'/' | b'*' | b'>' | b'<' | b'%' | b'!' | b'^' | b'~' | b'(' | b')' | b'[' | b']')
}

pub(crate) fn identifier_end(bytes: &[u8], start: usize) -> usize {
    let mut at = start.min(bytes.len());
    while at < bytes.len() && IDENTIFIER[bytes[at] as usize] {
        at += 1;
    }
    at
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Namespace {
    Waiting,
    Parent,
    Child,
    Identifier,
}

struct NamespaceScanner {
    state: Namespace,
}

impl NamespaceScanner {
    fn new() -> Self {
        Self { state: Namespace::Waiting }
    }

    fn consume(&mut self, bytes: &[u8], at: usize) -> bool {
        let byte = bytes[at];
        match self.state {
            Namespace::Waiting if byte == b'\\' => {
                self.state = Namespace::Parent;
                true
            }
            Namespace::Waiting | Namespace::Identifier => false,
            Namespace::Parent => {
                if byte == b'\\' {
                    self.state = Namespace::Child;
                }
                true
            }
            Namespace::Child if byte != b'\\' => is_identifier(byte) || byte == b'.',
            Namespace::Child => {
                if final_segment_follows(bytes, at + 1) {
                    self.state = Namespace::Identifier;
                }
                true
            }
        }
    }
}

fn final_segment_follows(bytes: &[u8], start: usize) -> bool {
    start < bytes.len() && bytes[start..].iter().all(|&b| b != b'\\' && !(is_operator(b) && b != b'-') && !is_space(b))
}

/// Where a `$variable` token ends (CL `FindVariableTokenEnd`).
pub fn variable_end(bytes: &[u8], start: usize) -> usize {
    let plain = identifier_end(bytes, start);
    if bytes.get(plain) != Some(&b'\\') {
        return plain;
    }
    let Some(parent) = bytes[plain + 1..].iter().position(|&b| b == b'\\') else { return bytes.len() };
    let mut at = plain + 1 + parent + 1;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' if final_segment_follows(bytes, at + 1) => return identifier_end(bytes, at + 1),
            b'\\' | b'.' => at += 1,
            byte if IDENTIFIER[byte as usize] => at += 1,
            _ => return at,
        }
    }
    bytes.len()
}

#[cfg(test)]
pub(crate) fn variable_end_scanned(bytes: &[u8], start: usize) -> usize {
    let mut namespace = NamespaceScanner::new();
    for at in start..bytes.len() {
        if namespace.consume(bytes, at) {
            continue;
        }
        if !is_identifier(bytes[at]) {
            return at;
        }
    }
    bytes.len()
}

/// Where a loose target token ends (CL `FindResourceCopyTargetTokenEnd`); `None` for an unterminated bracket.
pub fn target_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut brackets: Vec<u8> = Vec::new();
    let mut namespace = NamespaceScanner::new();
    let mut end = bytes.len();
    let mut at = start;
    while at < end {
        let byte = bytes[at];
        if let Some(&closing) = brackets.last() {
            match byte {
                b'(' => brackets.push(b')'),
                b'[' => brackets.push(b']'),
                _ if byte == closing => {
                    brackets.pop();
                }
                _ => {}
            }
        } else if namespace.consume(bytes, at) {
        } else if byte == b'(' {
            brackets.push(b')');
        } else if byte == b'[' {
            brackets.push(b']');
        } else if byte == b'-' {
            if at + 1 < end && bytes[at + 1] == b'>' {
                at += 1;
            }
        } else if is_operator(byte) || is_space(byte) {
            end = at;
            break;
        }
        at += 1;
    }
    brackets.is_empty().then_some(end)
}

#[cfg(test)]
mod tests {
    use super::{target_end, variable_end, variable_end_scanned};

    #[test]
    fn the_direct_variable_scan_agrees_with_the_loaders_state_machine() {
        let cases: &[&[u8]] = &[
            br"$a", br"$a b", br"$abc\ns\x == 1", br"$\ns\x", br"$\ns\x.y", br"$\ns\x.y == 1", br"$\a b\c\d", br"$\a\b\c.d",
            br"$\a\b\c\d-1", br"$\open", br"$\a\", br"$\a\\", br"$\a\b\c\ ", br"$\p q\r.s\t_u\v+1", br"$x\", br"$\a\b-c\d",
        ];
        for case in cases {
            assert_eq!(variable_end(case, 1), variable_end_scanned(case, 1), "{}", String::from_utf8_lossy(case));
        }
    }

    #[test]
    fn the_direct_variable_scan_agrees_on_every_short_input() {
        let alphabet = *b"\\a.- =1_";
        for length in 0..=6u32 {
            for mut code in 0..alphabet.len().pow(length) {
                let mut bytes = vec![b'$'];
                for _ in 0..length {
                    bytes.push(alphabet[code % alphabet.len()]);
                    code /= alphabet.len();
                }
                assert_eq!(variable_end(&bytes, 1), variable_end_scanned(&bytes, 1), "{}", String::from_utf8_lossy(&bytes));
            }
        }
    }

    #[test]
    fn a_variable_ends_at_the_first_character_no_name_holds() {
        assert_eq!(variable_end(b"$foo_1 == 2", 1), 6);
        assert_eq!(variable_end(b"$x-1", 1), 2);
    }

    #[test]
    fn a_namespaced_variable_keeps_its_path() {
        assert_eq!(variable_end(br"$\WWMIv1\active == 1", 1), 15);
    }

    #[test]
    fn an_unclosed_namespace_swallows_the_rest_of_the_line() {
        assert_eq!(variable_end(br"$\foo == 1", 1), 10);
    }

    #[test]
    fn a_target_keeps_hyphens_members_and_brackets() {
        assert_eq!(target_end(b"vs-cb4 == 1", 0), Some(6));
        assert_eq!(target_end(b"resourcefoo->hashregion(0, 16) + 1", 0), Some(30));
        assert_eq!(target_end(b"resourcefoo-1", 0), Some(13));
    }

    #[test]
    fn an_unterminated_bracket_is_not_a_target() {
        assert_eq!(target_end(b"poolfoo[$x", 0), None);
    }
}
