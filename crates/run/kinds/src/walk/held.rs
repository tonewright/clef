// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The numbers the variables of a mod hold for good, settled over every ini of it before any is walked.

use std::collections::BTreeSet;
use xxmi_program::{Program, Stmt};
use xxmi_logic::expr::{self, Value};

/// By variable, the number `[Constants]` gives it where nothing else writes it, no key moves it and it is not `persist`,
/// in any of `programs`.
pub(in super::super) fn held(programs: &[&Program], maps: &[Vec<u32>], names: &[String], theirs: &BTreeSet<String>) -> Vec<Option<f64>> {
    let mut moved = vec![false; names.len()];
    if !theirs.is_empty() {
        for (i, name) in names.iter().enumerate() {
            moved[i] = xxmi_syntax::namespace::of_variable(name).is_some_and(|(ns, _)| theirs.contains(ns));
        }
    }
    for (program, map) in programs.iter().zip(maps) {
        let keyed = program.keys().iter().flat_map(|key| key.lists.iter().map(|(slot, _)| *slot).chain(key.unread.iter().copied()));
        let written = (0..map.len()).filter(|&slot| program.written_past_constants[slot] || program.persist[slot]);
        for id in written.chain(keyed).map(|slot| map[slot]).filter(|&id| id != u32::MAX) {
            moved[id as usize] = true;
        }
    }
    let mut held = vec![None; names.len()];
    for (program, map) in programs.iter().zip(maps) {
        let unknown = vec![Value::Unknown; program.index.atoms.len()];
        for stmt in program.section("constants").map_or(&[][..], |at| &program.sections[at].body[..]) {
            match stmt {
                // A post write runs after the ordinary initializers, regardless of its source position.
                // Treat it as a moving value here, including when another initializer reads it.
                Stmt::Set { slot, value: Some(value), post: false, .. } if map[*slot] != u32::MAX => {
                    let id = map[*slot] as usize;
                    held[id] = number(program, *value, map, &held, &unknown).filter(|_| !moved[id]);
                    moved[id] |= held[id].is_none();
                }
                _ => xxmi_program::written(std::slice::from_ref(stmt), &mut |slot| {
                    if let Some(id) = Some(map[slot]).filter(|&id| id != u32::MAX) {
                        (held[id as usize], moved[id as usize]) = (None, true);
                    }
                }),
            }
        }
    }
    held
}

/// What `value` comes to over the numbers `held`, where it reads nothing else.
pub(super) fn number(program: &Program, value: expr::Expr, map: &[u32], held: &[Option<f64>], unknown: &[Value]) -> Option<f64> {
    let look = |slot: usize| held.get(map[slot] as usize).copied().flatten().map_or(Value::Unknown, Value::Num);
    match expr::eval(&program.nodes, value, &look, unknown) {
        Value::Num(n) => Some(n),
        Value::Unknown => None,
    }
}
