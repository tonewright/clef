// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tables a run's slots read as where the game texture's own identity decides them.

use super::super::symbolic::Leaf;
use super::{Binding, Conditions};

#[derive(Debug, Clone, Default)]
pub(crate) struct Swaps {
    pub(crate) hashes: Vec<u32>,
    pub(crate) tables: Vec<(u32, Vec<Leaf>)>,
}

impl Swaps {
    pub(crate) fn cut(table: u32) -> Leaf {
        Leaf::Num(-f64::from(table) - 1.0)
    }

    pub(super) fn table(&self, leaf: Leaf) -> Option<u32> {
        let Leaf::Num(n) = leaf else { return None };
        (n < 0.0).then(|| (-n - 1.0) as u32).filter(|&table| (table as usize) < self.tables.len())
    }

    pub(super) fn otherwise(&self, leaf: Leaf) -> Leaf {
        self.table(leaf).map_or(leaf, |table| self.tables[table as usize].1[0])
    }
}

/// What a slot the game texture's own identity decides holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Swap<'a> {
    /// By each hash the checked sections name, ascending, what the slot holds where the game binds it.
    pub named: Vec<(u32, Binding<'a>)>,
    /// What it holds where the game binds a texture no section names.
    pub otherwise: Binding<'a>,
}

impl Conditions {
    /// The table one of [`super::Run::swaps`] names.
    pub fn swap(&self, table: u32) -> Option<Swap<'_>> {
        let (at, row) = self.swaps.tables.get(table as usize)?;
        let (otherwise, named) = row.split_first()?;
        let named = self.swaps.hashes.iter().zip(named).map(|(&hash, &leaf)| (hash, self.held_at(*at, leaf))).collect();
        Some(Swap { named, otherwise: self.held_at(*at, *otherwise) })
    }
}

