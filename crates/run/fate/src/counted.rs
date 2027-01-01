// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the lines of a load set read a variable for but to count it.

use xxmi_logic::expr::{Expr, Node, Op};
use xxmi_program::{same_of, Program, Side, Stmt};

/// How the lines of a load set read each variable, by id: against which numbers, and whether they only count it.
pub struct Counted(Vec<Option<Tests>>);

#[derive(Clone, Copy)]
struct Tests {
    least: f64,
    most: f64,
    up: bool,
    down: bool,
}

impl Counted {
    /// Over `count` variables no line has read yet.
    pub fn new(count: usize) -> Self {
        Self(vec![Some(Tests { least: f64::INFINITY, most: f64::NEG_INFINITY, up: false, down: false }); count])
    }

    /// Reads the lines and the keys' conditions of `program`, whose slots `id` names.
    pub fn program(&mut self, program: &Program, id: &dyn Fn(usize) -> Option<usize>) {
        program.keys().iter().flat_map(|key| key.conditions.iter().flatten()).for_each(|&condition| self.tested(program, condition, id));
        program.sections.iter().for_each(|section| self.read(program, &section.body, id));
    }

    /// Says something reads `id` that no line of an ini states.
    pub fn read_elsewhere(&mut self, id: usize) {
        self.0[id] = None;
    }

    /// Whether every test of `id` says the same of it at `from` and at every number it goes to from there, where a frame
    /// moves it by `step`: past every number it is tested against, and never on its way back to one.
    pub fn passed(&self, id: usize, from: f64, step: f64) -> bool {
        self.0[id].is_some_and(|tests| if step > 0.0 { from > tests.most && !tests.down } else { from < tests.least && !tests.up })
    }

    fn read(&mut self, program: &Program, body: &[Stmt], id: &dyn Fn(usize) -> Option<usize>) {
        Stmt::each(body, &mut |stmt| match stmt {
            Stmt::If(arms) => arms.iter().filter_map(|(condition, _)| *condition).for_each(|condition| self.tested(program, condition, id)),
            Stmt::Set { slot, value, .. } => match value.and_then(|value| step(program, *slot, value)) {
                Some(step) => {
                    if let Some(tests) = id(*slot).and_then(|id| self.0[id].as_mut()) {
                        (tests.up, tests.down) = (tests.up || step > 0.0, tests.down || step < 0.0);
                    }
                }
                None => value.iter().for_each(|&value| self.tested(program, value, id)),
            },
            Stmt::Line { id: line, .. } => program.index.ranged.get(&(*line as u32)).into_iter().flat_map(|range| range.exprs()).for_each(|&range| self.tested(program, range, id)),
            _ => {}
        });
    }

    fn tested(&mut self, program: &Program, expr: Expr, id: &dyn Fn(usize) -> Option<usize>) {
        let nodes = &program.nodes;
        match nodes[expr.0 as usize] {
            Node::Num(_) => {}
            Node::Var(slot) => self.elsewhere(id(slot as usize)),
            Node::Atom(atom) => {
                let sides = same_of(&program.index.atoms[atom as usize]).into_iter().flat_map(|(left, right)| [left, right]);
                sides.for_each(|side| if let Side::Variable(slot) = side { self.elsewhere(id(slot)) });
            }
            Node::Not(inner) | Node::Unary(_, inner) => self.tested(program, inner, id),
            Node::Binary(op, left, right) => {
                let test = matches!(op, Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge);
                let against = |one: Expr, other: Expr| one.variable(nodes).zip(other.number(nodes)).filter(|_| test);
                match against(left, right).or_else(|| against(right, left)) {
                    Some((slot, number)) => {
                        if let Some(tests) = id(slot).and_then(|id| self.0[id].as_mut()) {
                            (tests.least, tests.most) = (tests.least.min(number), tests.most.max(number));
                        }
                    }
                    None => [left, right].into_iter().for_each(|side| self.tested(program, side, id)),
                }
            }
        }
    }

    fn elsewhere(&mut self, id: Option<usize>) {
        if let Some(id) = id {
            self.read_elsewhere(id);
        }
    }
}

fn step(program: &Program, slot: usize, value: Expr) -> Option<f64> {
    let nodes = &program.nodes;
    let Node::Binary(op @ (Op::Add | Op::Sub), had, by) = nodes[value.0 as usize] else { return None };
    let by = by.number(nodes).filter(|_| had.variable(nodes) == Some(slot))?;
    Some(if op == Op::Add { by } else { -by })
}
