// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a condition's atom names of the draw: a pixel register's tag or format, the part a section names it in, and
//! what a look's test reads.

/// The first index and count of the part a section matches, each where it names one.
pub type Range = (Option<u32>, Option<u32>);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Held {
    Texture,
    Buffer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Measured {
    Format,
    Width,
    Height,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LookTest<'a> {
    Distance(&'a str),
    Measure(Measured),
}

pub(crate) fn look_test(atom: &str) -> Option<(u32, LookTest<'_>, Option<Range>)> {
    let (test, range) = match atom.split_once('@') {
        Some((test, range)) => (test, Some(range_of(range)?)),
        None => (atom, None),
    };
    let (register, read) = test.rsplit_once("->")?;
    let read = match read {
        "format" => LookTest::Measure(Measured::Format),
        "width" => LookTest::Measure(Measured::Width),
        "height" => LookTest::Measure(Measured::Height),
        _ => LookTest::Distance(read.strip_prefix("hammingdistance(")?.strip_suffix(')')?.trim()),
    };
    let (xxmi_syntax::Register::Texture(xxmi_syntax::Stage::Pixel), Some(at)) = xxmi_syntax::slot(register)? else { return None };
    Some((at, read, range))
}

pub(crate) fn tests_look(atom: &str) -> bool {
    look_test(atom).is_some()
}

pub(crate) fn qualified(register: &str, first: Option<u32>, count: Option<u32>) -> String {
    let bound = |n: Option<u32>| n.map_or_else(|| String::from("*"), |n| n.to_string());
    format!("{register}@{},{}", bound(first), bound(count))
}

/// The render target past the first a test of whether one is bound names, without its part.
pub(crate) fn target(atom: &str) -> Option<&str> {
    let register = atom.split('@').next()?;
    matches!(xxmi_syntax::slot(register)?, (xxmi_syntax::Register::Output, Some(1..))).then_some(register)
}

type Qualified = (Held, u32, Option<u32>, Option<u32>, bool);

pub(crate) fn unqualified(name: &str) -> Option<Qualified> {
    let (register, range) = name.split_once('@')?;
    let (first, count) = range_of(range)?;
    let (held, register, format) = register_of(register)?;
    Some((held, register, first, count, format))
}

fn range_of(range: &str) -> Option<Range> {
    let (first, count) = range.split_once(',')?;
    let bound = |n: &str| if n == "*" { Some(None) } else { n.parse().ok().map(Some) };
    Some((bound(first)?, bound(count)?))
}

pub(crate) fn held(atom: &str) -> Option<Held> {
    atom.split('@').next().and_then(register_of).map(|(held, ..)| held)
}

pub(crate) fn register_of(name: &str) -> Option<(Held, u32, bool)> {
    if let Some((at, LookTest::Measure(Measured::Format), None)) = look_test(name) {
        return Some((Held::Texture, at, true));
    }
    match xxmi_syntax::slot(name)? {
        (xxmi_syntax::Register::Texture(xxmi_syntax::Stage::Pixel), Some(at)) => Some((Held::Texture, at, false)),
        (xxmi_syntax::Register::Constants(xxmi_syntax::Stage::Pixel), Some(at)) => Some((Held::Buffer, at, false)),
        _ => None,
    }
}

pub(crate) fn unranged(name: &str) -> Option<String> {
    register_of(name).map(|_| name.to_ascii_lowercase())
}

/// The name `atom` is read by in the part `entry` matches: a register's, qualified by the part's range; else lowercased.
pub fn resolved(atom: &str, entry: Option<Range>) -> String {
    match (entry, unranged(atom)) {
        (Some((first, count)), Some(register)) => qualified(&register, first, count),
        _ => atom.to_ascii_lowercase(),
    }
}

#[cfg(test)]
#[path = "atoms_tests.rs"]
mod tests;
