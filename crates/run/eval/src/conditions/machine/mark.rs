// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::super::super::expr::Value;
use crate::Program;
use super::super::super::symbolic::{Leaf, Sym};
use super::super::super::Host;
use super::Machine;

pub(super) struct Mark {
    atom: usize,
    cell: usize,
    own: f64,
    merged: Vec<usize>,
    away: Vec<Vec<Value>>,
}

pub(super) fn of(program: &Program, host: &dyn Host, sets: &[Vec<Value>], pools: &xxmi_host::pools::Pools) -> Option<Mark> {
    let read_at = host.merger()?.read_at;
    let atom = program.index.atoms.iter().position(|atom| atom.eq_ignore_ascii_case(read_at))?;
    if !sets.iter().any(|set| matches!(set[atom], Value::Num(_))) {
        return None;
    }
    let at = program.index.bindings.iter().position(|bound| bound.eq_ignore_ascii_case(read_at))?;
    let away = sets.iter().map(|set| set.iter().enumerate().map(|(n, value)| if n == atom { Value::Unknown } else { *value }).collect()).collect();
    let merged = program.index.bindings.iter().enumerate().filter(|(_, name)| pools.holds(name)).map(|(at, _)| at).collect();
    Some(Mark { atom, cell: program.index.names.len() + at, own: crate::unbound(read_at, at), merged, away })
}

impl Mark {
    pub(super) fn pin(&mut self, part: usize, atom: usize, value: Value) {
        if atom != self.atom {
            self.away[part][atom] = value;
        }
    }
}

impl Machine<'_> {
    pub(super) fn unmarked(&self, look: &dyn Fn(usize) -> Sym, home: bool) -> Option<&[Value]> {
        let mark = self.mark.as_ref().filter(|_| home)?;
        let own = match look(mark.cell).constant() {
            Some(&Leaf::Num(n)) if crate::is_game(n) => super::super::slot_of(n) == super::super::slot_of(mark.own) || super::super::slot_of(n).checked_sub(1).is_some_and(|at| mark.merged.contains(&at)),
            Some(&Leaf::Num(n)) => crate::standing(n).is_some_and(|at| mark.merged.contains(&at)),
            _ => false,
        };
        (!own).then(|| mark.away[self.atom_set].as_slice())
    }
}
