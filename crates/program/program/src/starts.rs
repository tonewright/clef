// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What `[Constants]` leaves a variable at, in one ini and across a load set. The loader runs the declarations of every
//! ini, then the lines that set, then the `post` ones; a set under an `if`, or to no plain number, is not worked out.

use fx_hash::{FxMap, FxSet};
use xxmi_logic::expr::Node;

use crate::program::{Program, Stmt};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Turn {
    Declares,
    Sets,
    Post,
}

const TURNS: [Turn; 3] = [Turn::Declares, Turn::Sets, Turn::Post];

fn numbers<'a>(body: &'a [Stmt], globals: &'a [bool], nodes: &'a [Node]) -> impl Iterator<Item = (Turn, usize, f64)> + 'a {
    let mut met: FxSet<usize> = FxSet::default();
    body.iter().filter_map(move |stmt| {
        let Stmt::Set { slot, value: Some(value), post, .. } = stmt else { return None };
        let turn = match (met.insert(*slot) && globals.get(*slot) == Some(&true), *post) {
            (true, _) => Turn::Declares,
            (false, false) => Turn::Sets,
            (false, true) => Turn::Post,
        };
        Some((turn, *slot, value.number(nodes)?))
    })
}

pub(crate) fn started(body: &[Stmt], nodes: &[Node]) -> Vec<(usize, f64)> {
    let mut out: Vec<(usize, f64)> = Vec::new();
    let mut at: FxMap<usize, usize> = FxMap::default();
    let lines: Vec<(Turn, usize, f64)> = numbers(body, &[], nodes).collect();
    for turn in TURNS {
        for &(_, slot, number) in lines.iter().filter(|line| line.0 == turn) {
            match at.get(&slot) {
                Some(&at) => out[at].1 = number,
                None => {
                    at.insert(slot, out.len());
                    out.push((slot, number));
                }
            }
        }
    }
    out
}

/// The number each namespaced variable starts at across a load set, whose `[Constants]` the loader runs as one: the
/// first declaration of it, then the last line of any ini that sets it, a `post` one after the others.
pub fn declared<'a>(programs: &[&'a Program]) -> FxMap<&'a str, f64> {
    let lines = |program: &&'a Program| {
        let program = *program;
        let body = program.section("constants").map_or(&[][..], |at| &program.sections[at].body[..]);
        numbers(body, &program.globals, &program.nodes).map(|(turn, slot, number)| (turn, program.index.names[slot].as_str(), number))
    };
    let lines: Vec<(Turn, &str, f64)> = programs.iter().flat_map(lines).filter(|(_, name, _)| name.starts_with('\\')).collect();
    let mut out: FxMap<&str, f64> = FxMap::default();
    for turn in TURNS {
        for &(_, name, number) in lines.iter().filter(|line| line.0 == turn) {
            match turn {
                Turn::Declares => _ = out.entry(name).or_insert(number),
                Turn::Sets | Turn::Post => _ = out.insert(name, number),
            }
        }
    }
    out
}
