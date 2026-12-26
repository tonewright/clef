// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{clock, eval, eval_named, guard, input, num, Joins, Leaf, Memo, Sym, Want};
use crate::expr::{self, Expr, Node, Op, Value};

#[test]
fn a_negative_zero_taken_as_a_truth_is_the_loader_s_zero() {
    let nodes = vec![
        Node::Num(0.0),
        Node::Num(-1.0),
        Node::Binary(Op::Mul, Expr(0), Expr(1)),
        Node::Num(2.0),
        Node::Var(0),
        Node::Var(1),
        Node::Binary(Op::Or, Expr(4), Expr(5)),
        Node::Binary(Op::Div, Expr(3), Expr(6)),
        Node::Num(1.0),
        Node::Binary(Op::Ge, Expr(7), Expr(8)),
    ];
    let values = [vec![0.0, 1.0]];
    let domain = |slot: u32| values.get(slot as usize).map(Vec::as_slice);
    let memo = Memo::new(vec!["a".into(), "f".into()]);
    let zero = eval(&nodes, Expr(2), &|_| num(0.0), &[], &domain, &memo);
    let look = |slot: usize| if slot == 0 { input(0) } else { zero.clone() };
    let out = eval(&nodes, Expr(9), &look, &[], &domain, &memo);
    for a in [0, 1] {
        let Value::Num(loader) = expr::eval(&nodes, Expr(9), &|slot| Value::Num(if slot == 0 { f64::from(a) } else { -0.0 }), &[]) else { panic!("unknown") };
        assert_eq!(out.at(|_| a), &Leaf::Num(loader), "a = {a}");
    }
}

#[test]
fn what_both_ways_through_an_unknown_agree_on_is_kept() {
    let nodes = vec![
        Node::Atom(0),
        Node::Var(0),
        Node::Num(1.0),
        Node::Binary(Op::Eq, Expr(1), Expr(2)),
        Node::Binary(Op::Or, Expr(0), Expr(3)),
        Node::Var(1),
        Node::Binary(Op::Eq, Expr(5), Expr(2)),
        Node::Binary(Op::And, Expr(4), Expr(6)),
    ];
    let values = [vec![0.0, 1.0], vec![0.0, 1.0]];
    let domain = |slot: u32| values.get(slot as usize).map(Vec::as_slice);
    let memo = Memo::new(vec!["x".into(), "y".into()]);
    let out = eval(&nodes, Expr(7), &|slot| input(slot as u32), &[Value::Unknown], &domain, &memo);
    let at = |x: i32, y: i32| *out.at(|name| if name == "x" { x } else { y });
    assert_eq!([at(0, 0), at(1, 0)], [Leaf::Num(0.0), Leaf::Num(0.0)]);
    assert_eq!([at(0, 1), at(1, 1)], [Leaf::Unknown, Leaf::Num(1.0)]);
}

#[test]
fn a_name_given_a_value_is_read_as_it_and_an_input_named_later_is_tested_by_its_name() {
    let nodes = vec![Node::Atom(0), Node::Num(1.0), Node::Binary(Op::Eq, Expr(0), Expr(1))];
    let values = [vec![0.0, 1.0], vec![0.0, 1.0], vec![0.0, 1.0]];
    let domain = |slot: u32| values.get(slot as usize).map(Vec::as_slice);
    let mut memo = Memo::new(vec!["x".into(), "y".into()]);
    let slot = memo.name("cursor".into());
    let out = eval_named(&nodes, Expr(2), &|_| num(0.0), (&[Value::Unknown], &|_| Some(input(slot))), &domain, &memo);
    assert_eq!([*out.at(|name| i32::from(name == "cursor")), *out.at(|name| i32::from(name != "cursor"))], [Leaf::Num(1.0), Leaf::Num(0.0)]);
}

#[test]
fn the_clock_is_kept_through_scaling_alone_and_anything_else_of_it_is_unknown() {
    let nodes = vec![Node::Atom(0), Node::Num(4.0), Node::Binary(Op::Mul, Expr(0), Expr(1)), Node::Binary(Op::Div, Expr(2), Expr(1)), Node::Binary(Op::Add, Expr(0), Expr(1)), Node::Binary(Op::Gt, Expr(0), Expr(1))];
    let memo = Memo::new(Vec::new());
    let read = |at: u32| *eval_named(&nodes, Expr(at), &|_| num(0.0), (&[Value::Unknown], &|_| Some(clock(1.0))), &|_| None, &memo).at(|_| 0);
    assert_eq!([read(2), read(3), read(4), read(5)], [Leaf::Clock(4.0), Leaf::Clock(1.0), Leaf::Unknown, Leaf::Unknown]);
    assert_ne!(read(2), read(3));
    let ran = clock(1.0);
    assert_eq!([memo.select(&ran, &num(1.0), &num(1.0)), memo.select(&ran, &num(1.0), &num(0.0))], [num(1.0), super::unknown()]);
    assert!(memo.region(&ran, Want::Taken).is_always() && memo.region(&ran, Want::Passed).is_always());
}

#[test]
fn a_clock_and_a_number_of_the_same_value_are_digested_apart() {
    use std::hash::BuildHasher;
    let digest = |leaf: Leaf| fx_hash::FxBuild::default().hash_one(leaf);
    assert_ne!(digest(Leaf::Clock(1.0)), digest(Leaf::Num(1.0)));
}

#[test]
fn a_constant_condition_is_taken_where_it_is_not_zero_and_passed_where_it_is() {
    let memo = Memo::new(Vec::new());
    assert!(memo.region(&num(2.0), Want::Taken).is_always() && memo.region(&num(2.0), Want::Passed).is_never());
    assert!(memo.region(&num(0.0), Want::Taken).is_never() && memo.region(&num(0.0), Want::Passed).is_always());
    assert_eq!([memo.select(&num(2.0), &num(1.0), &num(0.0)), memo.select(&num(0.0), &num(1.0), &num(0.0))], [num(1.0), num(0.0)]);
}

#[test]
fn a_term_reading_a_fallen_slot_holds_and_the_rest_of_its_condition_is_read() {
    let nodes = vec![Node::Var(0), Node::Num(1.0), Node::Num(0.0), Node::Binary(Op::And, Expr(0), Expr(1)), Node::Binary(Op::And, Expr(0), Expr(2))];
    let memo = Memo::new(Vec::new());
    let read = |at: u32| guard(&nodes, Expr(at), &|_| num(0.0), &[], &|_| None, &memo, &|slot| slot == 0);
    assert_eq!([read(3), read(4)], [num(1.0), num(0.0)]);
}

#[test]
fn a_sighting_beside_an_unknown_is_a_sighting_under_and_and_unknown_under_or() {
    let nodes = vec![Node::Atom(0), Node::Atom(1), Node::Binary(Op::And, Expr(0), Expr(1)), Node::Binary(Op::And, Expr(1), Expr(0)), Node::Binary(Op::Or, Expr(0), Expr(1)), Node::Binary(Op::Or, Expr(1), Expr(0))];
    let memo = Memo::new(Vec::new());
    let read = |colour: Option<f64>, at: u32| {
        let named = |slot: usize| (slot == 0).then(|| super::sighted(colour));
        *eval_named(&nodes, Expr(at), &|_| num(0.0), (&[Value::Unknown, Value::Unknown], &named), &|_| None, &memo).at(|_| 0)
    };
    let sighted = Leaf::Sighted(f64::NAN);
    assert_eq!([read(None, 2), read(None, 3), read(None, 4), read(None, 5)], [sighted, sighted, Leaf::Unknown, Leaf::Unknown]);
    assert_eq!([read(Some(1.0), 2), read(Some(0.0), 2), read(Some(0.0), 3)], [sighted, Leaf::Sighted(0.0), Leaf::Sighted(0.0)], "at the colour pass");
}

#[test]
fn one_of_several_numbers_answers_what_they_all_answer_alike_and_is_unknown_to_the_rest() {
    let memo = Memo::new(Vec::new());
    let two = memo.either(&super::unknown(), &num(1.0), &num(0.0));
    let one = memo.either(&super::unknown(), &num(3.0), &two);
    let nodes = vec![Node::Var(0), Node::Num(2.0), Node::Num(1.0), Node::Binary(Op::Eq, Expr(0), Expr(1)), Node::Binary(Op::Gt, Expr(1), Expr(0)), Node::Binary(Op::Eq, Expr(2), Expr(0)), Node::Binary(Op::Add, Expr(0), Expr(2)), Node::Not(Expr(0))];
    let read = |held: &Sym, at: u32| super::eval(&nodes, Expr(at), &|_| held.clone(), &[], &|_| None, &memo);
    assert_eq!([read(&two, 3), read(&two, 4), read(&one, 3), read(&one, 4)], [num(0.0), num(1.0), num(0.0), super::unknown()]);
    assert_eq!([read(&two, 5), read(&two, 6), read(&two, 7)], [super::unknown(), super::unknown(), super::unknown()]);
    for apart in [num(0.5), num(-1.0), num(64.0), super::unknown()] {
        assert_eq!(memo.either(&super::unknown(), &apart, &num(0.0)), super::unknown(), "{apart:?}");
    }
    assert_eq!([memo.either(&num(1.0), &num(1.0), &num(0.0)), memo.select(&super::unknown(), &two, &num(5.0))], [num(1.0), super::unknown()]);
    assert_eq!(super::widened(&two), Some(super::unknown()));
}

#[test]
fn a_join_is_taken_from_a_run_beside_only_where_the_input_it_tests_has_the_same_name() {
    let joins = Joins::default();
    let beside = |name: &str| Memo::new(vec![name.into()]).beside(&joins, &[None]);
    let tested = |memo: &Memo, slot| memo.select(&input(slot), &num(1.0), &num(2.0)).support().join(" ");
    let (mut a, mut again, b) = (beside("a"), beside("a"), beside("b"));
    assert_eq!([&a, &again, &b].map(|memo| tested(memo, 0)), ["a", "a", "b"]);
    let slots = [a.name("c".into()), again.name("d".into())];
    assert_eq!([tested(&a, slots[0]), tested(&again, slots[1])], ["c", "d"]);
    let join = (input(0), num(1.0), num(2.0), true);
    let shared = [joins.over(&["a".into()]), joins.over(&["a".into()])];
    assert_eq!([shared[0].joined(&join, || num(3.0)), shared[1].joined(&join, || unreachable!("worked out again"))], [num(3.0), num(3.0)]);
}

#[test]
fn a_run_takes_what_those_over_before_it_worked_out_but_for_an_input_that_held_other_values() {
    let joins = Joins::default();
    let nodes = vec![Node::Var(0), Node::Num(1.0), Node::Binary(Op::Add, Expr(0), Expr(1))];
    let begun = |values: &[f64]| Memo::new(vec!["a".into()]).beside(&joins, &[Some(values.into())]);
    let raised = |memo: &Memo, values: &[f64]| {
        let asked = std::cell::Cell::new(0);
        let domain = |_| {
            asked.set(asked.get() + 1);
            Some(values)
        };
        let raised = eval(&nodes, Expr(2), &|_| input(0), &[], &domain, memo);
        (raised.at(|_| values[0] as i32) == num(values[0] + 1.0).constant().unwrap(), asked.get())
    };
    let (first, early) = (begun(&[1.0, 2.0]), begun(&[1.0, 2.0]));
    assert_eq!(raised(&first, &[1.0, 2.0]), (true, 1));
    drop(first);
    let (mut one, two, other) = (begun(&[1.0, 2.0]), begun(&[1.0, 2.0]), begun(&[5.0, 6.0]));
    assert_eq!([raised(&one, &[1.0, 2.0]), raised(&two, &[1.0, 2.0])], [(true, 0); 2]);
    assert_eq!([raised(&early, &[1.0, 2.0]), raised(&other, &[5.0, 6.0])], [(true, 1); 2]);
    drop(other);
    one.name("b".into());
    assert_eq!(raised(&one, &[1.0, 2.0]), (true, 0));
    one.holding(&[Some([7.0, 8.0].into()), None]);
    assert_eq!(raised(&one, &[7.0, 8.0]), (true, 1));
}
