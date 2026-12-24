// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A gate a mod's pass of keyed deltas runs behind: a variable `[Present]` clears and sets again only where a lane's
//! value, a variable an ini param is written from, is not nought, read in one `if $g == 1` whose arm runs the pass and binds its output, the `else` binding at
//! rest every slot the arm binds. Keys at nought move nothing, so the arm and then the `else` are read in turn: the
//! pass is reached, and each draw binds what it binds at rest. Any other read or
//! write of the variable leaves it as it is.

use super::expr::{self, Expr, Node, Op};
use super::names::Namer;
use super::program::{Program, Stmt};

#[derive(Clone, Copy, Default)]
struct Gate {
    set: bool,
    refused: bool,
}

impl Gate {
    fn gates(self) -> bool {
        self.set && !self.refused
    }
}

pub(crate) fn gated(program: &mut Program, namer: &Namer) {
    let nodes = &namer.nodes;
    let mut lanes = vec![false; namer.names.len()];
    program.sections.iter().for_each(|section| laned(&section.body, namer, &mut lanes));
    if !lanes.contains(&true) {
        return;
    }
    let mut gates = vec![Gate::default(); namer.names.len()];
    for key in &program.keys {
        key.lists.iter().for_each(|(slot, _)| gates[*slot].refused = true);
        key.conditions.iter().flatten().for_each(|&condition| refuse(nodes, condition, &mut gates));
    }
    for section in &program.sections {
        writes(&section.body, (section.name.as_str(), &lanes), nodes, &mut Vec::new(), &mut gates);
        reads(&section.body, nodes, &mut gates);
    }
    if !gates.iter().any(|gate| gate.gates()) {
        return;
    }
    for section in &mut program.sections {
        section.body = opened(std::mem::take(&mut section.body), nodes, &gates);
    }
}

fn laned(body: &[Stmt], namer: &Namer, lanes: &mut [bool]) {
    for stmt in body {
        match stmt {
            Stmt::If(arms) => arms.iter().for_each(|(_, inner)| laned(inner, namer, lanes)),
            Stmt::Set { slot, value: Some(value), .. } if super::names::is_parameter(&namer.names[*slot]) => {
                if let Node::Var(source) = namer.nodes[value.0 as usize] {
                    lanes[source as usize] = true;
                }
            }
            _ => {}
        }
    }
}

fn writes(body: &[Stmt], (section, lanes): (&str, &[bool]), nodes: &[Node], under: &mut Vec<Option<Expr>>, gates: &mut [Gate]) {
    for stmt in body {
        match stmt {
            Stmt::If(arms) => {
                for (condition, inner) in arms {
                    under.push(*condition);
                    writes(inner, (section, lanes), nodes, under, gates);
                    under.pop();
                }
            }
            Stmt::Set { slot, value, .. } => {
                let number = value.and_then(|value| value.number(nodes));
                let lanes_moved = !under.is_empty() && under.iter().all(|&condition| condition.is_some_and(|c| moved(nodes, c, lanes)));
                match (section, number) {
                    ("constants", Some(_)) => {}
                    ("present", Some(n)) if n == 0.0 && under.is_empty() => {}
                    ("present", Some(n)) if n == 1.0 && lanes_moved => gates[*slot].set = true,
                    _ => gates[*slot].refused = true,
                }
            }
            _ => {}
        }
    }
}

fn moved(nodes: &[Node], condition: Expr, lanes: &[bool]) -> bool {
    matches!(nodes[condition.0 as usize], Node::Binary(Op::Ne, l, r) if matches!(nodes[l.0 as usize], Node::Var(v) if lanes[v as usize]) && r.number(nodes) == Some(0.0))
}

fn reads(body: &[Stmt], nodes: &[Node], gates: &mut [Gate]) {
    for stmt in body {
        match stmt {
            Stmt::If(arms) => {
                if gate_of(arms, nodes).is_none() {
                    arms.iter().filter_map(|(condition, _)| *condition).for_each(|condition| refuse(nodes, condition, gates));
                }
                arms.iter().for_each(|(_, inner)| reads(inner, nodes, gates));
            }
            Stmt::Set { value: Some(value), .. } => refuse(nodes, *value, gates),
            _ => {}
        }
    }
}

fn refuse(nodes: &[Node], at: Expr, gates: &mut [Gate]) {
    let mut slots = Vec::new();
    expr::reads(nodes, at, &mut slots, &mut Vec::new());
    slots.into_iter().for_each(|slot| gates[slot].refused = true);
}

fn gate_of(arms: &[(Option<Expr>, Vec<Stmt>)], nodes: &[Node]) -> Option<usize> {
    let (Some(condition), then) = arms.first()? else { return None };
    let rest: &[Stmt] = match &arms[1..] {
        [] => &[],
        [(None, rest)] => rest,
        _ => return None,
    };
    let Node::Binary(Op::Eq, l, r) = nodes[condition.0 as usize] else { return None };
    let Node::Var(slot) = nodes[l.0 as usize] else { return None };
    (r.number(nodes) == Some(1.0) && runs_and_binds(then, rest)).then_some(slot as usize)
}

fn runs_and_binds(then: &[Stmt], rest: &[Stmt]) -> bool {
    let bound_at_rest = |to: u32| rest.iter().any(|stmt| matches!(stmt, Stmt::Bind { to: at, .. } if *at == to));
    then.iter().enumerate().all(|(at, stmt)| match stmt {
        Stmt::Run { .. } => true,
        Stmt::Bind { to, .. } => bound_at_rest(*to),
        Stmt::Line { shows: false, draws: false, .. } => at.checked_sub(1).is_some_and(|before| matches!(then[before], Stmt::Bind { .. })),
        Stmt::If(arms) => arms.iter().all(|(_, inner)| inner.iter().all(|stmt| matches!(stmt, Stmt::Run { .. }))),
        _ => false,
    })
}

fn opened(body: Vec<Stmt>, nodes: &[Node], gates: &[Gate]) -> Vec<Stmt> {
    let mut out = Vec::with_capacity(body.len());
    for stmt in body {
        match stmt {
            Stmt::If(arms) if gate_of(&arms, nodes).is_some_and(|slot| gates[slot].gates()) => {
                for (_, inner) in arms {
                    out.extend(opened(inner, nodes, gates));
                }
            }
            Stmt::If(arms) => out.push(Stmt::If(arms.into_iter().map(|(condition, inner)| (condition, opened(inner, nodes, gates))).collect())),
            other => out.push(other),
        }
    }
    out
}
