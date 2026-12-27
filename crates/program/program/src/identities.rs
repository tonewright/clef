// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A variable written only with a binding's identity (`$v = @ps-t0`), a number or a copy of another such: each write
//! of it reads what the binding holds then, and a test of it is a test of identity.

use xxmi_logic::expr::{self, Expr, Names as _, Node};
use super::names::{plain, Namer};
use super::program::{Lowered, Section, Stmt};
use super::same::{bindable, tested};

const HELD: char = '\u{5}';

#[derive(Clone, Copy, PartialEq)]
enum Write {
    Identity,
    Number,
    Copy(usize),
    Other,
}

/// The binding, by its place, whose identity a program's atom reads into a variable.
pub fn held_of(atom: &str) -> Option<usize> {
    atom.strip_prefix(HELD)?.parse().ok()
}

pub(crate) fn reads_slot(atom: &str, bindings: &[String]) -> bool {
    held_of(atom).and_then(|at| bindings.get(at)).is_some_and(|name| xxmi_syntax::slot(name).is_some())
}

pub(crate) fn held_by(sections: &[Section], nodes: &[Node], (slots, barred): (usize, &[bool]), identity: impl Fn(&Node) -> bool) -> Vec<bool> {
    let mut writes: Vec<Vec<Write>> = vec![Vec::new(); slots];
    for section in sections {
        Stmt::each(&section.body, &mut |stmt| {
            let Stmt::Set { slot, value, .. } = stmt else { return };
            let write = match value.map(|value| &nodes[value.0 as usize]) {
                Some(node) if identity(node) => Write::Identity,
                Some(Node::Num(_)) => Write::Number,
                Some(Node::Var(from)) => Write::Copy(*from as usize),
                _ => Write::Other,
            };
            writes[*slot].push(write);
        });
    }
    let mut is: Vec<bool> = writes.iter().enumerate().map(|(slot, w)| !barred.get(slot).copied().unwrap_or(false) && !w.contains(&Write::Other)).collect();
    let mut shrank = true;
    while std::mem::take(&mut shrank) {
        for slot in 0..is.len() {
            if is[slot] && writes[slot].iter().any(|w| matches!(*w, Write::Copy(from) if !is[from])) {
                is[slot] = false;
                shrank = true;
            }
        }
    }
    let mut grounded: Vec<bool> = writes.iter().zip(&is).map(|(w, &is)| is && w.contains(&Write::Identity)).collect();
    let mut grew = true;
    while std::mem::take(&mut grew) {
        for slot in 0..is.len() {
            if is[slot] && !grounded[slot] && writes[slot].iter().any(|w| matches!(*w, Write::Copy(from) if grounded[from])) {
                grounded[slot] = true;
                grew = true;
            }
        }
    }
    grounded
}

pub(super) fn held(program: &Lowered, namer: &mut Namer) {
    let reads: Vec<bool> = namer.atom_names.iter().map(|atom| atom.strip_prefix('@').is_some_and(bindable)).collect();
    if !reads.contains(&true) {
        return;
    }
    let readable = |nodes: &[Node], expr: Expr| matches!(nodes[expr.0 as usize], Node::Atom(atom) if reads[atom as usize]);
    let barred = barred(&namer.nodes, namer.names.len(), &readable);
    let is = held_by(&program.sections, &namer.nodes, (namer.names.len(), &barred), |node| matches!(node, Node::Atom(atom) if reads[*atom as usize]));
    if !is.contains(&true) {
        return;
    }
    let mut written: Vec<Expr> = Vec::new();
    for section in &program.sections {
        Stmt::each(&section.body, &mut |stmt| {
            if let Stmt::Set { slot, value: Some(value), .. } = stmt {
                if is[*slot] {
                    written.push(*value);
                }
            }
        });
    }
    let place = |namer: &mut Namer, atom: u32| {
        let name = namer.atom_names[atom as usize][1..].to_string();
        namer.binding(&plain(&name, xxmi_syntax::slot(&name)))
    };
    for value in written {
        let Node::Atom(atom) = namer.nodes[value.0 as usize] else { continue };
        if reads[atom as usize] {
            let at = place(namer, atom);
            namer.nodes[value.0 as usize] = Node::Atom(namer.atom(&format!("{HELD}{at}")) as u32);
        }
    }
    let held = |nodes: &[Node], expr: Expr| matches!(nodes[expr.0 as usize], Node::Var(slot) if is[slot as usize]);
    for at in 0..namer.nodes.len() {
        let Node::Binary(op @ (expr::Op::Same | expr::Op::NotSame | expr::Op::Eq | expr::Op::Ne), left, right) = namer.nodes[at] else { continue };
        let side = |nodes: &[Node], expr: Expr| held(nodes, expr) || readable(nodes, expr);
        if !(held(&namer.nodes, left) || held(&namer.nodes, right)) || !side(&namer.nodes, left) || !side(&namer.nodes, right) {
            continue;
        }
        let spelled = |namer: &mut Namer, expr: Expr| match namer.nodes[expr.0 as usize] {
            Node::Var(slot) => format!("${slot}"),
            Node::Atom(atom) => place(namer, atom).to_string(),
            _ => unreachable!(),
        };
        let (left, right) = (spelled(namer, left), spelled(namer, right));
        namer.nodes[at] = tested(op, (left, right), namer);
    }
}

fn barred(nodes: &[Node], slots: usize, readable: &dyn Fn(&[Node], Expr) -> bool) -> Vec<bool> {
    let mut barred = vec![false; slots];
    let tested = |other: Expr| matches!(nodes[other.0 as usize], Node::Var(_)) || other.number(nodes) == Some(0.0) || readable(nodes, other);
    for node in nodes {
        let operands: [(Option<Expr>, Option<Expr>); 2] = match *node {
            Node::Binary(expr::Op::Same | expr::Op::NotSame | expr::Op::Eq | expr::Op::Ne, left, right) => [(Some(left), Some(right)), (Some(right), Some(left))],
            Node::Binary(_, left, right) => [(Some(left), None), (Some(right), None)],
            Node::Not(inner) | Node::Neg(inner) | Node::Unary(_, inner) => [(Some(inner), None), (None, None)],
            _ => continue,
        };
        for (operand, other) in operands {
            let Some(Node::Var(slot)) = operand.map(|operand| nodes[operand.0 as usize]) else { continue };
            if !other.is_some_and(tested) {
                barred[slot as usize] = true;
            }
        }
    }
    barred
}
