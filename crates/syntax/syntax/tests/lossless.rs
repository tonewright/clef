// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_syntax::statement;
use xxmi_syntax::{Document, Fate, Kind, Optimistic, Origin, Span};

const ALPHABET: &[&str] = &[
    "[", "]", "=", "==", ";", "#", "$", "\\", "(", ")", ",", " ", "\t", "\n", "\r\n", "\r", "-", "->", "+", "*",
    "**", "!", "&&", "||", "0", "1", "0x1f", "0b10", ".5", "1e3", "inf", "if ", "elif ", "else", "endif", "local ",
    "global ", "persist ", "post ", "pre ", "run", "CommandListA", "ResourceB", "Constants", "Present",
    "TextureOverrideC", "KeyD", "ps-t0", "vb0", "this", "null", "ref", "copy", "drawindexed", "handling", "skip",
    "store", "clear", "$a", r"$\ns\b", "x1", "time", "abs(", "PoolE[", "\u{feff}", "\u{1A}", "テ", "😀", "\u{FF}",
];

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

fn generate(rng: &mut Rng) -> Vec<u8> {
    let count = (rng.next() % 120) as usize;
    let mut out = Vec::new();
    for _ in 0..count {
        let piece = ALPHABET[(rng.next() % ALPHABET.len() as u64) as usize];
        if piece == "\u{FF}" {
            out.push(0xFF);
        } else {
            out.extend_from_slice(piece.as_bytes());
        }
    }
    out
}

fn within(inner: Span, outer: Span) -> bool {
    inner.from >= outer.from && inner.to <= outer.to
}

fn check(source: &[u8], origin: Origin) {
    let document = Document::parse(source, origin);
    let mut at = 0;
    for line in document.lines() {
        assert_eq!(line.at.from, at, "{:?}", String::from_utf8_lossy(source));
        assert!(within(line.text, line.at));
        match line.kind {
            Kind::Header { name } => assert!(within(name, line.text)),
            Kind::Entry { key, value } => assert!(within(key, line.text) && within(value, line.text)),
            Kind::Namespace { value } | Kind::Condition { value } => assert!(within(value, line.text)),
            _ => {}
        }
        at = line.at.to;
    }
    assert_eq!(at as usize, source.len());
    for (index, section) in document.sections().iter().enumerate() {
        if section.fate == Fate::Kept && section.kind.is_command_list() {
            let list = statement::read(&document, index as u32, &Optimistic);
            assert!(list.lines.iter().all(|l| (l.line as usize) < document.lines().len()));
        }
    }
}

#[test]
fn every_byte_belongs_to_exactly_one_line_whatever_the_input() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for _ in 0..20_000 {
        let source = generate(&mut rng);
        check(&source, Origin::Included);
        check(&source, Origin::Main);
    }
}

#[test]
fn an_empty_file_has_no_lines() {
    assert!(Document::parse(b"", Origin::Included).lines().is_empty());
}
