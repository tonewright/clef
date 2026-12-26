// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::cell::RefCell;

use super::super::filters::{Pinned, Pins};
use crate::Reach;
use crate::{Program, Stmt};
use fx_hash::FxSet;
use super::super::symbolic::{Joins, Leaf, Sym};
use xxmi_tried::{chosen, At, Read};
use super::super::Host;
use super::machine::{self, away, Beside, Under};
use super::{Binding, Conditions, Given, Inputs};

pub(super) fn run(programs: &[&Program], hosts: &[&dyn Host], reach: &[Reach], at: usize, (inputs, given): (&Inputs, &Given), joins: Option<&Joins>) -> Conditions {
    let mut found = settled(programs, hosts, reach, at, (inputs, given), joins);
    found.passes.slots = super::computes::Slots::of(programs, reach, at, &found.away);
    found
}

fn settled(programs: &[&Program], hosts: &[&dyn Host], reach: &[Reach], at: usize, (inputs, given): (&Inputs, &Given), joins: Option<&Joins>) -> Conditions {
    let (home, beside) = ((programs[at], hosts[at]), |pins: Option<&Pins>| Beside::of(programs, hosts, reach, at, pins));
    let under = super::super::filters::of(hosts[at]);
    let near = if reach[at].is_empty() { vec![false; programs.len()] } else { away(reach, at) };
    let near: Vec<&Program> = programs.iter().enumerate().filter(|(q, _)| *q == at || near[*q]).map(|(_, program)| *program).collect();
    let choices = xxmi_tried::choices(programs[at], &near, under);
    if choices.iter().all(|of| of.len() < 2) {
        return machine::run(home, (inputs, given), beside(None), Under { joins, ..Under::default() });
    }
    let own = Joins::default();
    let joins = joins.or(Some(&own));
    // Pinned at all, a run holds an atom set for each part.
    let base: Vec<Pinned> = choices.iter().map(|of| of[0].clone()).collect();
    let (named, mut tried) = machine::tried(home, (inputs, given), beside(Some(&base)), Under { pins: Some(&base), tries: &choices, joins });
    let (unread, statements) = (unread_sets(programs[at], inputs), named.index.statements.max(1));
    tried.trials.iter_mut().for_each(|trial| trial.ran.retain(|at, _| !unread.contains(&(at % statements))));
    let (ranges, places, asked) = (programs[at].ranges(), places(&named), RefCell::new(Vec::new()));
    let pick = |part: usize| {
        let (made, of) = tried.parts(part)?;
        let range = part.checked_sub(1).and_then(|k| ranges.get(k).copied()).unwrap_or((None, None));
        let binds = |register: u32| {
            let binds = programs[at].game_binds(range, register);
            asked.borrow_mut().push((range, register, binds));
            binds
        };
        let plain = |value: &Sym| value.constant().is_some_and(|&leaf| named.swaps.table(leaf).is_none());
        let read = Read { places: &places, sheet: &|value| sheet(&named, value), plain: &plain, binds: &binds };
        let given: Vec<&Pinned> = choices[part].iter().cycle().take(of.len()).collect();
        Some(chosen(&read, (&made, &of), &given, under.shader_base()))
    };
    let picked: Vec<Pinned> = (0..choices.len()).map(|part| pick(part).unwrap_or_else(|| base[part].clone())).collect();
    let mut found = machine::run(home, (inputs, given), beside(Some(&picked)), Under { pins: Some(&picked), joins, ..Under::default() });
    found.met_written |= named.met_written;
    found.binds = asked.into_inner();
    found
}

fn unread_sets(home: &Program, inputs: &Inputs) -> FxSet<usize> {
    let mut out = FxSet::default();
    for section in &home.sections {
        Stmt::each(&section.body, &mut |stmt| match stmt {
            Stmt::Set { slot, id, .. } if inputs.unread.contains(&home.index.names[*slot]) => drop(out.insert(*id)),
            _ => {}
        });
    }
    out
}

fn places(found: &Conditions) -> Vec<Option<At>> {
    let both = found.sheet_registers().into_iter().zip(found.sheet_roles());
    both.enumerate().map(|(slot, (register, role))| register.map(At::Register).or_else(|| role.map(|_| At::Role(slot)))).collect()
}

fn sheet<'a>(found: &'a Conditions, value: &Sym) -> Option<Option<&'a str>> {
    let Some(&leaf) = value.constant() else { return Some(None) };
    let named = |binding: Binding<'a>| match binding {
        Binding::Resource(name) => Some(name),
        _ => None,
    };
    if let Some(table) = found.swaps.table(leaf) {
        let (at, row) = &found.swaps.tables[table as usize];
        return row[1..].iter().chain(&row[..1]).find_map(|&leaf| named(found.held_at(*at, leaf))).map(Some);
    }
    match leaf {
        Leaf::Num(n) if n >= 2.0 => Some(named(found.binding(leaf))),
        _ => None,
    }
}

#[cfg(test)]
mod random_tests;
