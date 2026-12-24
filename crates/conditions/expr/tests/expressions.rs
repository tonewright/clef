// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_expr::value::{self, Load};
use xxmi_expr as expr;
use xxmi_expr::{Context, ExprError, Fault, Names, Nodes, Optimistic, Referent, Scopes, Span, Variable};

struct Nothing;

impl Names for Nothing {
    fn variable(&self, _name: &[u8]) -> Variable {
        Variable::Missing
    }

    fn section(&self, _referent: Referent, _name: &[u8]) -> bool {
        false
    }
}

fn parse_in(text: &str, names: &dyn Names, inside_list: bool) -> Result<Option<f32>, ExprError> {
    let scopes = Scopes::default();
    let context = Context { source: text.as_bytes(), names, locals: inside_list.then_some(&scopes) };
    let mut nodes = Nodes::default();
    expr::parse(&context, Span::new(0, text.len()), &mut nodes).map(|root| value::constant(&nodes, text.as_bytes(), root, Load::Condition))
}

fn value_of(text: &str) -> f32 {
    parse_in(text, &Optimistic, true).expect("parses").expect("constant")
}

fn fault(text: &str) -> Fault {
    parse_in(text, &Optimistic, true).expect_err("refused").fault
}

#[test]
fn unary_minus_binds_tighter_than_power() {
    assert_eq!(value_of("-2**2"), 4.0);
}

#[test]
fn power_is_right_associative() {
    assert_eq!(value_of("2**3**2"), 512.0);
}

#[test]
fn a_unary_operator_after_power_applies_to_the_exponent() {
    assert_eq!(value_of("4**-1"), 0.25);
}

#[test]
fn multiplication_binds_tighter_than_addition_and_shifts_bind_looser() {
    assert_eq!(value_of("1 + 2 * 3"), 7.0);
    assert_eq!(value_of("1 << 2 + 1"), 8.0);
}

#[test]
fn relational_binds_tighter_than_equality() {
    assert_eq!(value_of("1 < 2 == 1"), 1.0);
}

#[test]
fn bitwise_and_binds_tighter_than_xor_then_or() {
    assert_eq!(value_of("1 | 6 ^ 3 & 2"), 5.0);
}

#[test]
fn logical_and_binds_tighter_than_or() {
    assert_eq!(value_of("1 || 0 && 0"), 1.0);
}

#[test]
fn subtracting_a_negation_reads_as_binary_then_unary() {
    assert_eq!(value_of("1 - -1"), 2.0);
}

#[test]
fn parentheses_group_before_any_operator() {
    assert_eq!(value_of("(1 + 2) * 3"), 9.0);
}

#[test]
fn a_function_needs_its_parenthesis_immediately() {
    assert_eq!(value_of("abs(-3) + floor(2.5)"), 5.0);
    assert_eq!(fault("abs (1)"), Fault::Identifier);
}

#[test]
fn numbers_read_as_wcstof_reads_them() {
    assert_eq!(value_of("1e3"), 1000.0);
    assert_eq!(value_of("0x10"), 16.0);
    assert_eq!(value_of("0b101"), 5.0);
    assert_eq!(value_of(".5"), 0.5);
}

#[test]
fn a_word_that_starts_with_inf_reads_as_infinity_then_the_rest() {
    assert_eq!(fault("infx1"), Fault::Adjacent);
    assert_eq!(fault("info"), Fault::Identifier);
}

#[test]
fn a_single_equals_is_not_an_operator() {
    assert_eq!(fault("$a = 0"), Fault::Identifier);
}

#[test]
fn an_inline_comment_refuses_the_expression() {
    assert_eq!(fault("1 ; note"), Fault::Identifier);
}

#[test]
fn a_hyphen_joins_a_target_name_so_subtraction_needs_spaces() {
    assert!(parse_in("resourcefoo-1", &Nothing, true).is_err());
    assert!(parse_in("$a-1", &Optimistic, true).is_ok());
}

#[test]
fn empty_and_unmatched_parentheses_are_refused() {
    assert_eq!(fault("()"), Fault::Empty);
    assert_eq!(fault("(1"), Fault::UnmatchedOpen);
    assert_eq!(fault("1)"), Fault::UnmatchedClose);
}

#[test]
fn two_operands_in_a_row_are_refused() {
    assert_eq!(fault("1 2"), Fault::Adjacent);
}

#[test]
fn a_dangling_operator_is_refused() {
    assert_eq!(fault("1 +"), Fault::Unexpected);
}

#[test]
fn an_unknown_variable_is_refused() {
    assert_eq!(parse_in("$a", &Nothing, true).expect_err("refused").fault, Fault::Variable);
}

#[test]
fn a_namespaced_variable_is_one_operand() {
    assert!(parse_in(r"$\WWMIv1\active == 1", &Optimistic, true).is_ok());
}

#[test]
fn a_non_ascii_variable_name_ends_at_its_first_non_ascii_character() {
    assert!(parse_in("$draw_勒 == 1", &Optimistic, true).is_err());
}

#[test]
fn outside_a_command_list_only_some_operands_are_allowed() {
    assert!(parse_in("time > 1", &Nothing, false).is_ok());
    assert!(parse_in("rt_width > 1", &Nothing, false).is_err());
    assert!(parse_in("vs-cb4 > 1", &Nothing, false).is_err());
    assert!(parse_in("rt_width > 1", &Nothing, true).is_ok());
}

#[test]
fn a_slot_and_a_shader_are_operands_inside_a_command_list() {
    assert!(parse_in("ps-t0 === -0.0", &Nothing, true).is_ok());
    assert!(parse_in("vs == 1", &Nothing, true).is_ok());
    assert!(parse_in("vs-u0 == 1", &Nothing, true).is_err());
}

#[test]
fn a_resource_operand_must_exist() {
    assert!(parse_in("resourcefoo == 1", &Nothing, true).is_err());
    assert!(parse_in("resourcefoo == 1", &Optimistic, true).is_ok());
}

#[test]
fn a_resource_member_takes_its_arguments_as_expressions() {
    assert!(parse_in("resourcefoo->hashregion(0, 16) == 1", &Optimistic, true).is_ok());
    assert!(parse_in("resourcefoo->hashregion(0) == 1", &Optimistic, true).is_err());
}

#[test]
fn identical_compares_the_bits_of_negative_zero() {
    assert_eq!(value_of("-0.0 === 0.0"), 0.0);
    assert_eq!(value_of("-0.0 == 0.0"), 1.0);
}
