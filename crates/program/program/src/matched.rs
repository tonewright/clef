// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a section is matched by, as the program spells it: its `hash`, `shader_model` and `match_` settings, and a
//! shader regex's pattern.

use std::fmt::Write as _;

use xxmi_syntax::statement::{self, Statement};
use xxmi_syntax::{Document, Kind, SectionKind, Span};

pub(crate) fn matched(source: &str, document: &Document, at: u32, list: &statement::List) -> String {
    let text = |span: Span| source[span.from as usize..span.to as usize].trim();
    let wanted = |key: &str| key.eq_ignore_ascii_case("hash") || key.eq_ignore_ascii_case("shader_model") || key.as_bytes().get(..6).is_some_and(|head| head.eq_ignore_ascii_case(b"match_"));
    let mut keys: Vec<String> = list
        .lines
        .iter()
        .filter_map(|line| match line.statement {
            Statement::Setting { key, .. } => Some(text(key)),
            _ => None,
        })
        .filter(|key| wanted(key))
        .map(str::to_ascii_lowercase)
        .collect();
    keys.sort();
    keys.dedup();
    let texture = document.sections()[at as usize].kind == SectionKind::TextureOverride;
    let mut out = String::new();
    for key in &keys {
        let Some(value) = document.value(at, key).map(str::to_ascii_lowercase) else { continue };
        let kept = out.len();
        out.push_str(if kept == 0 { "" } else { ";" });
        out.push_str(key);
        out.push('=');
        let stated = match key.as_str() {
            "hash" if texture => xxmi_syntax::value::texture_hash(&value).map(|hash| write!(out, "{hash:08x}")),
            "hash" => xxmi_syntax::value::hash(&value).map(|hash| write!(out, "{hash:016x}")),
            _ => {
                out.push_str(&value);
                Some(Ok(()))
            }
        };
        if stated.is_none() {
            out.truncate(kept);
        }
    }
    out
}

pub(crate) fn pattern(document: &Document, name: &str) -> Option<String> {
    let wanted = format!("{name}.pattern");
    let lines: Vec<String> = document
        .sections()
        .iter()
        .filter(|section| document.text(section.name).eq_ignore_ascii_case(wanted.as_bytes()))
        .flat_map(|section| &document.lines()[section.header as usize + 1..section.end as usize])
        .filter(|line| !matches!(line.kind, Kind::Comment | Kind::Blank))
        .map(|line| String::from_utf8_lossy(document.text(line.text)).trim().to_string())
        .collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}
