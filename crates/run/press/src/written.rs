// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeSet;

use xxmi_eval::Conditions;
use xxmi_program::{Program, Stmt};
use xxmi_logic::expr::{eval, reads, Expr, Value};

/// What each `[Key*]` of a program writes, in its order: by position, and by piece past the press's own values, each
/// name and value written and whether it is ever taken, but not where.
pub type Written = Vec<BTreeSet<(usize, usize, String, u64)>>;

/// What each `[Key*]` of `program` writes in the run `found`.
pub fn written(program: &Program, found: &Conditions) -> Written {
    let pair = |(name, value): &(String, f64)| (name.to_ascii_lowercase(), value.to_bits());
    let named = |(name, _): &(String, _)| (name.to_ascii_lowercase(), u64::MAX);
    let mut out = Vec::new();
    for key in program.keys() {
        let mut one = BTreeSet::new();
        for (at, p) in found.pressed(&key.section).iter().enumerate() {
            let written = p.sets.iter().map(pair).chain(p.before.iter().chain(&p.after).map(named));
            let taken = std::iter::once((String::new(), u64::from(p.guard.is_never())));
            one.extend(taken.chain(written).map(|(name, value)| (at, usize::MAX, name, value)));
            for (piece, piece_of) in p.groups.iter().flatten().enumerate() {
                let taken = std::iter::once((String::new(), u64::from(piece_of.when.is_never())));
                one.extend(taken.chain(piece_of.sets.iter().map(pair)).map(|(name, value)| (at, piece, name, value)));
            }
        }
        out.push(one);
    }
    out
}

/// The variables a press of `program` is taken by or writes by in the run `found`, lowercased.
pub fn read(program: &Program, found: &Conditions) -> BTreeSet<String> {
    let positions = program.keys().iter().flat_map(|key| found.pressed(&key.section));
    let tests = positions.flat_map(|position| std::iter::once(&position.guard).chain(position.groups.iter().flatten().map(|piece| &piece.when)));
    tests.flat_map(|when| when.support()).map(str::to_ascii_lowercase).collect()
}

/// Whether a press writes `name` in one of the runs `found`, each of the first of `programs` in turn, but none would in a
/// run that takes no step of it: each line that sets it to a number or by `time` stands under a test it fails at all of
/// `values`, but for the numbers `[Constants]` sets.
pub fn only_steps(programs: &[Program], found: &[Conditions], (name, values): (&str, &[f64])) -> bool {
    let written = |(program, found): (&Program, &Conditions)| program.keys().iter().flat_map(|key| found.pressed(&key.section)).any(|position| position.before.iter().chain(&position.after).any(|(written, _)| written == name));
    programs.iter().zip(found).any(written)
        && programs.iter().all(|program| {
            let own = program.index.slots.get(name).map(|&own| Own { program, slot: own, values });
            own.is_none_or(|own| !program.sections.iter().any(|section| own.given(&section.body, section.name != "constants")))
        })
}

struct Own<'a> {
    program: &'a Program,
    slot: usize,
    values: &'a [f64],
}

impl Own<'_> {
    fn given(&self, body: &[Stmt], numbers: bool) -> bool {
        body.iter().any(|stmt| match stmt {
            Stmt::Set { slot, value: Some(value), .. } => *slot == self.slot && (numbers && value.number(&self.program.nodes).is_some() || self.timed(*value)),
            Stmt::If(arms) => arms.iter().any(|(test, body)| test.is_none_or(|test| self.may(test)) && self.given(body, numbers)),
            _ => false,
        })
    }

    fn may(&self, test: Expr) -> bool {
        let atoms = vec![Value::Unknown; self.program.index.atoms.len()];
        let holds = |at: f64| eval(&self.program.nodes, test, &|slot| if slot == self.slot { Value::Num(at) } else { Value::Unknown }, &atoms);
        self.values.iter().any(|&at| !matches!(holds(at), Value::Num(0.0)))
    }

    fn timed(&self, value: Expr) -> bool {
        let (mut slots, mut atoms) = (Vec::new(), Vec::new());
        reads(&self.program.nodes, value, &mut slots, &mut atoms);
        atoms.into_iter().any(|atom| self.program.index.atoms[atom] == "time")
    }
}

/// Whether a press writes a value, by a run that knows all it writes there, only while the input `name` is not at `at`.
/// What it writes `name` itself is not asked.
pub fn writes_less(program: &Program, found: &Conditions, (name, at): (&str, i32)) -> bool {
    program.keys().iter().flat_map(|key| found.pressed(&key.section)).any(|position| {
        let asked = |set: &str| set != name && !position.unsaid.iter().any(|unsaid| unsaid == set);
        let pieces = || position.groups.iter().flatten().filter(|piece| !piece.when.is_never());
        let written = |held: bool| -> BTreeSet<(&str, u64)> {
            let taken = pieces().filter(|piece| !held || !piece.when.fixed(name, at).is_never());
            taken.flat_map(|piece| &piece.sets).filter(|(set, _)| asked(set)).map(|(set, value)| (set.as_str(), value.to_bits())).collect()
        };
        written(true).len() < written(false).len()
    })
}
