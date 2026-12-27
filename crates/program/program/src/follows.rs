// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The overrides that draw in a part's draw after the part's own section: the loader runs every section claiming a draw,
//! by `match_priority` and then by name, and what one binds holds for the next, so an index-buffer section's
//! `drawindexed = auto` draws the buffer the part's section bound.

use xxmi_syntax::SectionKind;

use crate::{Index, Lowered, Section, Stmt};

pub(crate) fn follows(program: &Lowered) -> Vec<(usize, usize)> {
    let draws = |section: &Section| {
        let mut any = false;
        Stmt::each(&section.body, &mut |stmt| any |= matches!(stmt, Stmt::Line { draws: true, .. }));
        any
    };
    let order = |section: &Section| (section.priority(), section.name.to_ascii_lowercase());
    let mut out = Vec::new();
    for (at, part) in program.sections.iter().enumerate().filter(|(_, section)| section.kind == SectionKind::TextureOverride && section.range.is_some()) {
        let Some(hash) = part.hash() else { continue };
        let after = program.sections.iter().enumerate().filter(|(_, other)| other.kind == SectionKind::TextureOverride && other.range.is_none());
        let after = after.filter(|(_, other)| other.hash().is_some_and(|theirs| theirs.eq_ignore_ascii_case(hash)) && order(other) > order(part) && draws(other));
        out.extend(after.map(|(follower, _)| (at, follower)));
    }
    out
}

impl Index {
    /// Each part's section beside a section that draws in the part's draw after it, both lowercased, in file order.
    pub fn followed(&self) -> Vec<(&str, &str)> {
        let mut named: Vec<(usize, &str)> = self.sections.iter().map(|(name, &at)| (at, name.as_str())).collect();
        named.sort_unstable();
        let name = |at: usize| named.binary_search_by_key(&at, |&(had, _)| had).ok().map(|found| named[found].1);
        self.follows.iter().filter_map(|&(part, after)| Some((name(part)?, name(after)?))).collect()
    }
}
