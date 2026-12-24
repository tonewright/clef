// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sections that dress an object the game draws, and the game's part each one is.

use std::collections::{BTreeMap, BTreeSet};

use super::{blending_sections, kept, Claimed, Framework};
use xxmi_syntax::SectionKind;

/// The hashes `source`'s override sections draw or skip, where `framework` dresses the game's objects: what every ini of
/// a mod is read beside, so a range one of them draws is never taken for a part of the game's own.
pub fn drawn(framework: &Framework, source: &str) -> BTreeSet<String> {
    if !framework.dresses {
        return BTreeSet::new();
    }
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let document = xxmi_syntax::Document::parse(source.as_bytes(), xxmi_syntax::Origin::Included);
    let lines = kept::kept(source, &document);
    blending_sections(source, &document, &lines, true).1.into_iter().filter(|one| one.draws || one.blocks).filter_map(|one| one.hash).collect()
}

pub(super) fn dressed(claimed: &[Claimed], parts: &BTreeMap<String, u32>, drawn: &BTreeSet<String>) -> (BTreeMap<String, (u32, String)>, Option<u32>) {
    let mut next = parts.values().map(|id| id.saturating_add(1)).max().unwrap_or(0);
    let mut out = BTreeMap::new();
    let meshes: BTreeSet<&str> = claimed
        .iter()
        .filter(|one| one.draws || one.blocks || parts.contains_key(&one.name))
        .filter_map(|one| one.hash.as_deref())
        .chain(drawn.iter().map(String::as_str))
        .collect();
    let marks = |one: &Claimed| {
        one.hash.as_deref().is_some_and(|hash| !one.claims || !meshes.contains(hash))
            && !one.draws
            && !one.blocks
            && !one.swaps
            && one.numbered.is_none()
            && !parts.contains_key(&one.name)
    };
    let dressing: Vec<&Claimed> = claimed.iter().filter(|one| marks(one) && one.binds).collect();
    for one in &dressing {
        let kin: Vec<&str> = dressing.iter().filter(|other| other.hash == one.hash).map(|other| other.spelled.as_str()).collect();
        out.insert(one.name.clone(), (next, object_name(&kin)));
        next += 1;
    }
    if !out.is_empty() || !parts.is_empty() || !claimed.iter().any(|one| one.swaps) {
        return (out, None);
    }
    let named: Vec<&Claimed> = claimed.iter().filter(|one| marks(one) && one.name.ends_with("ib")).collect();
    match named[..] {
        [one] => {
            out.insert(one.name.clone(), (next, part_name(&one.spelled)));
            (out, Some(next))
        }
        _ => (out, None),
    }
}

fn object_name(sections: &[&str]) -> String {
    let words: Vec<Vec<String>> = sections.iter().map(|section| words_of(section)).collect();
    let shared = words.iter().skip(1).fold(words[0].len(), |n, other| n.min(words[0].iter().zip(other).take_while(|(a, b)| a == b).count()));
    match words.len() > 1 && shared > 0 {
        true => words[0][shared - 1].clone(),
        false => part_name(sections[0]),
    }
}

pub(super) fn part_name(section: &str) -> String {
    words_of(section).pop().unwrap_or_else(|| String::from("game"))
}

fn words_of(section: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut before: Option<char> = None;
    let named = match SectionKind::split(section) {
        (SectionKind::TextureOverride, rest) => rest,
        _ => section,
    };
    for c in named.chars() {
        if !c.is_alphanumeric() {
            before = None;
            words.push(String::new());
            continue;
        }
        if words.is_empty() || before.is_some_and(|b| b.is_lowercase() && c.is_uppercase()) {
            words.push(String::new());
        }
        words.last_mut().expect("pushed above").push(c.to_ascii_lowercase());
        before = Some(c);
    }
    words.retain(|word| !word.is_empty() && word != "ib");
    words
}
