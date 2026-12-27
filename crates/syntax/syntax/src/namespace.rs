// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Namespaces as the loader keys names by them: a file's, and the one a `$\<namespace>\<name>` reads in.

use std::collections::BTreeSet;

use crate::document::{Document, Origin};
use xxmi_expr::scan::variable_end;

/// The key a file's names are stored under, `$\<key>\<name>`: its namespace lowercased, `None` where it is empty.
pub fn key(namespace: &str) -> Option<String> {
    (!namespace.is_empty()).then(|| namespace.to_ascii_lowercase())
}

/// The [`key`] of what `document` declares ([`Document::namespace`]); `None` where it declares none.
pub fn of_document(document: &Document) -> Option<String> {
    document.declared_namespace().and_then(|value| key(&String::from_utf8_lossy(value)))
}

/// [`of_document`] read off the preamble alone, for a caller with no use for the rest of `source`. A file a false
/// preamble `condition` stops loads no name, so its namespace answers nothing either way.
pub fn of_source(source: &[u8]) -> Option<String> {
    let header = crate::text::lines(source).find(|raw| raw.text.of(source).first() == Some(&b'['));
    let preamble = &source[..header.map_or(source.len(), |raw| raw.at.from as usize)];
    crate::text::find(b'=', preamble)?;
    of_document(&Document::parse(preamble, Origin::Included))
}

/// The namespace the loader stores an included file's names under, verbatim: the last one it `declared`, empty
/// included, else its `path`.
pub fn of_file<'a, T: ?Sized>(declared: Option<&'a T>, path: &'a T) -> &'a T {
    declared.unwrap_or(path)
}

/// The section a lowercased `resource\<namespace>\<name>` spelled in `namespace` declares, `resource<name>`; `None` for
/// any other name.
pub fn own_resource(namespace: Option<&str>, name: &str) -> Option<String> {
    let rest = namespace.and_then(|space| name.strip_prefix("resource\\")?.strip_prefix(space)?.strip_prefix('\\'))?;
    Some(format!("resource{rest}"))
}

/// The resource `name` spelled without the namespace it is registered in, as its own ini spells it.
pub fn unqualified(name: &str) -> String {
    match name.strip_prefix("resource\\").and_then(|rest| rest.rsplit_once('\\')) {
        Some((_, rest)) => format!("resource{rest}"),
        None => name.to_string(),
    }
}

/// Whether `namespace` is `own` or lies under it, as `modmanageragl\group_9` lies under `modmanageragl`.
pub fn within(namespace: &str, own: &str) -> bool {
    namespace.strip_prefix(own).is_some_and(|rest| rest.is_empty() || rest.starts_with('\\'))
}

/// `name` in `namespace` as a program spells it, `\<namespace>\<name>`, pushed onto `into`; an empty `name` leaves
/// the namespace's prefix, `\<namespace>\`.
pub fn qualify(into: &mut String, namespace: &str, name: &str) {
    into.reserve(namespace.len() + name.len() + 2);
    into.push('\\');
    into.push_str(namespace);
    into.push('\\');
    into.push_str(name);
}

/// [`qualify`] into a new string.
pub fn qualified(namespace: &str, name: &str) -> String {
    let mut out = String::new();
    qualify(&mut out, namespace, name);
    out
}

/// The namespace a variable reads in and its name there, split at the last `\`: `\ns\x` and `$\ns\x` are `("ns", "x")`;
/// `None` for a bare name.
pub fn of_variable(name: &str) -> Option<(&str, &str)> {
    name.strip_prefix('$').unwrap_or(name).strip_prefix('\\')?.rsplit_once('\\')
}

/// A name without the namespace it is spelled in, its part after the last `\`: `x` of `\ns\x`, `$\ns\x`, a class one
/// ini writes apart (`<ini path>\x`) and a section's `Resource\ns\x`; a bare name as it is.
pub fn bare(name: &str) -> &str {
    name.rsplit_once('\\').map_or(name, |(_, bare)| bare)
}

/// A variable's own word: its name without its namespace, its `$` and the `swapvar_` WWMI's exporter puts in front.
pub fn word(variable: &str) -> &str {
    let last = bare(variable).trim_start_matches('$');
    last.get(..8).filter(|head| head.eq_ignore_ascii_case("swapvar_")).map_or(last, |_| &last[8..])
}

/// Whether a variable reads in a namespace that is none of `own`: one another file declares.
pub fn foreign<'a>(name: &str, mut own: impl Iterator<Item = &'a str>) -> bool {
    of_variable(name).is_some_and(|(namespace, _)| !own.any(|mine| mine == namespace))
}

/// Every `$variable` `code` names, `$` and all, ended as the loader's expression lexer ends one.
pub fn variables(code: &str) -> impl Iterator<Item = &str> {
    let bytes = code.as_bytes();
    let mut from = 0;
    std::iter::from_fn(move || {
        let at = from + crate::text::find(b'$', &bytes[from..])?;
        let end = variable_end(bytes, at + 1);
        from = end.max(at + 1);
        Some(&code[at..end])
    })
}

/// The namespace and name of every `$\<namespace>\<name>` the lines of `source` read, as [`of_variable`] splits it.
/// Each line is read up to its first `;`, an approximation.
pub fn read_in(source: &str) -> impl Iterator<Item = (&str, &str)> {
    let (mut from, mut code, mut line_end) = (0, 0..0, 0);
    std::iter::from_fn(move || loop {
        let at = from + source[from..].find("$\\")?;
        if at >= line_end {
            let start = source[..at].rfind('\n').map_or(0, |n| n + 1);
            line_end = source[at..].find('\n').map_or(source.len(), |n| at + n);
            code = start..source[start..line_end].find(';').map_or(line_end, |n| start + n);
        }
        if at >= code.end {
            from = line_end;
            continue;
        }
        let end = code.start + variable_end(&source.as_bytes()[code.clone()], at - code.start + 1);
        from = end.max(at + 2);
        if let Some(read) = of_variable(&source[at..end]) {
            return Some(read);
        }
    })
}

/// Every namespace `document` runs a command list or a custom shader in, lowercased.
pub fn ran_in(document: &Document) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (_, key, value) in document.entries() {
        if crate::statement::run_phase(key.as_bytes()).is_none() {
            continue;
        }
        let value = value.trim().to_ascii_lowercase();
        let (kind, rest) = crate::SectionKind::split(&value);
        let Some(rest) = rest.strip_prefix('\\').filter(|_| kind.run().is_some()) else { continue };
        if let Some((ns, _)) = rest.rsplit_once('\\').filter(|(ns, _)| !ns.is_empty()) {
            out.insert(ns.to_string());
        }
    }
    out
}
