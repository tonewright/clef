// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the game binds the textures an ini tags by their hash: a `ps-tN` test reads such a tag where its texture is
//! bound at the register, and not where another is.

use std::collections::BTreeSet;

type Part = (u32, u32);

#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Placed(Vec<(Part, u32, u64, bool)>);

impl Placed {
    pub(crate) fn push(&mut self, part: Part, register: u32, hash: u64, bound: bool) {
        self.0.push((part, register, hash, bound));
    }

    pub(crate) fn without(&self, part: Part) -> Self {
        let placed: BTreeSet<u64> = self.0.iter().filter(|(at, .., bound)| *at == part && *bound).map(|(_, _, hash, _)| *hash).collect();
        Self(self.0.iter().filter(|(at, _, hash, _)| *at != part || !placed.contains(hash)).copied().collect())
    }

    pub(crate) fn bound(&self, mut parts: impl Iterator<Item = Part>, register: u32, hash: u64) -> Option<bool> {
        let answer = |part: Part| self.0.iter().find(|(at, held, of, _)| (*at, *held, *of) == (part, register, hash)).map(|(.., bound)| *bound);
        let one = answer(parts.next()?)?;
        parts.all(|part| answer(part) == Some(one)).then_some(one)
    }
}
