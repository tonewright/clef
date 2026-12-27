// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a written value weighs: past the budget it is given up.

use xxmi_logic::{symbolic::{lost, Leaf, Sym}};
use xxmi_logic::expr::Expr;
use xxmi_program::Stmt;
use super::Machine;

// A value given up grows again under the switches after it, so a run pays the budget once a regrowth: 4.6 s at four times
// it. A menu's places are held to it too (`click/places.rs`), and with them its pages (`clicked.rs`).
pub(super) const BUDGET: usize = xxmi_logic::Diagram::<bool>::BUDGET;

pub(super) fn holds_lost(value: &Sym) -> bool {
    value.leaves().any(|leaf| *leaf == Leaf::Lost)
}

impl Machine<'_> {
    pub(super) fn weigh(&mut self, cell: usize, value: Sym) -> Sym {
        self.work.spent.took(value.size());
        // Another ini gave it up in a section this one does not have, so it is told by the variable.
        self.given_up[cell] |= self.resting_away && holds_lost(&value);
        if value.size() <= BUDGET {
            return value;
        }
        self.given_up[cell] = true;
        lost()
    }

    // A condition is over whole numbers, so none tells a draw a value between two of them decides.
    fn fractional(&self) -> Vec<String> {
        let (nodes, names) = (&self.program.nodes, &self.program.index.names);
        let moves = |slot: usize| self.domains.get(slot).and_then(Option::as_ref).is_some_and(|values| values.iter().any(|value| value.fract() != 0.0));
        let (mut slots, mut atoms) = (Vec::new(), Vec::new());
        let mut tested = |when: Expr| xxmi_logic::expr::reads(nodes, when, &mut slots, &mut atoms);
        let shows = |stmt: &Stmt| match stmt {
            Stmt::Line { shows, .. } => *shows,
            Stmt::Run { to: Some(to), .. } => self.program.sections[*to].shows,
            _ => false,
        };
        for section in &self.program.sections {
            Stmt::each(&section.body, &mut |stmt| if let Stmt::If(arms) = stmt {
                if arms.iter().any(|(_, body)| Stmt::any(body, &shows)) {
                    arms.iter().filter_map(|(when, _)| *when).for_each(&mut tested);
                }
            });
        }
        self.program.keys().iter().flat_map(|key| key.conditions.iter().flatten()).for_each(|&when| tested(when));
        slots.sort_unstable();
        slots.dedup();
        slots.into_iter().filter(|&slot| moves(slot)).map(|slot| format!("${}", names[slot])).collect()
    }

    pub(super) fn given_up(&self) -> Vec<String> {
        let names = self.memo.names();
        let spelled = |cell: usize| match names[cell].as_str() {
            "" => self.binding(cell).map(str::to_string),
            name => Some(xxmi_program::parameter_of(name).map_or_else(|| format!("${name}"), str::to_string)),
        };
        let mut out: Vec<String> = self.given_up.iter().enumerate().filter(|(_, up)| **up).filter_map(|(cell, _)| spelled(cell)).collect();
        out.extend(self.fractional());
        out.extend(self.work.wide.iter().map(|section| format!("[{section}]")));
        out.sort_unstable();
        out.dedup();
        out
    }
}
