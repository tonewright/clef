// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

type Clause<'a> = Vec<(&'a str, Compare, i32)>;

fn conditions(calls: &[DrawCall]) -> Vec<Vec<Clause<'_>>> {
    calls
        .iter()
        .map(|call| {
            call.condition
                .clauses()
                .iter()
                .map(|c| {
                    c.iter()
                        .map(|t| (t.variable.as_str(), t.compare, t.value))
                        .collect()
                })
                .collect()
        })
        .collect()
}

#[test]
fn a_draw_keeps_its_component_range_and_count() {
    let ini = wrapped(1, "drawindexed = 24876, 25920, 0");
    let calls = draws(&ini).calls;

    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].component, 1);
    assert_eq!(calls[0].count, 24876);
    assert_eq!(calls[0].first_index, 25920);
}

#[test]
fn a_draw_under_no_condition_of_its_own_is_always_visible() {
    let ini = wrapped(0, "drawindexed = 25920, 0, 0");
    let calls = draws(&ini).calls;

    assert!(calls[0].condition.is_always());
    assert!(calls[0].condition.holds(&state(&[])));
}

#[test]
fn a_draw_inside_an_if_carries_that_condition() {
    let ini = wrapped(1, "if $skirt == 0\n    drawindexed = 100, 0, 0\nendif");
    assert_eq!(
        conditions(&draws(&ini).calls),
        [[[("skirt", Compare::Eq, 0)]]]
    );
}

#[test]
fn two_draws_in_one_branch_both_keep_the_condition() {
    let ini = wrapped(
        1,
        "if $skirt == 0\n    drawindexed = 100, 0, 0\n    drawindexed = 200, 100, 0\nendif",
    );
    let calls = draws(&ini).calls;

    assert_eq!(calls.len(), 2);
    assert_eq!(
        conditions(&calls),
        [[[("skirt", Compare::Eq, 0)]], [[("skirt", Compare::Eq, 0)]]]
    );
}

#[test]
fn an_else_branch_negates_its_prior_siblings() {
    let ini = wrapped(
        0,
        "if $top == 0\n    drawindexed = 10, 0, 0\nelse\n    drawindexed = 20, 10, 0\nendif",
    );
    assert_eq!(
        conditions(&draws(&ini).calls),
        [[[("top", Compare::Eq, 0)]], [[("top", Compare::Ne, 0)]]]
    );
}

#[test]
fn an_elif_negates_every_branch_above_it() {
    let ini = wrapped(
        0,
        "if $top == 0\n    drawindexed = 10, 0, 0\n\
         elif $top == 1\n    drawindexed = 20, 10, 0\n\
         else\n    drawindexed = 30, 30, 0\nendif",
    );
    let parsed = draws(&ini);
    let got = conditions(&parsed.calls);

    assert_eq!(got[0], [[("top", Compare::Eq, 0)]]);
    assert_eq!(got[1], [[("top", Compare::Eq, 1)]]);
    assert_eq!(got[2], [[("top", Compare::Ne, 0), ("top", Compare::Ne, 1)]]);
}

#[test]
fn an_else_if_is_an_elif_and_keeps_its_condition() {
    let ini = wrapped(
        0,
        "if $top == 0\n    drawindexed = 10, 0, 0\n\
         else if $top == 1\n    drawindexed = 20, 10, 0\n\
         else\n    drawindexed = 30, 30, 0\nendif",
    );
    let parsed = draws(&ini);
    let got = conditions(&parsed.calls);

    assert_eq!(got[0], [[("top", Compare::Eq, 0)]]);
    assert_eq!(got[1], [[("top", Compare::Eq, 1)]]);
    assert_eq!(got[2], [[("top", Compare::Ne, 0), ("top", Compare::Ne, 1)]]);
}

#[test]
fn an_else_if_with_no_space_before_its_parenthesis_is_refused_and_its_body_stays_in_the_branch_above() {
    let ini = wrapped(
        0,
        "if $top == 0\n    drawindexed = 10, 0, 0\n\
         else if($top == 1)\n    drawindexed = 20, 10, 0\nendif",
    );
    let parsed = draws(&ini);
    let got = conditions(&parsed.calls);

    assert_eq!(got[1], [[("top", Compare::Eq, 0)]]);
}

#[test]
fn a_bare_else_is_still_an_else() {
    let ini = wrapped(
        0,
        "if $top == 0\n    drawindexed = 10, 0, 0\n\
         else\n    drawindexed = 20, 10, 0\nendif",
    );
    let parsed = draws(&ini);
    let got = conditions(&parsed.calls);

    assert_eq!(got[1], [[("top", Compare::Ne, 0)]]);
}

#[test]
fn nested_conditions_are_and_combined() {
    let ini = wrapped(
        0,
        "if $top == 0\n\
         \x20   if $skirt == 2\n        drawindexed = 10, 0, 0\n\
         \x20   else\n        drawindexed = 20, 10, 0\n    endif\n\
         endif",
    );
    assert_eq!(
        conditions(&draws(&ini).calls),
        [
            [[("skirt", Compare::Eq, 2), ("top", Compare::Eq, 0)]],
            [[("skirt", Compare::Ne, 2), ("top", Compare::Eq, 0)]]
        ]
    );
}

#[test]
fn the_negation_of_an_or_group_becomes_one_clause_of_two_inequalities() {
    let ini = wrapped(
        0,
        "if ($skirt == 2 || $skirt == 3)\n    drawindexed = 10, 0, 0\n\
         else\n    drawindexed = 20, 10, 0\nendif",
    );
    let parsed = draws(&ini);
    let got = conditions(&parsed.calls);

    assert_eq!(
        got[0],
        [[("skirt", Compare::Eq, 2)], [("skirt", Compare::Eq, 3)]]
    );
    assert_eq!(
        got[1],
        [[("skirt", Compare::Ne, 2), ("skirt", Compare::Ne, 3)]]
    );
}

#[test]
fn an_endif_closes_only_the_branch_it_belongs_to() {
    let ini = wrapped(
        0,
        "if $a == 1\n\
         \x20   if $b == 1\n        drawindexed = 10, 0, 0\n    endif\n\
         \x20   drawindexed = 20, 10, 0\n\
         endif\n\
         drawindexed = 30, 30, 0",
    );
    let parsed = draws(&ini);
    let got = conditions(&parsed.calls);

    assert_eq!(got[0], [[("a", Compare::Eq, 1), ("b", Compare::Eq, 1)]]);
    assert_eq!(got[1], [[("a", Compare::Eq, 1)]]);
    assert!(parsed.calls[2].condition.is_always());
}

#[test]
fn an_if_never_closed_conditions_nothing_in_its_section_or_the_next() {
    let ini = "\
[TextureOverrideComponent0]
if $a == 1
    drawindexed = 10, 0, 0
[TextureOverrideComponent1]
drawindexed = 20, 10, 0
";
    let calls = draws(ini).calls;

    assert_eq!(calls[0].component, 0);
    assert!(calls[0].condition.is_always());
    assert_eq!(calls[1].component, 1);
    assert!(calls[1].condition.is_always());
}

#[test]
fn a_stray_endif_does_not_underflow() {
    let ini = "[TextureOverrideComponent0]\nendif\nendif\ndrawindexed = 10, 0, 0\n";
    assert!(draws(ini).calls[0].condition.is_always());
}

#[test]
fn only_one_branch_of_a_chain_is_visible_at_a_time() {
    let ini = wrapped(
        1,
        "if $skirt == 0\n    drawindexed = 10, 0, 0\n\
         elif $skirt == 1\n    drawindexed = 20, 10, 0\n\
         else\n    drawindexed = 30, 30, 0\nendif",
    );
    let calls = draws(&ini).calls;

    for (value, expect) in [(0, 0), (1, 1), (2, 2), (7, 2)] {
        let visible: Vec<usize> = calls
            .iter()
            .enumerate()
            .filter(|(_, c)| c.condition.holds(&state(&[("skirt", value)])))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(visible, [expect], "$skirt == {value}");
    }
}

#[test]
fn a_draws_variables_are_the_ones_its_condition_names() {
    let ini = wrapped(
        1,
        "if $top == 0\n    if $skirt != 1\n        drawindexed = 10, 0, 0\n    endif\nendif",
    );
    assert_eq!(draws(&ini).calls[0].condition.variables(), ["skirt", "top"]);
}
