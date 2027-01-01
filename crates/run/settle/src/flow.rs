// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which variables an override can move: the ones it writes and everything the program computes from them, so a
//! sighting runs the program only over the hashes a variable depends on. One graph a load set, built once: a variable
//! leads to each it feeds, and to each section run under a test of it, which leads to what that section writes.

use std::collections::BTreeSet;

use xxmi_program::{Program, Reach, Stmt};
use xxmi_logic::expr::{self, Expr};

pub(super) struct Flow {
    // In name order, so a set of these orders as one of the names does.
    names: Vec<String>,
    slots: Vec<Vec<u32>>,
    firsts: Vec<u32>,
    into: Vec<Vec<u32>>,
    from: Vec<Vec<u32>>,
}

#[derive(Clone, Copy)]
pub(super) struct Inis<'a> {
    pub(super) programs: &'a [&'a Program],
    pub(super) reach: &'a [Reach],
}

impl Flow {
    pub(super) fn of(inis: Inis<'_>) -> Flow {
        let mut names: Vec<&String> = inis.programs.iter().flat_map(|program| &program.index.names).collect();
        names.sort_unstable();
        names.dedup();
        let slot = |name: &String| names.binary_search(&name).expect("every program's names are gathered") as u32;
        let slots = inis.programs.iter().map(|program| program.index.names.iter().map(slot).collect()).collect();
        let mut nodes = names.len() as u32;
        let firsts = inis.programs.iter().map(|program| {
            let first = nodes;
            nodes += program.sections.len() as u32;
            first
        }).collect();
        let mut flow = Flow { names: names.into_iter().cloned().collect(), slots, firsts, into: vec![Vec::new(); nodes as usize], from: vec![Vec::new(); nodes as usize] };
        for (p, program) in inis.programs.iter().enumerate() {
            for (at, section) in program.sections.iter().enumerate() {
                flow.body(inis, (p, flow.section((p, at))), &section.body, &mut Vec::new());
            }
        }
        for (at, into) in flow.into.iter_mut().enumerate() {
            into.sort_unstable();
            into.dedup();
            into.iter().for_each(|&to| flow.from[to as usize].push(at as u32));
        }
        flow
    }

    fn body(&mut self, inis: Inis<'_>, (p, section): (usize, u32), stmts: &[Stmt], guards: &mut Vec<u32>) {
        for stmt in stmts {
            match stmt {
                Stmt::Set { slot, value, .. } => {
                    let held = guards.len();
                    guards.extend(value.iter().flat_map(|&value| self.reads(inis, (p, value))));
                    self.led(section, guards, self.slots[p][*slot]);
                    guards.truncate(held);
                }
                Stmt::If(arms) => {
                    let held = guards.len();
                    for (condition, arm) in arms {
                        guards.extend(condition.iter().flat_map(|&condition| self.reads(inis, (p, condition))));
                        self.body(inis, (p, section), arm, guards);
                    }
                    guards.truncate(held);
                }
                Stmt::Run { to, id, .. } => {
                    let there = inis.reach[p].run(p, *to, *id);
                    if let Some(there) = there {
                        self.led(section, guards, self.section(there));
                    }
                }
                _ => {}
            }
        }
    }

    fn led(&mut self, section: u32, guards: &[u32], to: u32) {
        guards.iter().chain([&section]).for_each(|&from| self.into[from as usize].push(to));
    }

    fn reads(&self, inis: Inis<'_>, (p, expr): (usize, Expr)) -> Vec<u32> {
        let mut slots = Vec::new();
        expr::reads(&inis.programs[p].nodes, expr, &mut slots, &mut Vec::new());
        slots.into_iter().map(|slot| self.slots[p][slot]).collect()
    }

    pub(super) fn section(&self, (p, at): (usize, usize)) -> u32 {
        self.firsts[p] + at as u32
    }

    pub(super) fn named(&self, name: &str) -> Option<u32> {
        self.names.binary_search_by(|had| had.as_str().cmp(name)).ok().map(|at| at as u32)
    }

    pub(super) fn slot(&self, (p, slot): (usize, usize)) -> u32 {
        self.slots[p][slot]
    }

    pub(super) fn moved_by(&self, inis: Inis<'_>, hash: &str) -> BTreeSet<u32> {
        let seen = BTreeSet::from([hash.to_string()]);
        let mut starts = Vec::new();
        for (p, program) in inis.programs.iter().enumerate() {
            let named = program.sections_of(&seen);
            starts.extend((0..program.sections.len()).filter(|&at| named.contains(&program.sections[at].name)).map(|at| self.section((p, at))));
        }
        self.reached(&self.into, starts, |_| true)
    }

    pub(super) fn written(&self, section: (usize, usize)) -> BTreeSet<u32> {
        self.reached(&self.into, vec![self.section(section)], |node| !self.variable(node))
    }

    pub(super) fn feeding(&self, name: u32) -> BTreeSet<u32> {
        self.reached(&self.from, vec![name], |_| true)
    }

    fn variable(&self, node: u32) -> bool {
        (node as usize) < self.names.len()
    }

    // By node, whether it can move one of `names`, themselves among them.
    pub(super) fn leading(&self, names: &[u32]) -> Vec<bool> {
        let mut met = self.met(&self.from, names.to_vec(), |_| true);
        names.iter().for_each(|&name| met[name as usize] = true);
        met
    }

    fn reached(&self, edges: &[Vec<u32>], frontier: Vec<u32>, on: impl Fn(u32) -> bool) -> BTreeSet<u32> {
        let met = self.met(edges, frontier, on);
        (0..self.names.len() as u32).filter(|&node| met[node as usize]).collect()
    }

    fn met(&self, edges: &[Vec<u32>], mut frontier: Vec<u32>, on: impl Fn(u32) -> bool) -> Vec<bool> {
        let mut met = vec![false; edges.len()];
        while let Some(node) = frontier.pop() {
            for &next in &edges[node as usize] {
                if !std::mem::replace(&mut met[next as usize], true) && on(next) {
                    frontier.push(next);
                }
            }
        }
        met
    }
}
