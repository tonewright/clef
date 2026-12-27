// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{is, starts, Reader, Statement};
use xxmi_expr::args::{Args, Mode};
use crate::expr;
use crate::flow::FlowBuilder;
use xxmi_expr::names::Variable;
use crate::text::is_blank;
use crate::Span;

/// `$[a-z_][a-z0-9_]*`, ASCII case ignored (CL `valid_variable_name`).
pub(crate) fn valid_name(bytes: &[u8]) -> bool {
    bytes.len() >= 2
        && bytes[0] == b'$'
        && (bytes[1].is_ascii_alphabetic() || bytes[1] == b'_')
        && bytes[2..].iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_')
}

/// A local or global a statement may write: in scope, or declared and not `locked`.
pub(super) fn writable(reader: &Reader, name: &[u8]) -> bool {
    name.first() == Some(&b'$')
        && (reader.scopes.contains(name) || reader.names.variable(name) == Variable::Free)
}

/// `local $x [= value]` and `$x = value` (CL `ParseCommandListVariableAssignment`).
pub(super) fn variable(reader: &mut Reader, key: Span, value: Span, text: Span) -> Option<Statement> {
    let line = if key.is_empty() { text } else { key };
    let bytes = reader.bytes(line);
    let declare = starts(bytes, "local");
    if !declare && bytes.first() != Some(&b'$') {
        return None;
    }
    let plain = !declare && bytes.iter().all(|b| !xxmi_expr::args::SPECIAL[*b as usize] || matches!(b, b' ' | b'\t'))
        && !bytes.last().is_some_and(|b| crate::text::is_space(*b));
    let mut args = Args::new(bytes, line.from as usize);
    let (from, to) = if plain {
        (line.from as usize, line.to as usize)
    } else if declare {
        args.next(Mode::Token)?;
        if !args.space() {
            return None;
        }
        let (from, to) = args.peek(Mode::Argument)?;
        let name = Span::new(from, to);
        if !valid_name(reader.bytes(name)) || reader.scopes.contains(reader.bytes(name)) {
            return None;
        }
        reader.scopes.declare(reader.bytes(name));
        if value.is_empty() {
            return Some(Statement::Local { name, value: None });
        }
        (from, to)
    } else {
        args.peek(Mode::Argument)?
    };
    let name = Span::new(from, to);
    let name_bytes = reader.bytes(name);
    if name_bytes.last() == Some(&b']') || !writable(reader, name_bytes) {
        return None;
    }
    let local = reader.scopes.contains(name_bytes);
    let value = reader.expression(value)?;
    Some(if declare { Statement::Local { name, value: Some(value) } } else { Statement::Assign { target: name, value, local } })
}

fn condition(reader: &mut Reader, text: Span, prefix: usize) -> Option<expr::Expr> {
    let bytes = reader.bytes(text);
    let skip = bytes[prefix..].iter().take_while(|b| is_blank(**b)).count();
    let span = Span::new(text.from as usize + prefix + skip, text.to as usize);
    reader.expression(span)
}

/// `if`, `elif`, `else if`, `else` and `endif` (CL `ParseCommandListFlowControl`).
pub(super) fn flow(reader: &mut Reader, builder: &mut FlowBuilder, index: u32, text: Span) -> Option<Statement> {
    let bytes = reader.bytes(text);
    if starts(bytes, "if ") {
        let condition = condition(reader, text, 3)?;
        reader.scopes.open();
        builder.open(index);
        return Some(Statement::If(condition));
    }
    let prefix = if starts(bytes, "elif ") {
        Some(5)
    } else if starts(bytes, "else if ") {
        Some(8)
    } else {
        None
    };
    if let Some(prefix) = prefix {
        let condition = condition(reader, text, prefix)?;
        reader.scopes.clear_innermost();
        builder.elseif(index);
        return Some(Statement::ElseIf(condition));
    }
    if is(bytes, "else") {
        reader.scopes.clear_innermost();
        builder.otherwise(index);
        return Some(Statement::Else);
    }
    if is(bytes, "endif") && builder.close(index) {
        reader.scopes.close();
        return Some(Statement::EndIf);
    }
    None
}
