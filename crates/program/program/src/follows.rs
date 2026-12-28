// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The overrides that draw in a part's draw after the part's own section: the loader runs every section claiming a draw,
//! by `match_priority` and then by name, and what one binds holds for the next, so an index-buffer section's
//! `drawindexed = auto` draws the buffer the part's section bound.

use fx_hash::FxMap;
use xxmi_syntax::SectionKind;

use crate::{Index, Lowered, Section, Stmt};

// Every part of a mesh is paired with every section drawing after it, so a few thousand lines could ask for millions of
// pairs. Past this the mod is given up: real mods seldom have one.
const PAIRS: usize = 1 << 18;

pub(crate) fn follows(program: &Lowered) -> Vec<(usize, usize)> {
    let draws = |section: &Section| {
        let mut any = false;
        Stmt::each(&section.body, &mut |stmt| any |= matches!(stmt, Stmt::Line { draws: true, .. }));
        any
    };
    let overrides = || program.sections.iter().enumerate().filter(|(_, section)| section.kind == SectionKind::TextureOverride);
    let mut drawing: FxMap<String, Vec<(usize, &Section)>> = FxMap::default();
    for (at, section) in overrides().filter(|(_, section)| section.range.is_none()) {
        if let Some(hash) = section.hash().filter(|_| draws(section)) {
            drawing.entry(hash.to_ascii_lowercase()).or_default().push((at, section));
        }
    }
    let mut out = Vec::new();
    for (at, part) in overrides().filter(|(_, section)| section.range.is_some()) {
        let after = part.hash().and_then(|hash| drawing.get(&hash.to_ascii_lowercase())).into_iter().flatten();
        out.extend(after.filter(|(_, other)| other.order() > part.order()).map(|&(follower, _)| (at, follower)));
        if out.len() > PAIRS {
            xxmi_logic::give_up();
        }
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
