// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the game binds the textures an ini tags by their hash: a `ps-tN` test reads such a tag where its texture is
//! bound at the register, and not where another is.

use std::collections::BTreeSet;

use super::atoms::Held;
use super::Program;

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

impl Program {
    /// Each texture its sections tag by hash with a value a condition compares a pixel-stage texture register with, at
    /// each such register its conditions read a tag of.
    pub fn tags_tested(&self) -> BTreeSet<(u32, u32)> {
        let read = self.tags.textures.iter().filter(|tag| tag.read_by(&self.tags.tested.textures));
        let hashes: Vec<u32> = read.filter_map(|tag| u32::try_from(tag.hash?).ok()).collect();
        let registers = self.registers().filter(|(held, _, format)| *held == Held::Texture && !format);
        registers.flat_map(|(_, at, _)| hashes.iter().map(move |hash| (*hash, at))).collect()
    }
}
