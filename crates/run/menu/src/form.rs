// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_logic::expr::{apply, Op, Value};

/// A number a menu's hit test works out, as a sum of a share of each axis of the cursor and a number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Form([f64; 3]);

impl Form {
    /// The number `n`, wherever the cursor is.
    pub fn number(n: f64) -> Form {
        Form([0.0, 0.0, n])
    }

    /// `across` times the cursor's place on `axis`.
    pub fn along(axis: usize, across: f64) -> Form {
        Form(std::array::from_fn(|at| if at == axis { across } else { 0.0 }))
    }

    /// Whether the cursor moves it.
    pub fn moves(&self) -> bool {
        self.0[0] != 0.0 || self.0[1] != 0.0
    }

    /// `self op other`, `None` where that is no such sum.
    pub fn with(self, op: Op, other: Form) -> Option<Form> {
        let (a, b) = (self.0, other.0);
        match op {
            Op::Add => Some(Form(std::array::from_fn(|at| a[at] + b[at]))),
            Op::Sub => Some(Form(std::array::from_fn(|at| a[at] - b[at]))),
            Op::Mul if !other.moves() => Some(Form(a.map(|part| part * b[2]))),
            Op::Mul if !self.moves() => Some(Form(b.map(|part| part * a[2]))),
            Op::Div if !other.moves() && b[2] != 0.0 => Some(Form(a.map(|part| part / b[2]))),
            _ if !self.moves() && !other.moves() => match apply(op, a[2], b[2]) {
                Value::Num(n) => Some(Form::number(n)),
                Value::Unknown => None,
            },
            _ => None,
        }
    }

    /// The one axis a comparison of `self` with `other` turns on, and where on it.
    pub fn cut(self, other: Form) -> Option<(usize, f64)> {
        let apart = self.with(Op::Sub, other)?.0;
        let axis = match (apart[0] != 0.0, apart[1] != 0.0) {
            (true, false) => 0,
            (false, true) => 1,
            _ => return None,
        };
        Some((axis, -apart[2] / apart[axis]))
    }
}

impl std::ops::Neg for Form {
    type Output = Form;

    fn neg(self) -> Form {
        Form(self.0.map(|part| -part))
    }
}
