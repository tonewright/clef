// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::super::super::expr::Value;
use super::super::super::symbolic::{self, input, num, unknown, Sym};
use super::Machine;

type Held<'h> = (&'h mut [bool], &'h mut [Option<Box<[f64]>>]);

pub(super) fn cell(told: Option<(&str, &[f64])>, (held, domains): Held<'_>, (fallback, named): (&mut Vec<Sym>, &mut Vec<String>)) -> Option<u32> {
    let (variable, values) = told?;
    let cell = fallback.len();
    (held[cell], domains[cell]) = (true, Some(values.into()));
    fallback.push(input(cell as u32));
    named.push(variable.to_string());
    Some(cell as u32)
}

impl Machine<'_> {
    pub(super) fn looked(&self, atoms: &[Value], slot: usize) -> Option<Sym> {
        let cell = self.look?;
        if !self.home() || atoms.get(slot) != Some(&Value::Unknown) {
            return None;
        }
        let atom = self.program.index.atoms.get(slot)?;
        let entry = || self.atom_set.checked_sub(1).and_then(|at| self.program.ranges().get(at).copied());
        let read = self.program.look_reads(atom, entry)?;
        let (_, values) = self.program.looks().told()?;
        if let [Some(one), rest @ ..] = &read[..] {
            if rest.iter().all(|other| other == &Some(*one)) {
                return Some(num(f64::from(*one)));
            }
        }
        let mut cases: Vec<(f64, Sym)> = values.iter().zip(read).map(|(&value, read)| (value, read.map_or_else(unknown, |d| num(f64::from(d))))).collect();
        cases.rotate_left(1);
        Some(symbolic::among(cell, &cases, &self.memo))
    }
}
