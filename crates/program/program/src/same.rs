// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A test of whether two resources or slots hold one thing (`ResourceA === ResourceB`, `@ps-t0 == @ResourceA`), read
//! as an atom naming both bindings, which a run answers from what each holds where the test is made,
//! a side of which may be a variable holding one.

use xxmi_logic::{expr::{self, Expr, Names as _, Node}};
use super::names::{plain, Namer};
use xxmi_syntax::{Node as Syntax, Nodes};

const SAME: char = '\u{4}';

/// One side of an identity test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// A slot or resource, by its place among the bindings.
    Binding(usize),
    /// A variable holding a binding's identity, by its slot.
    Variable(usize),
}

pub(super) fn resources<'s>(nodes: &Nodes, op: expr::Op, (left, right): (xxmi_syntax::Expr, xxmi_syntax::Expr), source: &'s [u8]) -> Option<(&'s str, &'s str)> {
    let identity = matches!(op, expr::Op::Eq | expr::Op::Ne);
    let resource = |side| {
        let (Syntax::Target(span) | Syntax::Keyword(span)) = nodes.get(side) else { return None };
        let name = std::str::from_utf8(span.of(source)).ok()?;
        let name = if identity { name.strip_prefix('@')? } else { name.strip_prefix('@').unwrap_or(name) };
        bindable(name).then_some(name)
    };
    Some((resource(left)?, resource(right)?))
}

pub(super) fn bindable(name: &str) -> bool {
    xxmi_syntax::is_resource(name) || matches!(xxmi_syntax::slot(name), Some((_, Some(_))))
}

pub(super) fn lowered(op: expr::Op, (left, right): (&str, &str), namer: &mut Namer) -> Node {
    let (left, right) = (namer.binding(&plain(left, xxmi_syntax::slot(left))), namer.binding(&plain(right, xxmi_syntax::slot(right))));
    tested(op, (left.to_string(), right.to_string()), namer)
}

pub(super) fn tested(op: expr::Op, (left, right): (String, String), namer: &mut Namer) -> Node {
    let atom = Node::Atom(namer.atom(&format!("{SAME}{left} {right}")) as u32);
    if !matches!(op, expr::Op::NotSame | expr::Op::Ne) {
        return atom;
    }
    let arena = namer.nodes();
    arena.push(atom);
    Node::Not(Expr(arena.len() as u32 - 1))
}

pub(super) fn alone(atoms: &[String], bindings: &[String], namespace: Option<&str>, empty: &dyn Fn(&str) -> bool) -> Vec<Option<(u32, bool)>> {
    let place = |atom: &String| {
        if let Some(target) = xxmi_facts::atoms::target(atom) {
            return bindings.iter().position(|binding| binding == target).map(|at| (at as u32, false));
        }
        let own = xxmi_syntax::is_resource(atom).then(|| xxmi_syntax::namespace::own_resource(namespace, atom))?;
        bindings.iter().position(|binding| binding == own.as_ref().unwrap_or(atom)).map(|at| (at as u32, empty(atom)))
    };
    atoms.iter().map(place).collect()
}

/// The two sides whose identity a program's atom tests, where it is such a test.
pub fn same_of(atom: &str) -> Option<(Side, Side)> {
    let (left, right) = atom.strip_prefix(SAME)?.split_once(' ')?;
    let side = |text: &str| match text.strip_prefix('$') {
        Some(slot) => slot.parse().ok().map(Side::Variable),
        None => text.parse().ok().map(Side::Binding),
    };
    Some((side(left)?, side(right)?))
}
