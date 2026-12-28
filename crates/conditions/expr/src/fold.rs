// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::lex::{Op, Token};
use crate::{Binary, Expr, ExprError, Fault, Node, Nodes, Unary};

const PASSES: [&[Binary]; 10] = [
    &[Binary::Mul, Binary::Div, Binary::FloorDiv, Binary::Rem],
    &[Binary::Add, Binary::Sub],
    &[Binary::Shl, Binary::Shr],
    &[Binary::Lt, Binary::Le, Binary::Gt, Binary::Ge],
    &[Binary::Eq, Binary::Ne, Binary::Same, Binary::NotSame],
    &[Binary::BitAnd],
    &[Binary::BitXor],
    &[Binary::BitOr],
    &[Binary::And],
    &[Binary::Or],
];

/// Group parentheses, then fold each group in the loader's passes (CL `CommandListExpression::parse`).
///
/// In place: a closed group is folded where it lies and replaced by its one operand.
pub(crate) fn fold(tokens: &mut [Token], nodes: &mut Nodes, base: u32) -> Result<Expr, ExprError> {
    if let [Token::Operand(expr)] = tokens {
        return Ok(*expr);
    }
    if let Some(expr) = chain(tokens, nodes) {
        return Ok(expr);
    }
    let mut opens: Vec<(usize, u32)> = Vec::new();
    let mut write = 0;
    for read in 0..tokens.len() {
        match tokens[read] {
            Token::Op(Op::Open, at) => opens.push((write, at)),
            Token::Op(Op::Close, at) => {
                let (start, opened) = opens.pop().ok_or(ExprError { at, fault: Fault::UnmatchedClose })?;
                let expr = reduce(&mut tokens[start..write], nodes, opened)?;
                tokens[start] = Token::Operand(expr);
                write = start + 1;
            }
            token => {
                tokens[write] = token;
                write += 1;
            }
        }
    }
    if let Some(&(_, at)) = opens.first() {
        return Err(ExprError { at, fault: Fault::UnmatchedOpen });
    }
    reduce(&mut tokens[..write], nodes, base)
}

/// The pass that folds `binary`, tightest first; `Pow` is pass 0 and binds to the right.
fn pass_of(binary: Binary) -> u8 {
    match binary {
        Binary::Pow => 0,
        Binary::Mul | Binary::Div | Binary::FloorDiv | Binary::Rem => 1,
        Binary::Add | Binary::Sub => 2,
        Binary::Shl | Binary::Shr => 3,
        Binary::Lt | Binary::Le | Binary::Gt | Binary::Ge => 4,
        Binary::Eq | Binary::Ne | Binary::Same | Binary::NotSame => 5,
        Binary::BitAnd => 6,
        Binary::BitXor => 7,
        Binary::BitOr => 8,
        Binary::And => 9,
        Binary::Or => 10,
    }
}

// The longest chain folded without allocating: a longer one goes through the loader's passes.
const OPERANDS: usize = 16;
const OPERATORS: usize = OPERANDS - 1;

/// Operands alternating with binary operators, nothing else: the loader's passes fold this exactly as
/// precedence climbing does, so it is folded in one pass. `None` for any other shape.
fn chain(tokens: &[Token], nodes: &mut Nodes) -> Option<Expr> {
    if tokens.len() < 3 || tokens.len().is_multiple_of(2) || tokens.len() > OPERANDS + OPERATORS {
        return None;
    }
    for (index, token) in tokens.iter().enumerate() {
        let fits = match token {
            Token::Operand(_) => index % 2 == 0,
            Token::Op(op, _) => index % 2 == 1 && binary_of(*op).is_some(),
        };
        if !fits {
            return None;
        }
    }
    let mut operands = [Expr(0); OPERANDS];
    let mut operators = [Binary::Or; OPERATORS];
    let (mut values, mut pending) = (0, 0);
    let mut reduce_top = |operands: &mut [Expr; OPERANDS], values: &mut usize, operator: Binary| {
        let rhs = operands[*values - 1];
        let lhs = operands[*values - 2];
        operands[*values - 2] = nodes.push(Node::Binary(operator, lhs, rhs));
        *values -= 1;
    };
    for token in tokens {
        match *token {
            Token::Operand(expr) => {
                operands[values] = expr;
                values += 1;
            }
            Token::Op(op, _) => {
                let binary = binary_of(op)?;
                let pass = pass_of(binary);
                while pending > 0 {
                    let top = pass_of(operators[pending - 1]);
                    let folds_first = top < pass || (top == pass && pass != 0);
                    if !folds_first {
                        break;
                    }
                    pending -= 1;
                    reduce_top(&mut operands, &mut values, operators[pending]);
                }
                operators[pending] = binary;
                pending += 1;
            }
        }
    }
    while pending > 0 {
        pending -= 1;
        reduce_top(&mut operands, &mut values, operators[pending]);
    }
    Some(operands[0])
}

struct Level<'t> {
    items: &'t mut [Token],
    len: usize,
}

impl Level<'_> {
    fn operand(&self, at: usize) -> Option<Expr> {
        match self.items[..self.len].get(at) {
            Some(Token::Operand(expr)) => Some(*expr),
            _ => None,
        }
    }

    fn collapse(&mut self, at: usize, count: usize, token: Token) {
        self.items[at] = token;
        self.items.copy_within(at + count..self.len, at + 1);
        self.len -= count - 1;
    }
}

fn reduce(items: &mut [Token], nodes: &mut Nodes, at: u32) -> Result<Expr, ExprError> {
    if items.is_empty() {
        return Err(ExprError { at, fault: Fault::Empty });
    }
    let len = items.len();
    let mut present = 0u32;
    let mut unaries = false;
    for token in items.iter() {
        if let Token::Op(op, _) = token {
            unaries |= unary_of(*op).is_some();
            if let Some(binary) = binary_of(*op) {
                present |= 1 << binary as u32;
            }
        }
    }
    let mut level = Level { items, len };
    if unaries {
        unary(&mut level, nodes);
    }
    if present & (1 << Binary::Pow as u32) != 0 {
        right(&mut level, nodes, Binary::Pow);
    }
    for pass in PASSES {
        if pass.iter().any(|binary| present & (1 << *binary as u32) != 0) {
            left(&mut level, nodes, pass);
        }
    }
    match &level.items[..level.len] {
        [Token::Operand(expr)] => Ok(*expr),
        [_, Token::Op(_, at), ..] | [Token::Op(_, at), ..] => Err(ExprError { at: *at, fault: Fault::Unexpected }),
        _ => Err(ExprError { at, fault: Fault::Unexpected }),
    }
}

fn unary_of(op: Op) -> Option<Unary> {
    match op {
        Op::Not => Some(Unary::Not),
        Op::BitNot => Some(Unary::BitNot),
        Op::Plus => Some(Unary::Plus),
        Op::Minus => Some(Unary::Minus),
        Op::Function(function) => Some(function),
        _ => None,
    }
}

fn binary_of(op: Op) -> Option<Binary> {
    match op {
        Op::Plus => Some(Binary::Add),
        Op::Minus => Some(Binary::Sub),
        Op::Binary(binary) => Some(binary),
        _ => None,
    }
}

fn unary(level: &mut Level, nodes: &mut Nodes) {
    let mut at = level.len as isize - 2;
    while at >= 0 {
        let p = at as usize;
        if let (Token::Op(op, _), Some(rhs)) = (level.items[p], level.operand(p + 1)) {
            if let Some(function) = unary_of(op) {
                if p == 0 || level.operand(p - 1).is_none() {
                    let folded = Token::Operand(nodes.push(Node::Unary(function, rhs)));
                    level.collapse(p, 2, folded);
                }
            }
        }
        at -= 1;
    }
}

fn binary_at(level: &Level, p: usize, pass: &[Binary]) -> Option<(Binary, Expr, Expr)> {
    let Token::Op(op, _) = level.items[p] else { return None };
    let binary = binary_of(op).filter(|b| pass.contains(b))?;
    Some((binary, level.operand(p - 1)?, level.operand(p + 1)?))
}

fn right(level: &mut Level, nodes: &mut Nodes, binary: Binary) {
    let mut at = level.len as isize - 2;
    while at >= 1 {
        let p = at as usize;
        match binary_at(level, p, &[binary]) {
            Some((binary, lhs, rhs)) => {
                level.collapse(p - 1, 3, Token::Operand(nodes.push(Node::Binary(binary, lhs, rhs))));
                at -= 2;
            }
            None => at -= 1,
        }
    }
}

fn left(level: &mut Level, nodes: &mut Nodes, pass: &[Binary]) {
    let mut p = 1;
    while p + 1 < level.len {
        match binary_at(level, p, pass) {
            Some((binary, lhs, rhs)) => {
                level.collapse(p - 1, 3, Token::Operand(nodes.push(Node::Binary(binary, lhs, rhs))));
            }
            None => p += 1,
        }
    }
}
