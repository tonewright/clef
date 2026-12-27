// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_logic::symbolic::{num, Leaf, Sym};
use super::super::{cell_of, saved, slot_of, unsaved_of};
use xxmi_swapped::identified;
use super::Machine;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Saver {
    pub(crate) row: Option<usize>,
    pub(crate) kept: bool,
    pub(crate) parted: bool,
}

impl Machine<'_> {
    pub(super) fn copied(&mut self, at: usize, to: usize) -> Sym {
        match (&self.values[at], self.fallback[at].constant()) {
            (None, Some(&Leaf::Num(n))) if xxmi_bound::is_game(n) => {
                let row = self.row;
                self.saved_by(to, Saver { row: Some(row), kept: false, parted: self.parted });
                num(saved(n, to))
            }
            (Some(held), Some(&own @ Leaf::Num(n))) if xxmi_bound::is_game(n) && identified(held) => {
                let copy = held.map(|&leaf| if leaf == own { Leaf::Num(saved(n, to)) } else { leaf });
                self.saved_by(to, Saver { row: Some(self.row), kept: false, parted: self.parted });
                copy
            }
            (Some(held), _) if self.presenting() && held.leaves().any(|&leaf| saved_cell(leaf).is_some()) => {
                let held = held.clone();
                self.kept_past_present(&held, to)
            }
            (held, _) => self.unsaved(to, self.resolved(at as u32, held)),
        }
    }

    // A copy another ini tells of is numbered by that one's cells.
    pub(super) fn saver(&self, cell: usize) -> Option<Saver> {
        (cell < self.savers.len()).then(|| self.savers[cell]).flatten()
    }

    fn saved_by(&mut self, to: usize, saver: Saver) {
        let had = self.savers[to];
        self.savers[to] = Some(had.map_or(saver, |one| Saver { row: one.row.filter(|&had| Some(had) == saver.row), kept: one.kept && saver.kept, parted: one.parted && saver.parted }));
    }

    fn presenting(&self) -> bool {
        self.home() && self.program.section("present").and_then(|at| self.program.index.entries[at]) == Some(self.row)
    }

    fn kept_past_present(&mut self, held: &Sym, to: usize) -> Sym {
        let rows: Vec<Option<usize>> = held.leaves().filter_map(|&leaf| saved_cell(leaf)).map(|cell| self.saver(cell).and_then(|saver| saver.row)).collect();
        let row = rows.first().copied().flatten().filter(|&row| rows.iter().all(|&had| had == Some(row)));
        self.saved_by(to, Saver { row, kept: true, parted: false });
        held.map(|&leaf| match leaf {
            Leaf::Num(n) if saved_cell(leaf).is_some() => Leaf::Num(saved(unsaved_of(n), to)),
            leaf => leaf,
        })
    }

    // A slot bound back where it was saved from is the game's own again: kept stamped, the branches that restore it
    // and those that never touched it stop meeting, and a run splits its calls. The vertices another override saved
    // are not: they are another draw's.
    fn unsaved(&self, to: usize, value: Sym) -> Sym {
        let Some(&Leaf::Num(own)) = self.fallback[to].constant() else { return value };
        if !xxmi_bound::is_game(own) {
            return value;
        }
        let another = |n: f64| self.positions == Some(to) && cell_of(n).and_then(|cell| self.saver(cell)?.row).is_some_and(|row| row != self.row);
        value.map(|&leaf| match leaf {
            Leaf::Num(n) if xxmi_bound::is_game(n) && slot_of(n) == slot_of(own) && !another(n) => Leaf::Num(own),
            leaf => leaf,
        })
    }
}

fn saved_cell(leaf: Leaf) -> Option<usize> {
    match leaf {
        Leaf::Num(n) => cell_of(n),
        _ => None,
    }
}
