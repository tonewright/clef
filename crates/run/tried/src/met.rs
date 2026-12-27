// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The conditions met since the last taken that read an atom a pass pins: what is run under one pin is run the same
//! under any other that answers each of them the same.

use std::cell::RefCell;
use std::collections::BTreeSet;

use fx_hash::FxMap;
use xxmi_logic::expr::{apply, Expr, Node, Op, Value};
use xxmi_program::Program;

use xxmi_host::filters::Pinned;

/// Conditions met, by their program among those run and by the condition.
#[derive(Default)]
pub struct Asked(BTreeSet<(usize, u32)>);

/// The conditions a run meets.
pub struct Met<'a> {
    programs: Vec<&'a Program>,
    open: Vec<Vec<bool>>,
    met: RefCell<BTreeSet<(usize, u32)>>,
}

impl<'a> Met<'a> {
    /// None yet, of `programs`, whose atoms of `names` are pinned in any part.
    pub fn none(programs: Vec<&'a Program>, names: &BTreeSet<&str>) -> Self {
        let bare = |name: &str| name.split('@').next().unwrap_or_default().to_ascii_lowercase();
        let pinned: BTreeSet<String> = names.iter().map(|name| bare(name)).collect();
        let open = |program: &&Program| {
            let atoms: Vec<bool> = program.index.atoms.iter().map(|name| pinned.contains(&bare(name))).collect();
            let mut out = vec![None; program.nodes.len()];
            (0..out.len()).for_each(|at| _ = reads(&program.nodes, at, &atoms, &mut out));
            out.into_iter().map(|read| read == Some(true)).collect()
        };
        Self { open: programs.iter().map(open).collect(), programs, met: RefCell::default() }
    }

    /// Meets `expr` of the program `q`.
    pub fn meet(&self, q: usize, expr: Expr) {
        if self.open[q][expr.0 as usize] {
            self.met.borrow_mut().insert((q, expr.0));
        }
    }

    /// Those met since the last taken.
    pub fn take(&self) -> Asked {
        Asked(self.met.take())
    }

    /// What `asked` answers in a part whose atoms `pins`, by the program and the atom, are at those places of `pinned`.
    pub fn answers(&self, asked: &Asked, pins: &FxMap<(usize, usize), usize>, pinned: &Pinned) -> Vec<Value> {
        let mut out = Vec::new();
        for &(q, expr) in &asked.0 {
            let program = self.programs[q];
            let held = |expr: Expr| match program.nodes[expr.0 as usize] {
                Node::Atom(slot) => pins.get(&(q, slot as usize)).map(|&at| pinned[at].1),
                _ => None,
            };
            answered(&program.nodes, Expr(expr), &held, &mut out);
        }
        out
    }
}

fn reads(nodes: &[Node], at: usize, atoms: &[bool], known: &mut [Option<bool>]) -> bool {
    if let Some(known) = known[at] {
        return known;
    }
    let mut of = |expr: Expr| reads(nodes, expr.0 as usize, atoms, known);
    let read = match nodes[at] {
        Node::Atom(slot) => atoms[slot as usize],
        Node::Not(inner) | Node::Neg(inner) | Node::Unary(_, inner) => of(inner),
        Node::Binary(_, left, right) => of(left) || of(right),
        Node::Num(_) | Node::Var(_) => false,
    };
    known[at] = Some(read);
    read
}

fn answered(nodes: &[Node], expr: Expr, held: &dyn Fn(Expr) -> Option<Value>, out: &mut Vec<Value>) {
    let compared = |op: Op, left: Expr, right: Expr| match (held(left), right.number(nodes), held(right), left.number(nodes)) {
        (Some(Value::Num(n)), Some(with), ..) => Some(apply(op, n, with)),
        (.., Some(Value::Num(n)), Some(with)) => Some(apply(op, with, n)),
        _ => None,
    };
    match nodes[expr.0 as usize] {
        Node::Atom(_) => out.extend(held(expr)),
        Node::Not(of) | Node::Neg(of) | Node::Unary(_, of) => answered(nodes, of, held, out),
        Node::Binary(op, left, right) => match compared(op, left, right) {
            Some(value) => out.push(value),
            None => [left, right].into_iter().for_each(|side| answered(nodes, side, held, out)),
        },
        Node::Num(_) | Node::Var(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use xxmi_program::Lowered;

    use super::*;

    #[test]
    fn a_condition_reads_a_pinned_atom_wherever_what_it_is_made_of_stands() {
        let mut lowered = Lowered::clone(&Program::read("[TextureOverrideA]\nhash = 1\nif ps == 5\n    $a = 1\nendif\n"));
        let tested = lowered.nodes.iter().position(|node| matches!(node, Node::Binary(..))).expect("the test");
        lowered.nodes.push(lowered.nodes[tested]);
        let last = Expr(lowered.nodes.len() as u32 - 1);
        lowered.nodes[tested] = Node::Not(last);
        let program = Program::from(lowered);
        let met = Met::none(vec![&program], &BTreeSet::from(["ps"]));
        met.meet(0, Expr(tested as u32));
        let (asked, pins) = (met.take(), (0..program.index.atoms.len()).map(|atom| ((0, atom), 0)).collect());
        let answers = |shader: f64| met.answers(&asked, &pins, &vec![("ps".to_string(), Value::Num(shader))]);
        assert_eq!([5.0, 6.0, 7.0].map(answers), [1.0, 0.0, 0.0].map(|told| vec![Value::Num(told)]));
    }
}
