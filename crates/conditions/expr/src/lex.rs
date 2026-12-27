// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::number::float_token;
use crate::scan::{identifier_end, target_end, variable_end};
use crate::{Binary, Context, Expr, ExprError, Fault, Node, Nodes, Unary};
use crate::names::Variable;
use crate::target;
use crate::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Op {
    Open,
    Close,
    Not,
    BitNot,
    Plus,
    Minus,
    Function(Unary),
    Binary(Binary),
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Token {
    Op(Op, u32),
    Operand(Expr),
}

const FUNCTIONS: [(&str, Unary); 22] = [
    ("countbits", Unary::CountBits),
    ("sin", Unary::Sin),
    ("cos", Unary::Cos),
    ("tan", Unary::Tan),
    ("asin", Unary::Asin),
    ("acos", Unary::Acos),
    ("atan", Unary::Atan),
    ("abs", Unary::Abs),
    ("sign", Unary::Sign),
    ("ceil", Unary::Ceil),
    ("floor", Unary::Floor),
    ("trunc", Unary::Trunc),
    ("round", Unary::Round),
    ("frac", Unary::Frac),
    ("sqrt", Unary::Sqrt),
    ("rsqrt", Unary::Rsqrt),
    ("exp", Unary::Exp),
    ("exp2", Unary::Exp2),
    ("log", Unary::Log),
    ("log2", Unary::Log2),
    ("saturate", Unary::Saturate),
    ("random", Unary::Random),
];

fn fail(at: usize, fault: Fault) -> ExprError {
    ExprError { at: at as u32, fault }
}

/// The longest operator at the start of `remain`, as the loader's ordered table finds it.
fn operator(remain: &[u8]) -> Option<(usize, Op)> {
    let next = |i: usize| remain.get(i).copied().unwrap_or(0);
    let binary = |len: usize, b: Binary| Some((len, Op::Binary(b)));
    match remain[0] {
        b'=' if next(1) == b'=' && next(2) == b'=' => binary(3, Binary::Same),
        b'=' if next(1) == b'=' => binary(2, Binary::Eq),
        b'!' if next(1) == b'=' && next(2) == b'=' => binary(3, Binary::NotSame),
        b'!' if next(1) == b'=' => binary(2, Binary::Ne),
        b'!' => Some((1, Op::Not)),
        b'<' if next(1) == b'<' => binary(2, Binary::Shl),
        b'<' if next(1) == b'=' => binary(2, Binary::Le),
        b'<' => binary(1, Binary::Lt),
        b'>' if next(1) == b'>' => binary(2, Binary::Shr),
        b'>' if next(1) == b'=' => binary(2, Binary::Ge),
        b'>' => binary(1, Binary::Gt),
        b'/' if next(1) == b'/' => binary(2, Binary::FloorDiv),
        b'/' => binary(1, Binary::Div),
        b'&' if next(1) == b'&' => binary(2, Binary::And),
        b'&' => binary(1, Binary::BitAnd),
        b'|' if next(1) == b'|' => binary(2, Binary::Or),
        b'|' => binary(1, Binary::BitOr),
        b'*' if next(1) == b'*' => binary(2, Binary::Pow),
        b'*' => binary(1, Binary::Mul),
        b'(' => Some((1, Op::Open)),
        b')' => Some((1, Op::Close)),
        b'~' => Some((1, Op::BitNot)),
        b'^' => binary(1, Binary::BitXor),
        b'%' => binary(1, Binary::Rem),
        b'+' => Some((1, Op::Plus)),
        b'-' => Some((1, Op::Minus)),
        _ => None,
    }
}

fn function(remain: &[u8]) -> Option<(usize, Unary)> {
    if !remain[0].is_ascii_alphabetic() {
        return None;
    }
    let len = identifier_end(remain, 0);
    if remain.get(len) != Some(&b'(') {
        return None;
    }
    let name = &remain[..len];
    FUNCTIONS.iter().find(|(spelled, _)| spelled.as_bytes().eq_ignore_ascii_case(name)).map(|(_, unary)| (len, *unary))
}

/// The loader's `tokenise`: operators, functions, then one operand at a time.
pub(crate) fn tokens(context: &Context, span: Span, nodes: &mut Nodes, tokens: &mut Vec<Token>) -> Result<(), ExprError> {
    let source = context.source;
    let end = span.to as usize;
    let mut at = span.from as usize;
    let mut last_was_operand = false;
    loop {
        while at < end && matches!(source[at], b' ' | b'\t') {
            at += 1;
        }
        if at >= end {
            return Ok(());
        }
        let remain = &source[at..end];
        if let Some((len, op)) = operator(remain) {
            tokens.push(Token::Op(op, at as u32));
            at += len;
            last_was_operand = false;
            continue;
        }
        if let Some((len, unary)) = function(remain) {
            tokens.push(Token::Op(Op::Function(unary), at as u32));
            at += len;
            last_was_operand = false;
            continue;
        }
        let (len, node) = operand(context, at, end, nodes)?;
        tokens.push(Token::Operand(nodes.push(node)));
        if last_was_operand {
            return Err(fail(at, Fault::Adjacent));
        }
        last_was_operand = true;
        at += len;
    }
}

fn operand(context: &Context, at: usize, end: usize, nodes: &mut Nodes) -> Result<(usize, Node), ExprError> {
    let source = context.source;
    let remain = &source[at..end];
    let inside_list = context.locals.is_some();
    let span = |len: usize| Span::new(at, at + len);

    if remain[0].is_ascii_digit() || remain[0] == b'.' {
        return match float_token(remain) {
            Ok(Some((len, value))) => Ok((len, Node::Number { at: span(len), value })),
            _ => Err(fail(at, Fault::Number)),
        };
    }

    if remain[0] == b'$' {
        if remain.len() >= 6 && remain[..5].eq_ignore_ascii_case(b"$pool") {
            let len = target_end(remain, 1).ok_or(fail(at, Fault::Bracket))?;
            let pool = len > 0 && (remain[len - 1] == b']' || !context.names.guesses());
            if pool && inside_list && target::target(context, span(len), true, true, nodes) {
                return Ok((len, Node::Target(span(len))));
            }
        }
        let len = variable_end(remain, 1);
        let name = &remain[..len];
        if len < 2 {
            return Err(fail(at, Fault::Variable));
        }
        if context.locals.is_some_and(|locals| locals.contains(name)) {
            return Ok((len, Node::Local(span(len))));
        }
        if context.names.variable(name) != Variable::Missing {
            return Ok((len, Node::Variable(span(len))));
        }
        return Err(fail(at, Fault::Variable));
    }

    let prefixed = matches!(remain[0], b'@' | b'#');
    if !prefixed {
        let mut len = identifier_end(remain, 0);
        if len > 0 && len + 1 < remain.len() && remain[len] == b'-' && remain[len + 1] == b'>' {
            len = 0;
        }
        if len > 0 {
            let token = span(len);
            let bytes = &remain[..len];
            if inside_list && target::target(context, token, true, false, nodes) {
                return Ok((len, Node::Target(token)));
            }
            if target::ini_param(bytes) {
                return Ok((len, Node::IniParam(token)));
            }
            if target::keyword(bytes).is_some_and(|outside| inside_list || outside) {
                return Ok((len, Node::Keyword(token)));
            }
            if let Ok(Some((special, value))) = float_token(remain) {
                return Ok((special, Node::Number { at: span(special), value }));
            }
            if inside_list && target::scissor(bytes) {
                return Ok((len, Node::Scissor(token)));
            }
        }
    }

    let len = target_end(remain, prefixed as usize).ok_or(fail(at, Fault::Bracket))?;
    if len > 0 {
        let token = span(len);
        if inside_list && target::target(context, token, true, true, nodes) {
            return Ok((len, Node::Target(token)));
        }
        if !prefixed && inside_list && target::shader(context, token, nodes) {
            return Ok((len, Node::Shader(token)));
        }
    }
    Err(fail(at, Fault::Identifier))
}
