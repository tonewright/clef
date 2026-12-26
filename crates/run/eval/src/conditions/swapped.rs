// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a slot the game texture's own identity decides holds, by that texture's hash.

use super::{Binding, Conditions};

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

