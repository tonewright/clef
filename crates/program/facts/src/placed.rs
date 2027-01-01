// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the game binds the textures an ini tags by their hash: a `ps-tN` test reads such a tag where its texture is
//! bound at the register, and not where another is, where the part binds it at another register or where it binds it at
//! none.

use std::collections::BTreeMap;

type Part = (u32, u32);

#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Placed(BTreeMap<(Part, u64), Vec<(u32, bool)>>);

impl Placed {
    pub(crate) fn push(&mut self, part: Part, register: u32, hash: u64, bound: bool) {
        self.0.entry((part, hash)).or_default().push((register, bound));
    }

    pub(crate) fn nowhere(&mut self, part: Part, hash: u64) {
        self.0.insert((part, hash), Vec::new());
    }

    pub(crate) fn without(&self, part: Part) -> Self {
        Self(self.0.iter().filter(|((at, _), held)| *at != part || !held.iter().any(|(_, bound)| *bound)).map(|(key, held)| (*key, held.clone())).collect())
    }

    pub(crate) fn bound(&self, mut parts: impl Iterator<Item = Part>, register: u32, hash: u64) -> Option<bool> {
        let answer = |part: Part| {
            let held = self.0.get(&(part, hash))?;
            let here = held.iter().find(|(at, _)| *at == register).map(|(_, bound)| *bound);
            here.or_else(|| (held.is_empty() || held.iter().any(|(_, bound)| *bound)).then_some(false))
        };
        let one = answer(parts.next()?)?;
        parts.all(|part| answer(part) == Some(one)).then_some(one)
    }
}
