// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a value gives where the variables of one kind are at rest, and beside it what they change.

use std::hash::Hash;

use crate::Diagram;

#[cfg(test)]
mod tests;

#[derive(Clone, PartialEq, Eq, Hash)]
enum Beside<T> {
    Same,
    One(T),
    Several,
}

/// `of` with every variable `named` is true of held at `value`.
pub fn fixed_where<T: Clone + Eq + Hash>(of: &Diagram<T>, named: impl Fn(&str) -> bool, value: i32) -> Diagram<T> {
    of.support().into_iter().filter(|name| named(name)).fold(of.clone(), |held, name| held.fixed(name, value))
}

/// What `of` gives with every variable `named` is true of at 0, and beside it the one other leaf it gives at any of
/// their values up to `last`: none where it gives no other, or several.
pub fn one_beside<T: Clone + Eq + Hash>(of: &Diagram<T>, named: impl Fn(&str) -> bool, last: i32) -> Diagram<(T, Option<T>)> {
    let none = fixed_where(of, &named, 0);
    let apart = of.apply(&none, |leaf, none| if leaf == none { Beside::Same } else { Beside::One(leaf.clone()) });
    let names = of.support().into_iter().filter(|name| named(name));
    let one = names.fold(apart, |held, name| (1..=last).fold(held.fixed(name, 0), |all, at| all.apply(&held.fixed(name, at), joined)));
    none.apply(&one, |none, one| (none.clone(), if let Beside::One(leaf) = one { Some(leaf.clone()) } else { None }))
}

fn joined<T: Clone + Eq>(a: &Beside<T>, b: &Beside<T>) -> Beside<T> {
    match (a, b) {
        (Beside::Same, one) | (one, Beside::Same) => one.clone(),
        (a, b) if a == b => a.clone(),
        _ => Beside::Several,
    }
}
