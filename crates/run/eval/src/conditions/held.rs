// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a register holds where a run reads it, from the value the machine left there.

use xxmi_logic::symbolic::Leaf;
use super::{cell_of, is_game, positions, slot_of, standing, Binding, Conditions, Saver};
use xxmi_bound::NULL;

impl Conditions {
    pub(super) fn binding(&self, leaf: Leaf) -> Binding<'_> {
        match leaf.modelled() {
            Leaf::Num(n) if n == NULL => Binding::Null,
            Leaf::Num(n) if is_game(n) => self.bindings().nth(slot_of(n).wrapping_sub(1)).map_or(Binding::Game, |name| match cell_of(n).and_then(|cell| self.savers.get(&cell)) {
                Some(&Saver { row, kept: true, .. }) => Binding::Kept(name, row),
                saver => Binding::Saved(name, saver.and_then(|saver| saver.row)),
            }),
            Leaf::Num(n) => standing(n).and_then(|at| self.bindings().nth(at)).filter(|name| !name.is_empty()).map_or(Binding::Unknown, |name| Binding::Resource(name)),
            Leaf::Unknown | Leaf::Lost | Leaf::Input(_) | Leaf::Clock(_) | Leaf::Sighted(_) | Leaf::Screen(..) | Leaf::Either(_) | Leaf::Fractional(_) => Binding::Unknown,
        }
    }

    pub(super) fn held_at(&self, at: u32, leaf: Leaf) -> Binding<'_> {
        match self.binding(leaf) {
            held @ Binding::Saved(name, Some(_)) if positions(name) && self.bindings().nth(at as usize).is_some_and(|own| own == name) => held,
            Binding::Saved(name, _) if self.bindings().nth(at as usize).is_some_and(|own| own == name || params_at(own, name)) => Binding::Game,
            held @ (Binding::Resource(_) | Binding::Saved(..)) => match leaf {
                Leaf::Num(n) => placed(n).and_then(|place| self.merged_at(at, place)).unwrap_or(held),
                _ => held,
            },
            held => held,
        }
    }
}

fn placed(n: f64) -> Option<usize> {
    match is_game(n) {
        true => slot_of(n).checked_sub(1),
        false => standing(n),
    }
}

// The loader binds its parameters at `t120` of every stage itself, so a line binding them there leaves it as it was.
fn params_at(register: &str, name: &str) -> bool {
    name == "iniparams" && xxmi_syntax::params_slot(register)
}
