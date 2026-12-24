// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::super::expr::{apply, Op, Value};
use super::{comparison, Leaf, Sym};

/// `value` with each leaf that is one of several numbers as unknown.
pub fn widened(value: &Sym) -> Option<Sym> {
    let either = |leaf: &Leaf| matches!(leaf, Leaf::Either(_));
    value.leaves().any(either).then(|| value.map(|leaf| if either(leaf) { Leaf::Unknown } else { *leaf }))
}

pub(super) fn of(a: Leaf, b: Leaf) -> Leaf {
    match (values(a), values(b)) {
        (Some(a), Some(b)) => Leaf::Either(a | b),
        _ => Leaf::Unknown,
    }
}

pub(super) fn compared(op: Op, a: Leaf, b: Leaf) -> Option<f64> {
    comparison(op)?;
    let ((Leaf::Either(values), Leaf::Num(_)) | (Leaf::Num(_), Leaf::Either(values))) = (a, b) else { return None };
    let at = |leaf: Leaf, n: f64| if let Leaf::Num(x) = leaf { x } else { n };
    let mut answers = (0..u64::BITS).filter(|bit| values >> bit & 1 == 1).map(f64::from).map(|n| match apply(op, at(a, n), at(b, n)) {
        Value::Num(told) => Some(told),
        Value::Unknown => None,
    });
    let first = answers.next()??;
    answers.all(|told| told == Some(first)).then_some(first)
}

fn values(leaf: Leaf) -> Option<u64> {
    match leaf {
        Leaf::Either(values) => Some(values),
        Leaf::Num(n) if n.fract() == 0.0 && (0.0..f64::from(u64::BITS)).contains(&n) => Some(1 << n as u32),
        _ => None,
    }
}
