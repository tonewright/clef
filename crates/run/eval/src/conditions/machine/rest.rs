// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use fx_hash::FxMap;
use xxmi_logic::symbolic::{lost, unknown, Sym};

use super::{Cell, Machine};
use xxmi_program::CYCLE;

impl Machine<'_> {
    pub(super) fn lay_rest(&mut self, given: &FxMap<String, Sym>) {
        let program = self.program;
        let (slots, bindings) = (program.index.names.len(), program.index.bindings.len());
        let declared = |cell: usize| program.zero[cell] || self.beside.as_ref().is_some_and(|b| b.declared.contains(&cell));
        let own = (0..slots).map(|slot| (slot, declared(slot), program.index.names[slot].as_str()));
        let extra = self.beside.iter().flat_map(|b| b.extra.iter().enumerate()).filter_map(|(at, cell)| match cell {
            Cell::Variable { zero, name: Some(name) } => Some((slots + bindings + at, *zero, name.as_str())),
            _ => None,
        });
        let past = |cell: usize| program.written_past_constants.get(cell).copied().unwrap_or(false) || self.beside.as_ref().is_some_and(|b| b.past.contains(&cell));
        let laid: Vec<(usize, Sym)> = own
            .chain(extra)
            .filter(|&(cell, zero, _)| zero && !self.held[cell] && !past(cell))
            .filter_map(|(cell, _, name)| Some((cell, given.get(name)?.clone())))
            .collect();
        for (cell, value) in laid {
            self.values[cell] = Some(value);
        }
    }

    /// A key is pressed in any frame of the round it rests in, so what differs between its `frames` is unknown to one, but
    /// for the `counted`, past every test in each.
    pub(super) fn turning(&mut self, frames: &[Vec<Option<Sym>>], counted: &[usize]) {
        for cell in (0..self.values.len()).filter(|cell| !counted.contains(cell)) {
            if frames.iter().any(|values| values[cell] != frames[0][cell]) {
                self.values[cell] = Some(unknown());
            }
        }
    }

    /// Gives up what still moves after the frames of `history`, but, while `patient`, what goes round in a few of them
    /// and a counter past its tests. It is unknown in every frame after, so less moves each time and the program comes
    /// to rest.
    pub(super) fn loosen(&mut self, history: &[Vec<Option<Sym>>], patient: bool) {
        let of = |back: usize, cell: usize| &history[history.len() - 1 - back][cell];
        let round = |cell: usize| (1..=(history.len() / 2).min(CYCLE)).any(|by| (0..by).all(|at| of(at, cell) == of(at + by, cell)));
        let moving = (0..self.values.len()).filter(|&cell| (1..history.len()).any(|back| of(back, cell) != of(0, cell)));
        let given_up: Vec<usize> = moving.filter(|&cell| !patient || !round(cell) && !self.passed(cell, [2, 1, 0].map(|back| of(back, cell)), 2)).collect();
        given_up.iter().for_each(|&cell| (self.given_up[cell], self.values[cell]) = (true, Some(lost())));
        self.loose.extend(given_up);
    }
}
