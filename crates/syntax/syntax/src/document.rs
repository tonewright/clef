// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use xxmi_expr::value::{self, Load};
use xxmi_expr::{self as expr, Context, Nodes};
use xxmi_expr::names::{Referent, Variable};
use crate::section::SectionKind;
use crate::text::{is_blank, lines};
use crate::Span;

/// How a file reaches the loader: `d3dx.ini` itself, or through an `[Include]`, which gives it a namespace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Main,
    Included,
}

/// What one line of a file is to the loader.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Blank,
    Comment,
    Header { name: Span },
    Namespace { value: Span },
    Condition { value: Span },
    Entry { key: Span, value: Span },
    Bare,
    Dropped(Dropped),
    Unread,
}

/// Why the loader discards a line it has read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dropped {
    OutsideSection,
    NoValue,
    Malformed,
    Crash,
}

/// Where and why the loader stops reading a file before its end. `Crash` throws out of all loading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Undecodable { at: u32 },
    Condition { line: u32 },
    Crash { line: u32 },
}

/// One line: its bytes with the terminator, its trimmed text, and what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    pub at: Span,
    pub text: Span,
    pub kind: Kind,
}

/// What became of a section header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    Kept,
    Duplicate { of: u32 },
    Merged { into: u32 },
    Nameless,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Section {
    pub header: u32,
    pub name: Span,
    pub kind: SectionKind,
    pub fate: Fate,
    pub end: u32,
}

/// One ini file as the loader reads it. The lines tile the source exactly.
#[derive(Debug, Clone)]
pub struct Document<'s> {
    source: &'s [u8],
    lines: Vec<Line>,
    sections: Vec<Section>,
    namespaced: bool,
    merges: bool,
    stop: Option<Stop>,
}

struct Unnamed;

impl xxmi_expr::names::Names for Unnamed {
    fn variable(&self, _name: &[u8]) -> Variable {
        Variable::Missing
    }

    fn section(&self, _referent: Referent, _name: &[u8]) -> bool {
        false
    }
}

pub(crate) fn split(source: &[u8], text: Span) -> Option<(Span, Span)> {
    let bytes = text.of(source);
    let equals = crate::text::find(b'=', bytes)?;
    let from = text.from as usize;
    let key_end = match bytes[..equals].iter().rposition(|&b| !is_blank(b)) {
        Some(last) if equals > 0 => from + last + 1,
        _ => text.to as usize,
    };
    let value_from = bytes[equals + 1..].iter().position(|&b| !is_blank(b)).map_or(text.to as usize, |p| from + equals + 1 + p);
    Some((Span::new(from, key_end), Span::new(value_from, text.to as usize)))
}

fn folded_hash(bytes: &[u8]) -> u64 {
    fnv_hash::words(bytes.iter().map(|b| u64::from(b.to_ascii_lowercase())))
}

#[derive(Default)]
struct Hashed(u64);

impl Hasher for Hashed {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        self.0 = bytes.iter().fold(self.0, |hash, b| hash.rotate_left(8) ^ u64::from(*b));
    }

    fn write_u64(&mut self, value: u64) {
        self.0 = value;
    }
}

/// Section names seen so far, by case-folded hash, without a copy of any name.
#[derive(Default)]
struct Seen {
    first: HashMap<u64, u32, BuildHasherDefault<Hashed>>,
    collided: Vec<(u64, u32)>,
}

impl Seen {
    fn find(&self, sections: &[Section], source: &[u8], hash: u64, name: &[u8]) -> Option<u32> {
        let same = |index: u32| sections[index as usize].name.of(source).eq_ignore_ascii_case(name);
        self.first
            .get(&hash)
            .copied()
            .filter(|&index| same(index))
            .or_else(|| self.collided.iter().find(|(h, index)| *h == hash && same(*index)).map(|(_, index)| *index))
    }

    fn insert(&mut self, hash: u64, index: u32) {
        match self.first.entry(hash) {
            Entry::Occupied(_) => self.collided.push((hash, index)),
            Entry::Vacant(slot) => {
                slot.insert(index);
            }
        }
    }
}

/// The section name `ParseIniSectionLine` takes, `None` where its `substr` throws.
pub(crate) fn header_name(source: &[u8], text: Span) -> Option<Span> {
    let bytes = text.of(source);
    let base = text.from as usize;
    let close = bytes.iter().position(|&b| b == b']').unwrap_or(bytes.len());
    let first = bytes.iter().enumerate().skip(1).find(|(_, &b)| !is_blank(b)).map(|(i, _)| i)?;
    let last = bytes[..close].iter().rposition(|&b| !is_blank(b)).unwrap_or(0);
    let end = if last + 1 >= first { last + 1 } else { bytes.len() };
    Some(Span::new(base + first, base + end))
}

impl<'s> Document<'s> {
    pub fn parse(source: &'s [u8], origin: Origin) -> Self {
        let text = lines(source);
        let read_to = text.read_to;
        let mut document = Document {
            source,
            lines: Vec::with_capacity(text.estimate()),
            sections: Vec::new(),
            namespaced: origin == Origin::Included,
            merges: false,
            stop: None,
        };
        let mut seen = Seen::default();
        let mut open: Option<u32> = None;
        let mut preamble = true;
        for raw in text {
            let index = document.lines.len() as u32;
            let kind = if document.stop.is_some() {
                Kind::Unread
            } else {
                let bytes = raw.text.of(source);
                match bytes.first() {
                    None => Kind::Blank,
                    Some(b';') => Kind::Comment,
                    Some(b'[') => {
                        preamble = false;
                        match header_name(source, raw.text) {
                            Some(name) => {
                                open = document.open_section(index, name, &mut seen);
                                Kind::Header { name }
                            }
                            None => {
                                document.stop = Some(Stop::Crash { line: index });
                                Kind::Dropped(Dropped::Crash)
                            }
                        }
                    }
                    Some(_) if preamble => document.preamble(index, raw.text),
                    Some(_) => document.entry(open, raw.text),
                }
            };
            document.lines.push(Line { at: raw.at, text: raw.text, kind });
        }
        if let Some(last) = document.sections.last_mut() {
            last.end = document.lines.len() as u32;
        }
        if read_to < source.len() {
            if document.stop.is_none() {
                document.stop = Some(Stop::Undecodable { at: read_to as u32 });
            }
            let tail = Span::new(read_to, source.len());
            document.lines.push(Line { at: tail, text: tail, kind: Kind::Unread });
        }
        document
    }

    fn preamble(&mut self, index: u32, text: Span) -> Kind {
        let Some((key, value)) = split(self.source, text) else {
            return Kind::Dropped(Dropped::OutsideSection);
        };
        let key_bytes = key.of(self.source);
        if key_bytes.eq_ignore_ascii_case(b"condition") {
            let mut nodes = Nodes::default();
            let context = Context { source: self.source, names: &Unnamed, locals: None };
            let holds = expr::parse(&context, value, &mut nodes).is_ok_and(|root| {
                value::is_static(&nodes, self.source, root, Load::Condition)
                    && value::constant(&nodes, self.source, root, Load::Condition) != Some(0.0)
            });
            if !holds {
                self.stop = Some(Stop::Condition { line: index });
            }
            return Kind::Condition { value };
        }
        if key_bytes.eq_ignore_ascii_case(b"namespace") {
            self.namespaced = !value.is_empty();
            return Kind::Namespace { value };
        }
        Kind::Dropped(Dropped::OutsideSection)
    }

    fn open_section(&mut self, header: u32, name: Span, seen: &mut Seen) -> Option<u32> {
        if let Some(previous) = self.sections.last_mut() {
            previous.end = header;
        }
        let bytes = name.of(self.source);
        let kind = SectionKind::of(bytes);
        let index = self.sections.len() as u32;
        let hash = folded_hash(bytes);
        let fate = if bytes.is_empty() {
            Fate::Nameless
        } else {
            match seen.find(&self.sections, self.source, hash, bytes) {
                Some(first) if self.namespaced && kind.prefix().is_none() => Fate::Merged { into: first },
                Some(first) => Fate::Duplicate { of: first },
                None => {
                    seen.insert(hash, index);
                    Fate::Kept
                }
            }
        };
        self.merges |= matches!(fate, Fate::Merged { .. });
        self.sections.push(Section { header, name, kind, fate, end: header + 1 });
        match fate {
            Fate::Kept => Some(index),
            Fate::Merged { into } => Some(into),
            Fate::Duplicate { .. } | Fate::Nameless => None,
        }
    }

    fn entry(&self, open: Option<u32>, text: Span) -> Kind {
        let Some(section) = open else {
            return Kind::Dropped(Dropped::OutsideSection);
        };
        match split(self.source, text) {
            Some((_, value)) if value.is_empty() => Kind::Dropped(Dropped::NoValue),
            Some((key, value)) => Kind::Entry { key, value },
            None if self.sections[section as usize].kind.allows_bare_lines() => Kind::Bare,
            None => Kind::Dropped(Dropped::Malformed),
        }
    }

    pub fn source(&self) -> &'s [u8] {
        self.source
    }

    /// The namespace this file declares: the last `namespace` line before the first header, verbatim, an inline `;`
    /// and all; `None` where that is empty or there is none.
    pub fn namespace(&self) -> Option<String> {
        self.declared_namespace().filter(|value| !value.is_empty()).map(|value| String::from_utf8_lossy(value).into_owned())
    }

    /// The value of the last `namespace` line before the first header, verbatim, empty included; `None` where the file
    /// has none ([`crate::namespace::of_file`] gives an included file its path then).
    pub fn declared_namespace(&self) -> Option<&'s [u8]> {
        self.lines.iter().rev().find_map(|line| match line.kind {
            Kind::Namespace { value } => Some(value.of(self.source)),
            _ => None,
        })
    }

    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    pub fn sections(&self) -> &[Section] {
        &self.sections
    }

    pub fn stop(&self) -> Option<Stop> {
        self.stop
    }

    /// The bytes of `span` in this document's source.
    pub fn text(&self, span: Span) -> &'s [u8] {
        span.of(self.source)
    }

    /// Every entry and bare line a kept section holds, in file order, merged continuations included.
    pub fn body(&self, section: u32) -> impl Iterator<Item = (u32, Line)> + '_ {
        let own = self.sections[section as usize];
        let lines = if own.fate == Fate::Kept { own.header + 1..own.end } else { 0..0 };
        let later = if self.merges && own.fate == Fate::Kept { &self.sections[section as usize + 1..] } else { &[] };
        let merged = later
            .iter()
            .filter(move |s| s.fate == Fate::Merged { into: section })
            .flat_map(|s| s.header + 1..s.end);
        lines
            .chain(merged)
            .map(move |line| (line, self.lines[line as usize]))
            .filter(|(_, line)| matches!(line.kind, Kind::Entry { .. } | Kind::Bare))
    }

    /// The value a setting lookup finds: the first entry with `key`, or the last in a
    /// global section of a namespaced file.
    pub fn setting(&self, section: u32, key: &str) -> Option<Span> {
        let last_wins = self.namespaced && self.sections[section as usize].kind.prefix().is_none();
        let mut found = None;
        for (_, line) in self.body(section) {
            if let Kind::Entry { key: k, value } = line.kind {
                if k.of(self.source).eq_ignore_ascii_case(key.as_bytes()) {
                    found = Some(value);
                    if !last_wins {
                        break;
                    }
                }
            }
        }
        found
    }

    /// Every entry the loader keeps, in file order: the section it is filed under, its key and its value.
    pub fn entries(&self) -> impl Iterator<Item = (u32, &'s str, &'s str)> + '_ {
        self.filed(|_| true).map(|(section, key, value)| (section, self.str_of(key), self.str_of(value)))
    }

    /// The entries of [`Self::entries`] whose key is `name` once trimmed, any case: the section and the value.
    pub fn entries_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = (u32, &'s str)> + 'a {
        // str::trim takes a vertical tab, which trim_ascii keeps.
        let named = move |key: Span| match key.of(self.source) {
            bytes if bytes.is_ascii() && !bytes.contains(&0x0B) => bytes.trim_ascii().eq_ignore_ascii_case(name.as_bytes()),
            _ => self.str_of(key).trim().eq_ignore_ascii_case(name),
        };
        self.filed(named).map(|(section, _, value)| (section, self.str_of(value)))
    }

    fn filed<'a>(&'a self, keep: impl Fn(Span) -> bool + 'a) -> impl Iterator<Item = (u32, Span, Span)> + 'a {
        let mut headers = 0u32;
        self.lines.iter().filter_map(move |line| match line.kind {
            Kind::Header { .. } => {
                headers += 1;
                None
            }
            Kind::Entry { key, value } if keep(key) => {
                let section = match self.sections[headers as usize - 1].fate {
                    Fate::Merged { into } => into,
                    _ => headers - 1,
                };
                Some((section, key, value))
            }
            _ => None,
        })
    }

    fn str_of(&self, span: Span) -> &'s str {
        std::str::from_utf8(span.of(self.source)).unwrap_or_default()
    }

    /// The text of [`Self::setting`].
    pub fn value(&self, section: u32, key: &str) -> Option<&'s str> {
        self.setting(section, key).and_then(|span| std::str::from_utf8(span.of(self.source)).ok())
    }

    /// The kept section headed `name`, any case.
    pub fn section_named(&self, name: &[u8]) -> Option<u32> {
        self.sections.iter().position(|s| s.fate == Fate::Kept && s.name.of(self.source).eq_ignore_ascii_case(name)).map(|at| at as u32)
    }

    /// The kept section `line` lies in: the one a merged section's line is filed under.
    pub fn section_holding(&self, line: u32) -> Option<u32> {
        let at = self.sections.partition_point(|s| s.header <= line).checked_sub(1)?;
        match self.sections[at].fate {
            Fate::Kept => Some(at as u32),
            Fate::Merged { into } => Some(into),
            _ => None,
        }
    }

    /// The section the header on `line` opens.
    pub fn section_at(&self, line: u32) -> Option<u32> {
        self.sections.binary_search_by_key(&line, |section| section.header).ok().map(|at| at as u32)
    }

    /// Every value written for `key`, in order.
    pub fn settings<'a>(&'a self, section: u32, key: &'a str) -> impl Iterator<Item = Span> + 'a {
        self.body(section).filter_map(move |(_, line)| match line.kind {
            Kind::Entry { key: k, value } if k.of(self.source).eq_ignore_ascii_case(key.as_bytes()) => Some(value),
            _ => None,
        })
    }
}
