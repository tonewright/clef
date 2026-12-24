// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The variables every arm of an `if … else` writes alike, which its conditions decide nothing about: a mod that
//! repeats a pass's flag under each of a form's arms sets it whatever the form. Read by the text of the arms, it misses
//! what they write alike through a `run` or in other words, which a symbolic run's join would find, but never takes a
//! write that differs for one that does not.

use xxmi_eval::Stmt;
use xxmi_logic::expr::{self, Expr, Node};

pub(super) fn written_alike(nodes: &[Node], arms: &[(Option<Expr>, Vec<Stmt>)], slots: &mut Vec<usize>) -> Vec<usize> {
    if arms.last().is_none_or(|(condition, _)| condition.is_some()) {
        return Vec::new();
    }
    slots.clear();
    xxmi_eval::written(&arms[0].1, &mut |slot| slots.push(slot));
    slots.sort_unstable();
    slots.dedup();
    slots.retain(|&slot| arms[1..].iter().all(|(_, body)| alike(nodes, slot, (&arms[0].1, body), false)));
    slots.clone()
}

fn touches(slot: usize, stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Set { slot: at, .. } => *at == slot,
        Stmt::If(arms) => arms.iter().any(|(_, inner)| inner.iter().any(|stmt| touches(slot, stmt))),
        _ => false,
    }
}

fn kept(body: &[Stmt]) -> impl Iterator<Item = &Stmt> {
    body.iter().filter(|stmt| !matches!(stmt, Stmt::Line { .. } | Stmt::Dispatch { .. }))
}

fn length(slot: usize, body: &[Stmt], tail: bool) -> usize {
    match tail {
        true => kept(body).count(),
        false => body.iter().rposition(|stmt| touches(slot, stmt)).map_or(0, |last| kept(&body[..=last]).count()),
    }
}

fn alike(nodes: &[Node], slot: usize, (a, b): (&[Stmt], &[Stmt]), tail: bool) -> bool {
    let long = length(slot, a, tail);
    long == length(slot, b, tail) && kept(a).zip(kept(b)).take(long).enumerate().all(|(at, (x, y))| same(nodes, slot, (x, y), tail || at + 1 < long))
}

fn same(nodes: &[Node], slot: usize, pair: (&Stmt, &Stmt), tail: bool) -> bool {
    let both = |x: &Option<Expr>, y: &Option<Expr>| match (x, y) {
        (Some(x), Some(y)) => expr::same(nodes, *x, *y),
        (x, y) => x.is_none() && y.is_none(),
    };
    match pair {
        (Stmt::Set { slot: s, value: v, post: p, .. }, Stmt::Set { slot: t, value: w, post: q, .. }) => s == t && p == q && both(v, w),
        (Stmt::Run { to: Some(to), post, split, .. }, Stmt::Run { to: Some(t), post: p, split: s, .. }) => (to, post, split) == (t, p, s),
        (Stmt::If(x), Stmt::If(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|((c, i), (d, j))| both(c, d) && alike(nodes, slot, (i, j), tail))
        }
        (x @ Stmt::Bind { .. }, y) => x == y,
        _ => false,
    }
}
