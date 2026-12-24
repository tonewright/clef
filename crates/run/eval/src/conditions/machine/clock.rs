// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_logic::expr::{comes_round, eval, Expr, Value};
use xxmi_logic::symbolic::{num, Leaf, Sym};

use super::Machine;

impl Machine<'_> {
    pub(super) fn began(&self, slot: usize, value: Option<Expr>) -> Option<Sym> {
        let (value, program) = (value.filter(|_| self.resting[slot])?, self.here());
        let clock = program.index.atoms.iter().position(|atom| atom == "time")?;
        if !comes_round(&program.nodes, value, clock) {
            return None;
        }
        let look = |slot: usize| match self.resolved(self.cell(slot) as u32, &self.values[self.cell(slot)]).constant() {
            Some(&Leaf::Num(n)) => Value::Num(n),
            _ => Value::Unknown,
        };
        let mut atoms = vec![Value::Unknown; program.index.atoms.len()];
        atoms[clock] = Value::Num(0.0);
        match eval(&program.nodes, value, &look, &atoms) {
            Value::Num(n) => Some(num(n)),
            Value::Unknown => None,
        }
    }
}
