// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use fx_hash::FxMap;
use xxmi_logic::symbolic::{unknown, Sym};

use super::{Cell, Machine};

impl Machine<'_> {
    pub(super) fn lay_rest(&mut self, given: &FxMap<String, Sym>) {
        let program = self.program;
        let (slots, bindings) = (program.index.names.len(), program.index.bindings.len());
        let own = (0..slots).map(|slot| (slot, program.zero[slot], program.index.names[slot].as_str()));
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

    pub(super) fn widen(&mut self, before: &[Option<Sym>]) -> bool {
        let moving: Vec<usize> = (0..before.len()).filter(|&cell| self.values[cell] != before[cell]).collect();
        if moving.is_empty() || moving.iter().any(|&cell| !self.watching.params.iter().any(|one| one.cell == cell)) {
            return false;
        }
        moving.iter().for_each(|&cell| self.values[cell] = Some(unknown()));
        true
    }
}
