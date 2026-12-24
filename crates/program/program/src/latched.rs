// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A flag latched at `[Present]`: a variable a `[TextureOverride*]` that draws none of the mod's geometry sets when the
//! game draws a form's texture, kept past that frame by a countdown with no floor (`$v = 2`, `post $v = $v - 1`) or by
//! a `time` stamp (`$v = time + 3.2`, read `$v > time`). It is read as what the game drew, 1 once set and 0 once it has
//! run out, each test of it a test of that, so `xxmi-kinds` reads it as detected and its timer is left behind. A
//! countdown with a floor comes to rest by itself and is left as it is, and a stamp is read only where its override
//! draws nothing at all: nothing clears it at `[Present]`, so it is detected as that override's own flag.

use fx_hash::FxSet;
use xxmi_syntax::SectionKind;

use super::expr::{self, eval, Expr, Node, Op, Value};
use super::names::Namer;
use super::program::{Program, Section, Stmt};

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Constants,
    Present,
    Sighting { binds: bool },
    Other,
}

#[derive(Default)]
struct Written {
    numbers: Vec<f64>,
    stamps: Vec<f64>,
    steps: usize,
    refused: bool,
}

impl Written {
    fn latch(&self) -> bool {
        !self.refused && match (self.numbers.is_empty(), self.stamps.is_empty()) {
            (false, true) => self.steps == 1,
            (true, false) => self.steps == 0,
            _ => false,
        }
    }
}

pub(crate) fn latched(program: &mut Program, namer: &mut Namer) {
    let clock = namer.atom_names.iter().position(|atom| atom == "time");
    let hashes: Vec<Option<&str>> = program.sections.iter().map(Section::hash).collect();
    // A flag set on a hash the mod's own geometry matches is the mod drawn, not a form: Lynae - Master of Art's
    // `$ModActive = 2` read as a latch took her sheets away at rest.
    let own: FxSet<&str> = program.sections.iter().zip(&hashes).filter(|(section, _)| section.geometry).filter_map(|(_, h)| *h).collect();
    let roles: Vec<Role> = program
        .sections
        .iter()
        .zip(&hashes)
        .map(|(section, h)| match section.name.as_str() {
            "constants" => Role::Constants,
            "present" => Role::Present,
            _ if section.kind == SectionKind::TextureOverride && h.is_some_and(|h| !own.contains(h)) => {
                Role::Sighting { binds: section.shows }
            }
            _ => Role::Other,
        })
        .collect();
    let mut written: Vec<Written> = (0..namer.names.len()).map(|_| Written::default()).collect();
    for (section, &role) in program.sections.iter().zip(&roles) {
        writes(&section.body, role, &namer.nodes, clock, &mut Vec::new(), &mut written);
    }
    for key in &program.keys {
        key.lists.iter().for_each(|(slot, _)| written[*slot].refused = true);
    }
    if !written.iter().any(Written::latch) {
        return;
    }

    let mut tests: Vec<(Expr, usize)> = Vec::new();
    let mut roots: Vec<Expr> = program.keys.iter().flat_map(|key| key.conditions.iter().flatten().copied()).collect();
    for (section, &role) in program.sections.iter().zip(&roles) {
        roots_of(&section.body, role, &written, &mut roots);
    }
    for root in roots {
        tested(&namer.nodes, root, &mut written, &mut tests);
    }
    let atoms = namer.atom_names.len();
    let mut outcomes: Vec<(Expr, usize, bool, bool)> = Vec::new();
    for &(test, slot) in &tests {
        if !written[slot].latch() {
            continue;
        }
        match outcome(&namer.nodes, test, slot, &written[slot], clock, atoms) {
            Some((seen, gone)) => outcomes.push((test, slot, seen, gone)),
            None => written[slot].refused = true,
        }
    }

    for (test, slot, seen, gone) in outcomes {
        if !written[slot].latch() {
            continue;
        }
        let flag = expr::number(namer, if seen { 1.0 } else { 0.0 });
        namer.nodes[test.0 as usize] = match (seen == gone, read(&namer.nodes, test)) {
            (false, Some(var)) => Node::Binary(Op::Eq, var, flag),
            _ => Node::Num(if seen { 1.0 } else { 0.0 }),
        };
    }
    let lowered: Vec<bool> = written.iter().map(Written::latch).collect();
    let (zero, one) = (expr::number(namer, 0.0), expr::number(namer, 1.0));
    for (section, &role) in program.sections.iter_mut().zip(&roles) {
        let to = if matches!(role, Role::Sighting { .. }) { one } else { zero };
        lower(&mut section.body, &lowered, to);
    }
}

fn writes(body: &[Stmt], role: Role, nodes: &[Node], clock: Option<usize>, under: &mut Vec<usize>, written: &mut [Written]) {
    for stmt in body {
        match stmt {
            Stmt::If(arms) => {
                let depth = under.len();
                for (condition, inner) in arms {
                    if let Some(condition) = condition {
                        expr::reads(nodes, *condition, under, &mut Vec::new());
                    }
                    writes(inner, role, nodes, clock, under, written);
                }
                under.truncate(depth);
            }
            Stmt::Set { slot, value, .. } => {
                let of = &mut written[*slot];
                let Some(value) = *value else {
                    of.refused = true;
                    continue;
                };
                match role {
                    Role::Constants => {}
                    Role::Present if step(nodes, value, *slot) && !under.contains(slot) => of.steps += 1,
                    Role::Sighting { binds } => match sighted(nodes, value, clock) {
                        Some((n, false)) => of.numbers.push(n),
                        Some((c, true)) if !binds => of.stamps.push(c),
                        _ => of.refused = true,
                    },
                    _ => of.refused = true,
                }
            }
            _ => {}
        }
    }
}

fn step(nodes: &[Node], value: Expr, slot: usize) -> bool {
    matches!(nodes[value.0 as usize], Node::Binary(Op::Sub, l, r) if nodes[l.0 as usize] == Node::Var(slot as u32) && r.number(nodes) == Some(1.0))
}

fn sighted(nodes: &[Node], value: Expr, clock: Option<usize>) -> Option<(f64, bool)> {
    let (mut slots, mut atoms) = (Vec::new(), Vec::new());
    expr::reads(nodes, value, &mut slots, &mut atoms);
    if !slots.is_empty() {
        return None;
    }
    if atoms.is_empty() {
        return value.number(nodes).map(|n| (n, false));
    }
    let clock = clock.filter(|&clock| atoms.iter().all(|&a| a == clock))?;
    let at = |time: f64| {
        let mut values = vec![Value::Unknown; clock + 1];
        values[clock] = Value::Num(time);
        match eval(nodes, value, &|_| Value::Unknown, &values) {
            Value::Num(n) => Some(n),
            Value::Unknown => None,
        }
    };
    let now = at(0.0)?;
    let moves = |by: f32| at(f64::from(by)) == Some(f64::from(by + now as f32));
    (moves(1.0) && moves(1024.0)).then_some((now, true))
}

fn roots_of(body: &[Stmt], role: Role, written: &[Written], roots: &mut Vec<Expr>) {
    for stmt in body {
        match stmt {
            Stmt::If(arms) => {
                for (condition, inner) in arms {
                    roots.extend(condition);
                    roots_of(inner, role, written, roots);
                }
            }
            Stmt::Set { slot, value: Some(value), .. } if role == Role::Other || !written[*slot].latch() => roots.push(*value),
            _ => {}
        }
    }
}

fn tested(nodes: &[Node], at: Expr, written: &mut [Written], tests: &mut Vec<(Expr, usize)>) {
    match nodes[at.0 as usize] {
        Node::Num(_) | Node::Atom(_) => {}
        Node::Var(slot) => written[slot as usize].refused = true,
        Node::Binary(Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge, ..) => {
            let mut slots = Vec::new();
            expr::reads(nodes, at, &mut slots, &mut Vec::new());
            slots.retain(|&s| written[s].latch());
            slots.sort_unstable();
            slots.dedup();
            match slots[..] {
                [slot] => tests.push((at, slot)),
                _ => slots.into_iter().for_each(|s| written[s].refused = true),
            }
        }
        Node::Not(inner) | Node::Neg(inner) | Node::Unary(_, inner) => tested(nodes, inner, written, tests),
        Node::Binary(_, l, r) => {
            tested(nodes, l, written, tests);
            tested(nodes, r, written, tests);
        }
    }
}

fn outcome(nodes: &[Node], test: Expr, slot: usize, written: &Written, clock: Option<usize>, atoms: usize) -> Option<(bool, bool)> {
    let at = |v: f64, time: f64| {
        let mut values = vec![Value::Unknown; atoms];
        if let Some(clock) = clock {
            values[clock] = Value::Num(time);
        }
        eval(nodes, test, &|s| if s == slot { Value::Num(v) } else { Value::Unknown }, &values).truth()
    };
    // A draw the loader runs before the override in a frame reads a countdown one step down.
    let seen: Vec<Option<bool>> = match written.stamps.is_empty() {
        true => written.numbers.iter().flat_map(|&n| [at(n, 0.0), at(n - 1.0, 0.0)]).collect(),
        false => written.stamps.iter().map(|&c| at(c, 0.0)).collect(),
    };
    let gone = match written.stamps.is_empty() {
        true => at(f64::NEG_INFINITY, 0.0),
        false if reads(nodes, test, clock) => at(0.0, f64::INFINITY),
        false => None,
    }?;
    let first = seen.first().copied().flatten()?;
    seen.iter().all(|&s| s == Some(first)).then_some((first, gone))
}

fn lower(body: &mut [Stmt], lowered: &[bool], to: Expr) {
    for stmt in body {
        match stmt {
            Stmt::If(arms) => arms.iter_mut().for_each(|(_, inner)| lower(inner, lowered, to)),
            Stmt::Set { slot, value, .. } if lowered[*slot] => *value = Some(to),
            _ => {}
        }
    }
}

fn reads(nodes: &[Node], test: Expr, clock: Option<usize>) -> bool {
    let mut atoms = Vec::new();
    expr::reads(nodes, test, &mut Vec::new(), &mut atoms);
    clock.is_some_and(|clock| atoms.contains(&clock))
}

fn read(nodes: &[Node], at: Expr) -> Option<Expr> {
    match nodes[at.0 as usize] {
        Node::Var(_) => Some(at),
        Node::Num(_) | Node::Atom(_) => None,
        Node::Not(inner) | Node::Neg(inner) | Node::Unary(_, inner) => read(nodes, inner),
        Node::Binary(_, l, r) => read(nodes, l).or_else(|| read(nodes, r)),
    }
}
