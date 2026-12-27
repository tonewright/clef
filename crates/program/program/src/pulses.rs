// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A key's pulse: a variable a key steps that `[Present]` puts back to a number in an arm whose own test is that it holds
//! another (`elif $maid == 1` over `$maid = 0`), so a press setting it lives one frame.
//! A reset that also waits on something else (`$active == 0 && $guide == 1`) leaves it standing until then.

use xxmi_logic::{expr::{Expr, Node, Op}};
use super::program::{Program, Stmt};

impl Program {
    /// Each variable a key steps that `[Present]` puts back the frame after a press, by slot, with the number it is
    /// put back to.
    pub fn pulses(&self) -> Vec<(usize, f64)> {
        let mut out = Vec::new();
        if let Some(at) = self.section("present") {
            reset(&self.nodes, &self.sections[at].body, None, &mut out);
        }
        out.retain(|(slot, _)| self.keys().iter().any(|key| key.lists.iter().any(|(listed, _)| listed == slot)));
        out
    }
}

fn reset(nodes: &[Node], body: &[Stmt], arm: Option<Expr>, out: &mut Vec<(usize, f64)>) {
    for stmt in body {
        match stmt {
            Stmt::If(arms) => arms.iter().for_each(|(test, inner)| reset(nodes, inner, *test, out)),
            Stmt::Set { slot, value: Some(value), .. } => {
                let Some(to) = value.number(nodes) else { continue };
                let held = arm.and_then(|test| holds_at(nodes, test, *slot));
                if held.is_some_and(|at| at != to) && !out.iter().any(|(had, _)| had == slot) {
                    out.push((*slot, to));
                }
            }
            _ => {}
        }
    }
}

fn holds_at(nodes: &[Node], test: Expr, slot: usize) -> Option<f64> {
    match nodes[test.0 as usize] {
        Node::Binary(Op::Eq, l, r) => [(l, r), (r, l)].into_iter().find(|(v, _)| v.variable(nodes) == Some(slot)).and_then(|(_, n)| n.number(nodes)),
        _ => None,
    }
}
