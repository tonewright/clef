// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a written value weighs: past the budget it is given up.

use super::super::super::symbolic::{unknown, Sym};
use super::Machine;

// A value given up grows again under the switches after it, so a run pays the budget once a regrowth: 4.6 s at four times
// it. A menu's places are held to it too (`click/places.rs`), and with them its pages (`clicked.rs`).
pub(super) const BUDGET: usize = xxmi_logic::Diagram::<bool>::BUDGET;

impl Machine<'_> {
    pub(super) fn weigh(&mut self, cell: usize, value: Sym) -> Sym {
        if value.size() <= BUDGET {
            return value;
        }
        self.given_up[cell] = true;
        unknown()
    }

    pub(super) fn given_up(&self) -> Vec<String> {
        let names = self.memo.names();
        let spelled = |cell: usize| match names[cell].as_str() {
            "" => self.binding(cell).map(str::to_string),
            name => Some(format!("${name}")),
        };
        let mut out: Vec<String> = self.given_up.iter().enumerate().filter(|(_, up)| **up).filter_map(|(cell, _)| spelled(cell)).collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}
