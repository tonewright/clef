// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::one_beside;
use crate::{Compare, Diagram};

fn is(name: &str, value: i32) -> Diagram<bool> {
    Diagram::compare(name, Compare::Eq, value)
}

fn picked(first: (&Diagram<bool>, u8), second: (&Diagram<bool>, u8)) -> Diagram<u8> {
    first.0.apply(second.0, |a, b| if *a { first.1 } else if *b { second.1 } else { 0 })
}

#[test]
fn the_one_other_leaf_is_told_over_every_variable_together_and_none_where_two_give_two() {
    let (x, y) = (is("x", 1), is("y", 2));
    let beside = |of: &Diagram<u8>| one_beside(of, |name| name != "kept", 2);
    assert_eq!(beside(&picked((&x, 7), (&y, 7))).constant(), Some(&(0, Some(7))));
    assert_eq!(beside(&picked((&x, 7), (&y, 8))).constant(), Some(&(0, None)));
    assert_eq!(beside(&Diagram::leaf(4)).constant(), Some(&(4, None)));
    let kept = beside(&picked((&x.and(&is("kept", 1)), 7), (&y, 0)));
    assert_eq!([0, 1].map(|at| kept.fixed("kept", at).constant().copied()), [Some((0, None)), Some((0, Some(7)))]);
}
