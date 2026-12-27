// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Binary, Expr, Node, Nodes, Unary};

// As MSVC's truncating conversion yields it: out of range or NaN is `INT_MIN`.
fn to_int(value: f32) -> i32 {
    if value.is_nan() || !(-2_147_483_648.0..2_147_483_648.0).contains(&value) {
        i32::MIN
    } else {
        value as i32
    }
}

fn truth(value: bool) -> f32 {
    if value {
        1.0
    } else {
        0.0
    }
}

/// One unary operator over a float, as the loader's `DEFINE_OPERATOR` body computes it; `None` for `random`.
pub fn unary(op: Unary, rhs: f32) -> Option<f32> {
    let wide = f64::from(rhs);
    Some(match op {
        Unary::Not => truth(rhs == 0.0),
        Unary::BitNot => !to_int(rhs) as f32,
        Unary::Plus => rhs,
        Unary::Minus => -rhs,
        Unary::CountBits => (to_int(rhs) as u32).count_ones() as f32,
        Unary::Sin => wide.sin() as f32,
        Unary::Cos => wide.cos() as f32,
        Unary::Tan => wide.tan() as f32,
        Unary::Asin => wide.asin() as f32,
        Unary::Acos => wide.acos() as f32,
        Unary::Atan => wide.atan() as f32,
        Unary::Abs => rhs.abs(),
        Unary::Sign => truth(rhs > 0.0) - truth(rhs < 0.0),
        Unary::Ceil => rhs.ceil(),
        Unary::Floor => rhs.floor(),
        Unary::Trunc => rhs.trunc(),
        Unary::Round => rhs.round(),
        Unary::Frac => rhs - rhs.floor(),
        Unary::Sqrt => rhs.sqrt(),
        Unary::Rsqrt => (1.0 / wide.sqrt()) as f32,
        Unary::Exp => wide.exp() as f32,
        Unary::Exp2 => wide.exp2() as f32,
        Unary::Log => wide.ln() as f32,
        Unary::Log2 => wide.log2() as f32,
        Unary::Saturate => wide.clamp(0.0, 1.0) as f32,
        Unary::Random => return None,
    })
}

/// One binary operator over two floats, as the loader's `DEFINE_OPERATOR` body computes it.
pub fn binary(op: Binary, lhs: f32, rhs: f32) -> f32 {
    let shift = |value: i32, by: i32, left: bool| {
        let by = (by as u32) & 31;
        (if left { value.wrapping_shl(by) } else { value.wrapping_shr(by) }) as f32
    };
    match op {
        Binary::Pow => f64::from(lhs).powf(f64::from(rhs)) as f32,
        Binary::Mul => lhs * rhs,
        Binary::Div => lhs / rhs,
        Binary::FloorDiv => (lhs / rhs).floor(),
        Binary::Rem => lhs % rhs,
        Binary::Add => lhs + rhs,
        Binary::Sub => lhs - rhs,
        Binary::Shl => shift(to_int(lhs), to_int(rhs), true),
        Binary::Shr => shift(to_int(lhs), to_int(rhs), false),
        Binary::Lt => truth(lhs < rhs),
        Binary::Le => truth(lhs <= rhs),
        Binary::Gt => truth(lhs > rhs),
        Binary::Ge => truth(lhs >= rhs),
        Binary::Eq => truth(lhs == rhs),
        Binary::Ne => truth(lhs != rhs),
        Binary::Same => truth(lhs.to_bits() == rhs.to_bits()),
        Binary::NotSame => truth(lhs.to_bits() != rhs.to_bits()),
        Binary::BitAnd => (to_int(lhs) & to_int(rhs)) as f32,
        Binary::BitXor => (to_int(lhs) ^ to_int(rhs)) as f32,
        Binary::BitOr => (to_int(lhs) | to_int(rhs)) as f32,
        Binary::And => truth(lhs != 0.0 && rhs != 0.0),
        Binary::Or => truth(lhs != 0.0 || rhs != 0.0),
    }
}

/// When the loader evaluates an expression before anything runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    /// A preamble `condition`: nothing that moves (`static_evaluate` without variables).
    Condition,
    /// A `[Constants]` initialiser or a setting: variables and the clock too.
    Initialiser,
}

enum Operand {
    Value(f32),
    Unknown,
    Moving,
}

/// A keyword's `CommandListOperand::static_evaluate`, the hunting keys taken as hunting off.
fn keyword(name: &[u8], load: Load) -> Operand {
    let is = |word: &str| name.eq_ignore_ascii_case(word.as_bytes());
    let prefixed = |prefix: &str| name.len() > prefix.len() && name[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes());
    let clock = load == Load::Initialiser && ["time", "frame_time", "frame_number"].iter().any(|w| is(w));
    if ["hunting", "frame_analysis", "sli", "stereo_active", "stereo_available"].iter().any(|w| is(w)) {
        Operand::Value(0.0)
    } else if let Some(value) = crate::literal::literal(name) {
        Operand::Value(value)
    } else if prefixed("dxgi_format_") || prefixed("d3d11_bind_") || clock {
        Operand::Unknown
    } else {
        Operand::Moving
    }
}

fn operand(nodes: &Nodes, source: &[u8], expr: Expr, load: Load) -> Operand {
    match nodes.get(expr) {
        Node::Number { value, .. } => Operand::Value(value),
        Node::Variable(_) | Node::Local(_) if load == Load::Initialiser => Operand::Unknown,
        Node::Keyword(name) => keyword(name.of(source), load),
        _ => Operand::Moving,
    }
}

/// Fold an expression bottom-up without recursion; `Err` where it reads something that moves.
fn fold(nodes: &Nodes, source: &[u8], root: Expr, load: Load) -> Result<Option<f32>, ()> {
    let mut pending = vec![(root, false)];
    let mut values: Vec<Option<f32>> = Vec::new();
    while let Some((expr, visited)) = pending.pop() {
        match (nodes.get(expr), visited) {
            (Node::Unary(_, rhs), false) => pending.extend([(expr, true), (rhs, false)]),
            (Node::Binary(_, lhs, rhs), false) => pending.extend([(expr, true), (rhs, false), (lhs, false)]),
            (Node::Unary(op, _), true) => {
                let rhs = values.pop().flatten();
                values.push(rhs.and_then(|rhs| unary(op, rhs)));
            }
            (Node::Binary(op, _, _), true) => {
                let rhs = values.pop().flatten();
                let lhs = values.pop().flatten();
                values.push(lhs.zip(rhs).map(|(lhs, rhs)| binary(op, lhs, rhs)));
            }
            _ => match operand(nodes, source, expr, load) {
                Operand::Value(value) => values.push(Some(value)),
                Operand::Unknown => values.push(None),
                Operand::Moving => return Err(()),
            },
        }
    }
    Ok(values.pop().flatten())
}

/// Whether the loader can evaluate the expression at load.
pub fn is_static(nodes: &Nodes, source: &[u8], expr: Expr, load: Load) -> bool {
    fold(nodes, source, expr, load).is_ok()
}

/// The value the loader computes at load, where it is knowable here: not for `random`, a format name no enum holds, a
/// variable or the clock.
pub fn constant(nodes: &Nodes, source: &[u8], expr: Expr, load: Load) -> Option<f32> {
    fold(nodes, source, expr, load).ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::{binary, to_int, unary};
    use crate::{Binary, Unary};

    #[test]
    fn a_float_out_of_int_range_truncates_to_int_min() {
        assert_eq!(to_int(3e9), i32::MIN);
        assert_eq!(to_int(f32::NAN), i32::MIN);
        assert_eq!(to_int(-7.9), -7);
    }

    #[test]
    fn whole_division_goes_down_and_a_half_rounds_away_from_zero() {
        assert_eq!((binary(Binary::FloorDiv, -1.0, 2.0), binary(Binary::FloorDiv, 5.0, 2.0)), (-1.0, 2.0));
        assert_eq!([2.5, -2.5, 0.5].map(|half| unary(Unary::Round, half)), [Some(3.0), Some(-3.0), Some(1.0)]);
    }

    #[test]
    fn identical_compares_bits_so_negative_zero_differs() {
        assert_eq!(binary(Binary::Same, -0.0, 0.0), 0.0);
        assert_eq!(binary(Binary::Eq, -0.0, 0.0), 1.0);
    }

    #[test]
    fn nan_is_truthy_to_logical_operators() {
        assert_eq!(binary(Binary::And, f32::NAN, 1.0), 1.0);
        assert_eq!(unary(Unary::Not, f32::NAN), Some(0.0));
    }

    #[test]
    fn random_has_no_knowable_value() {
        assert_eq!(unary(Unary::Random, 1.0), None);
    }
}
