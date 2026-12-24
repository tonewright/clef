// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A shader-derived variable: one a `[ShaderOverride*]` or `[ShaderRegex*]` section of a mod's inis writes, or one an
//! assignment anywhere in them gives a value read from one, that no key lists. A condition reading one that cannot hold
//! while each holds what `[Constants]` declares it, whatever anything else holds, is passed only once a shader those
//! sections name has drawn: its arm is marked, and a draw under it lies under a test of the game's shader.

use fx_hash::FxSet;
use xxmi_syntax::SectionKind;

use xxmi_logic::expr::{reads, Expr, Value};
use crate::shared_variable;
use crate::{is_local, is_parameter};
use crate::{Program, Stmt};
use xxmi_logic::symbolic::{self, decided, num, unknown, Memo};

fn same(programs: &[Program], p: usize, slot: usize) -> Vec<(usize, usize)> {
    match shared_variable(&programs[p], slot) {
        Some(name) => programs.iter().enumerate().filter_map(|(q, other)| Some((q, *other.index.slots.get(name)?))).collect(),
        None => vec![(p, slot)],
    }
}

/// A mod's inis, each arm marked whose condition reads a shader-derived variable and cannot hold while every one of
/// them holds what `[Constants]` declares: a draw under it is reached only once one of those shaders has drawn.
pub fn shader_derived(mut programs: Vec<Program>) -> Vec<Program> {
    let shader = |name: &str| matches!(SectionKind::of(name.as_bytes()), SectionKind::ShaderOverride | SectionKind::ShaderRegex);
    if !programs.iter().flat_map(|program| &program.sections).any(|section| shader(&section.name) && section.sets()) {
        return programs;
    }
    let keyed: FxSet<(usize, usize)> = programs.iter().enumerate().flat_map(|(p, program)| program.keys().iter().flat_map(|key| &key.lists).map(move |&(slot, _)| (p, slot))).flat_map(|(p, slot)| same(&programs, p, slot)).collect();
    let mut derived: Vec<Vec<bool>> = programs.iter().map(|program| vec![false; program.index.names.len()]).collect();
    let mut sets: Vec<(usize, usize, Option<Expr>, bool)> = Vec::new();
    for (p, program) in programs.iter().enumerate() {
        let plain = |slot: usize| !is_local(&program.index.names[slot]) && !is_parameter(&program.index.names[slot]) && !keyed.contains(&(p, slot));
        for section in &program.sections {
            Stmt::each(&section.body, &mut |stmt| match stmt {
                Stmt::Set { slot, value, .. } if plain(*slot) => sets.push((p, *slot, *value, shader(&section.name))),
                _ => {}
            });
        }
    }
    let (mut slots, mut grew) = (Vec::new(), true);
    while std::mem::take(&mut grew) {
        for &(p, slot, value, tags) in &sets {
            slots.clear();
            value.into_iter().for_each(|value| reads(&programs[p].nodes, value, &mut slots, &mut Vec::new()));
            if !derived[p][slot] && (tags || slots.iter().any(|read| derived[p][*read])) {
                same(&programs, p, slot).into_iter().for_each(|(q, at)| derived[q][at] = true);
                grew = true;
            }
        }
    }
    let mut rest: Vec<Vec<Option<f64>>> = derived.iter().map(|of| vec![None; of.len()]).collect();
    for (p, program) in programs.iter().enumerate() {
        for stmt in program.sections.iter().filter(|section| section.name == "constants").flat_map(|section| &section.body) {
            let Stmt::Set { slot, value: Some(value), .. } = stmt else { continue };
            let Some(number) = value.number(&program.nodes).filter(|_| derived[p][*slot]) else { continue };
            same(&programs, p, *slot).into_iter().for_each(|(q, at)| rest[q][at] = Some(number));
        }
    }
    let memo = Memo::new(Vec::new());
    for (program, rest) in programs.iter_mut().zip(&rest) {
        let mut marked = vec![false; program.nodes.len()];
        let unread = vec![Value::Unknown; program.index.atoms.len()];
        let look = |slot: usize| rest[slot].map_or_else(unknown, num);
        let mut mark = |stmt: &Stmt| {
            let Stmt::If(arms) = stmt else { return };
            for condition in arms.iter().filter_map(|(condition, _)| *condition) {
                marked[condition.0 as usize] = decided(&symbolic::eval(&program.nodes, condition, &look, &unread, &|_| None, &memo)) == Some(false);
            }
        };
        program.sections.iter().for_each(|section| Stmt::each(&section.body, &mut mark));
        program.unreached = marked;
    }
    programs
}
