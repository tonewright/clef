// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::variables::valid_name;
use super::{read_parts, starts, Part, Reader, Refusal, Statement};
use crate::{Document, Fate, SectionKind};
use xxmi_expr::names::Optimistic;
use xxmi_expr::number::wcstof;
use xxmi_expr::value::{is_static, Load};
use xxmi_expr::{self as expr, Context, Nodes};
use crate::Span;

const FLAGS: [&str; 3] = ["global", "persist", "locked"];

fn initialiser(reader: &mut Reader, value: Span) -> bool {
    let bytes = reader.bytes(value);
    if wcstof(bytes).is_some_and(|(len, _)| len == bytes.len()) {
        return true;
    }
    let mut nodes = Nodes::default();
    let context = Context { source: reader.source, names: reader.names, locals: None };
    expr::parse(&context, value, &mut nodes).is_ok_and(|root| is_static(&nodes, reader.source, root, Load::Initialiser))
}

/// A `[Constants]` line in the first pass: a global declaration, or `None` to leave it to the command list
/// (IH `ParseConstantsSection`). Its leading words match as prefixes of `global`, `persist` and `locked`.
pub(super) fn declaration(reader: &mut Reader, key: Span, value: Span, text: Span) -> Option<Statement> {
    let named = if key.is_empty() { text } else { key };
    let bytes = reader.bytes(named);
    let mut flags = [false; 3];
    let mut name = None;
    let mut at = 0;
    while at < bytes.len() {
        while at < bytes.len() && bytes[at] == b' ' {
            at += 1;
        }
        let start = at;
        while at < bytes.len() && bytes[at] != b' ' {
            at += 1;
        }
        let word = std::str::from_utf8(&bytes[start..at]).unwrap_or("\u{0}");
        if at < bytes.len() {
            at += 1;
        }
        match FLAGS.iter().position(|flag| !word.is_empty() && starts(flag.as_bytes(), word)) {
            Some(flag) => flags[flag] = true,
            None => {
                name = Some(start);
                break;
            }
        }
    }
    let [global, persist, locked] = flags;
    if !global {
        return None;
    }
    let Some(start) = name else {
        return Some(Statement::Crash);
    };
    let name = Span::new(named.from as usize + start, named.to as usize);
    if !valid_name(reader.bytes(name)) {
        return Some(Statement::RefusedGlobal(Refusal::Name));
    }
    if !key.is_empty() && !initialiser(reader, value) {
        return Some(Statement::RefusedGlobal(Refusal::Initialiser));
    }
    let value = (!key.is_empty()).then_some(value);
    Some(Statement::Global { name, value, persist, locked })
}

/// Every global the loader declares in a file's `[Constants]`, in file order, the first declaration of a name alone:
/// its name with the `$`, its initialiser, and whether it is `persist`.
pub fn declarations(document: &Document) -> Vec<(Span, Option<Span>, bool)> {
    let sections = document.sections();
    let (mut out, mut had) = (Vec::new(), std::collections::BTreeSet::new());
    for (at, section) in sections.iter().enumerate() {
        if section.kind != SectionKind::Constants || section.fate != Fate::Kept {
            continue;
        }
        let at = at as u32;
        let parts: Vec<Part> = std::iter::once(at)
            .chain((0..sections.len() as u32).filter(|&other| sections[other as usize].fate == (Fate::Merged { into: at })))
            .map(|section| Part { document, section, names: &Optimistic })
            .collect();
        for line in read_parts(&parts).lines {
            if let Statement::Global { name, value, persist, .. } = line.statement {
                if had.insert(document.text(name).to_ascii_lowercase()) {
                    out.push((name, value, persist));
                }
            }
        }
    }
    out
}
