// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::variables::writable;
use super::{is, starts, Hands, Reader, Statement};
use xxmi_expr::args::{Args, Mode};
use xxmi_expr::number::wcstof;
use xxmi_expr::scan::target_end;
use xxmi_expr::names::Referent;
use xxmi_expr::target::{self, Evaluation, Target, Type};
use crate::Span;

const OPTIONS: [(&str, u16); 11] = [
    ("copy", COPY),
    ("ref", REFERENCE),
    ("reference", REFERENCE),
    ("copy_desc", DESCRIPTION),
    ("copy_description", DESCRIPTION),
    ("unless_null", UNLESS_NULL),
    ("mono", MONO),
    ("set_viewport", SET_VIEWPORT),
    ("no_view_cache", NO_VIEW_CACHE),
    ("raw", RAW),
    ("resolve_msaa", RESOLVE_MSAA),
];

// The bits of the loader's `ResourceCopyOptions`.
const COPY: u16 = 1 << 0;
const REFERENCE: u16 = 1 << 1;
/// The option bit of a copy that is left out where its source holds nothing.
pub const UNLESS_NULL: u16 = 1 << 2;
const RESOLVE_MSAA: u16 = 1 << 3;
const MONO: u16 = 1 << 5;
const DESCRIPTION: u16 = 1 << 7;
const SET_VIEWPORT: u16 = 1 << 8;
const NO_VIEW_CACHE: u16 = 1 << 9;
const RAW: u16 = 1 << 10;

// `copy_description`, the longest option: a longer word is none of them.
const LONGEST: usize = 16;

// The loader's own bound on a semantic's name (LOADER §6.5, `parse_layout_operation`).
const SEMANTIC: usize = 256;

/// What a copy line with these option bits hands its destination.
pub fn hands(options: u16) -> Hands {
    match options {
        _ if options & COPY != 0 => Hands::Copy,
        _ if options & REFERENCE != 0 => Hands::Reference,
        _ if options & DESCRIPTION != 0 => Hands::Description,
        _ => Hands::Unstated,
    }
}

/// A whole option word (`lookup_enum_val` without a length).
fn option(word: &[u8]) -> Option<u16> {
    let mut buffer = [0u8; LONGEST];
    let lower = buffer.get_mut(..word.len())?;
    lower.copy_from_slice(word);
    lower.make_ascii_lowercase();
    match &*lower {
        b"copy" => Some(COPY),
        b"ref" | b"reference" => Some(REFERENCE),
        b"copy_desc" | b"copy_description" => Some(DESCRIPTION),
        b"unless_null" => Some(UNLESS_NULL),
        b"mono" => Some(MONO),
        b"set_viewport" => Some(SET_VIEWPORT),
        b"no_view_cache" => Some(NO_VIEW_CACHE),
        b"raw" => Some(RAW),
        b"resolve_msaa" => Some(RESOLVE_MSAA),
        _ => None,
    }
}

/// An option word as a prefix of a name, the first in table order (`lookup_enum_val` with a length).
fn option_prefix(word: &[u8]) -> Option<u16> {
    OPTIONS.iter().find(|(o, _)| starts(o.as_bytes(), std::str::from_utf8(word).unwrap_or("\u{0}"))).map(|(_, bit)| *bit)
}

fn words(bytes: &[u8]) -> impl Iterator<Item = (usize, &[u8])> {
    let mut at = 0;
    std::iter::from_fn(move || {
        while at < bytes.len() && bytes[at] == b' ' {
            at += 1;
        }
        if at >= bytes.len() {
            return None;
        }
        let start = at;
        while at < bytes.len() && bytes[at] != b' ' {
            at += 1;
        }
        Some((start, &bytes[start..at]))
    })
}

/// `x`, `y1`, `w12 = expression` (CL `ParseCommandListIniParamOverride`).
pub(super) fn ini_param(reader: &mut Reader, key: Span, value: Span) -> Option<Statement> {
    if !target::ini_param(reader.bytes(key)) {
        return None;
    }
    let value = reader.expression(value)?;
    Some(Statement::IniParam { param: key, value })
}

/// `destination = [options] source` (CL `ParseCommandListResourceCopyTargetDirective`).
pub(super) fn resource_copy(reader: &mut Reader, key: Span, value: Span) -> Option<Statement> {
    let mut destination = Target::new();
    let parsed = reader.parse_ranged(&mut destination, key, false);
    if !parsed && destination.evaluation() != Evaluation::Variable {
        return None;
    }
    match destination.evaluation() {
        evaluation if evaluation.is_layout() => return layout(reader, &destination, key, value),
        Evaluation::Variable => return pool_assign(reader, &destination, key, value),
        Evaluation::PoolFullRangeVariable if !reader.bytes(value).eq_ignore_ascii_case(b"null") => return pool_assign(reader, &destination, key, value),
        _ => {}
    }
    let (source, span, options) = source(reader, value)?;
    if destination.kind() == Type::Filtered {
        let source = match source.kind() {
            Type::CustomResource if source.evaluation() == Evaluation::Resource => Some(span),
            Type::Empty => None,
            _ => return None,
        };
        return Some(Statement::Picture { filter: destination.argument()?, source, options });
    }
    if destination.kind() == Type::Filter || source.kind() == Type::Filter {
        return None;
    }
    let copy = Statement::Copy { destination: key, source: span, options };
    if destination.evaluation() == Evaluation::SlotRange || source.evaluation() == Evaluation::SlotRange {
        return slot_range(&destination, &source).then_some(copy);
    }
    if destination.evaluation() == Evaluation::PoolRange || source.evaluation() == Evaluation::PoolRange {
        return (destination.evaluation() == Evaluation::PoolRange && source.evaluation() == Evaluation::PoolRange).then_some(copy);
    }
    match source.kind() {
        Type::Variable => None,
        Type::Pool if destination.kind() != Type::Pool || options & COPY != 0 => None,
        _ => Some(copy),
    }
}

fn slot_range(destination: &Target, source: &Target) -> bool {
    if destination.evaluation() != Evaluation::SlotRange {
        return destination.kind() == Type::Pool && destination.evaluation() == Evaluation::PoolRange;
    }
    match source.kind() {
        Type::Pool => source.evaluation() == Evaluation::PoolRange,
        Type::CustomResource => source.evaluation() == Evaluation::Resource,
        Type::Empty => true,
        _ => false,
    }
}

/// `$PoolFoo[i] = expression`: the pool must exist even where its index did not parse (CL `parse_pool_variable_operation`).
fn pool_assign(reader: &mut Reader, destination: &Target, key: Span, value: Span) -> Option<Statement> {
    if !destination.is_pool() || value.is_empty() {
        return None;
    }
    let value = reader.expression(value)?;
    Some(Statement::PoolAssign { destination: key, value })
}

/// `vbN->ElementFormat(NAME, i) = FORMAT` and `->ElementOffset(NAME, i) = offset` (CL `parse_layout_operation`).
fn layout(reader: &Reader, destination: &Target, key: Span, value: Span) -> Option<Statement> {
    let (Type::VertexBuffer, Some(semantic), Some(index)) = (destination.kind(), destination.semantic(), destination.argument()) else {
        return None;
    };
    let named = reader.bytes(key);
    let from = 2 + usize::from(matches!(named.first(), Some(b'$' | b'@' | b'#')));
    let slot = xxmi_expr::slot::slot_number(named.get(from..named.iter().position(|&b| b == b'-')?)?)?;
    let v = reader.bytes(value);
    let offset = destination.evaluation() == Evaluation::LayoutOffset;
    let valid_value = if offset { wcstof(v).is_some_and(|(len, _)| len == v.len()) } else { xxmi_expr::dxgi_format(v).is_some() };
    let name = reader.bytes(semantic);
    let valid_name = name.len() <= SEMANTIC && name.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_');
    (valid_value && valid_name).then_some(Statement::Layout { destination: key, slot, semantic, index, offset, value })
}

/// The source and options of a copy, through one target that keeps its mode between tokens
/// (CL `parse_resource_copy_target_source`).
pub(super) fn source(reader: &mut Reader, value: Span) -> Option<(Target, Span, u16)> {
    let bytes = reader.bytes(value);
    let mut args = Args::new(bytes, value.from as usize);
    let mut options = 0u16;
    let mut target = Target::new();
    let mut found = None;
    while let Some((from, to)) = args.peek(Mode::Token) {
        let token = Span::new(from, to);
        if let Some(bit) = option(reader.bytes(token)) {
            options |= bit;
            args.advance(to);
            continue;
        }
        if found.is_none() && reader.parse_ranged(&mut target, token, true) {
            found = Some(token);
            args.advance(to);
            continue;
        }
        args.advance(to);
        if !args.finished() && !args.space() {
            return None;
        }
    }
    found.map(|source| (target, source, options))
}

/// `store = $variable, target, expression` (CL `ParseStoreCommand`).
pub(super) fn store(reader: &mut Reader, value: Span) -> Option<Statement> {
    let mut args = Args::new(reader.bytes(value), value.from as usize);
    let (from, to) = args.peek(Mode::Token)?;
    let variable = Span::new(from, to);
    let named = reader.bytes(variable);
    let stored = match named.ends_with(b"]") && starts(named, "$pool") {
        true => reader.is_target(variable, true),
        false => writable(reader, named),
    };
    if !stored {
        return None;
    }
    args.advance(to);
    if !args.comma() {
        return None;
    }
    let (from, to) = args.peek(Mode::Token)?;
    let target = Span::new(from, to);
    let bytes = reader.bytes(target);
    let prefixed = matches!(bytes.first(), Some(b'$' | b'@' | b'#'));
    match target_end(bytes, prefixed as usize) {
        None => return Some(Statement::Crash),
        Some(end) if end != bytes.len() => return None,
        Some(_) => {}
    }
    if !reader.is_target(target, true) {
        return None;
    }
    args.advance(to);
    if !args.comma() {
        return None;
    }
    let (from, to) = args.peek(Mode::Argument)?;
    let offset = reader.expression(Span::new(from, to))?;
    args.advance(to);
    args.finished().then_some(Statement::Store { variable, target, offset })
}

fn hexadecimal_whole(token: &[u8]) -> bool {
    if !starts(token, "0x") {
        return false;
    }
    let mut rest = &token[2..];
    if matches!(rest.first(), Some(b'+' | b'-')) {
        rest = &rest[1..];
    }
    if starts(rest, "0x") {
        rest = &rest[2..];
    }
    !rest.is_empty() && rest.iter().all(u8::is_ascii_hexdigit)
}

/// `clear = target [values] [int] [depth] [stencil]`, split at single spaces (CL `ParseClearView`).
pub(super) fn clear(reader: &mut Reader, value: Span) -> Option<Statement> {
    let bytes = reader.bytes(value);
    let mut target = None;
    let mut values = [0.0; 4];
    let mut numbers = 0;
    let mut start = 0;
    while start < bytes.len() {
        let end = bytes[start..].iter().position(|&b| b == b' ').map_or(bytes.len(), |p| start + p);
        let span = Span::new(value.from as usize + start, value.from as usize + end);
        let token = &bytes[start..end];
        start = end + 1;
        if target.is_none() && reader.is_target(span, true) {
            target = Some(span);
            continue;
        }
        let number = match hexadecimal_whole(token) {
            true => Some(f32::from_bits(hexadecimal(token))),
            false => wcstof(token).filter(|&(len, _)| len == token.len()).map(|(_, value)| value),
        };
        if let Some(value) = number.filter(|_| numbers < 4) {
            values[numbers] = value;
            numbers += 1;
            continue;
        }
        if is(token, "int") || is(token, "depth") || is(token, "stencil") {
            continue;
        }
        return None;
    }
    target.map(|target| Statement::Clear { target, values, count: numbers as u8 })
}

fn hexadecimal(token: &[u8]) -> u32 {
    let rest = &token[2..];
    let negative = rest.first() == Some(&b'-');
    let rest = rest.strip_prefix(b"+").or_else(|| rest.strip_prefix(b"-")).unwrap_or(rest);
    let rest = if starts(rest, "0x") { &rest[2..] } else { rest };
    let bits = rest.iter().fold(0u32, |bits, &digit| (bits << 4) | char::from(digit).to_digit(16).unwrap_or(0));
    if negative { bits.wrapping_neg() } else { bits }
}

/// `dump = [options] target`, the target being the word that parses as one.
pub(super) fn dump(reader: &mut Reader, value: Span) -> Option<Statement> {
    let bytes = reader.bytes(value);
    let mut spans = words(bytes).map(|(start, word)| Span::new(value.from as usize + start, value.from as usize + start + word.len()));
    let (span, checked) = spans.find_map(|span| checked(reader, span).map(|checked| (span, checked)))?;
    checked.then_some(Statement::Dump { target: span })
}

pub(super) fn check(reader: &mut Reader, value: Span) -> Option<Statement> {
    checked(reader, value)?.then_some(Statement::CheckTextureOverride { target: value })
}

fn checked(reader: &mut Reader, span: Span) -> Option<bool> {
    let mut target = Target::new();
    reader.parse_ranged(&mut target, span, true).then_some(target.kind() != Type::Pool || target.evaluation() == Evaluation::PoolRange)
}

pub(super) fn copy_filter(reader: &mut Reader, key: Span, value: Span) -> Option<Statement> {
    let source = match starts(reader.bytes(value), "null") {
        true => None,
        false => {
            let (start, _) = words(reader.bytes(value)).find(|(_, word)| option_prefix(word).is_none())?;
            let rest = Span::new(value.from as usize + start, value.to as usize);
            if !reader.names.section(Referent::Filter, reader.bytes(rest)) {
                return None;
            }
            Some(rest)
        }
    };
    reader.names.section(Referent::Filter, reader.bytes(key)).then_some(Statement::CopyFilter { destination: key, source })
}

/// `CommandListFoo = [ref] CommandListBar | null` (CL `ParseCopyCommandListCommand`).
pub(super) fn copy_command_list(reader: &mut Reader, key: Span, value: Span) -> Option<Statement> {
    let bytes = reader.bytes(value);
    let source = if starts(bytes, "null") {
        None
    } else {
        let (start, _) = words(bytes).find(|(_, word)| option_prefix(word).is_none())?;
        let rest = Span::new(value.from as usize + start, value.to as usize);
        if starts(reader.bytes(rest), "commandlist") {
            if !reader.names.section(Referent::CommandList, reader.bytes(rest)) {
                return None;
            }
            Some(rest)
        } else {
            None
        }
    };
    reader
        .names
        .section(Referent::CommandList, reader.bytes(key))
        .then_some(Statement::CopyCommandList { destination: key, source })
}
