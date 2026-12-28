// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_expr::Stage;

use crate::document::Document;

const KEYS: [&str; 4] = ["filename", "include", "include_recursive", "user_config"];

/// One path setting in a parsed document. The span includes any quotes.
pub struct Location {
    pub section: u32,
    pub key: &'static str,
    pub value: crate::Span,
    pub path: String,
}

/// Settings in [`paths`] order, then [`shaders`] order. Sort by span for source order.
/// Null shader stages name no file.
pub fn locations<'a>(document: &'a Document) -> impl Iterator<Item = Location> + 'a {
    under(document, KEYS).chain(stages(document))
}

/// What `document` names by a path, each with its key, as its sections spell it, unquoted.
pub fn paths(document: &Document) -> Vec<(&'static str, String)> {
    under(document, KEYS).map(|p| (p.key, p.path)).collect()
}

/// The files `document`'s custom shaders name their stages by, spelled as [`paths`] spells them.
pub fn shaders(document: &Document) -> Vec<String> {
    stages(document).map(|p| p.path).collect()
}

fn stages<'a>(document: &'a Document) -> impl Iterator<Item = Location> + 'a {
    under(document, Stage::EVERY.map(Stage::key)).filter(|p| !p.path.eq_ignore_ascii_case("null"))
}

fn under<'a, const N: usize>(document: &'a Document, keys: [&'static str; N]) -> impl Iterator<Item = Location> + 'a {
    (0..document.sections().len() as u32).flat_map(move |section| keys.into_iter().flat_map(move |key| {
        document.settings(section, key).map(move |value| Location {
            section, key, value, path: String::from_utf8_lossy(document.text(value)).trim().trim_matches('"').to_string(),
        })
    }))
}

#[test]
fn locations_keep_the_stage_and_span_beside_the_unquoted_path() {
    let doc = Document::parse(b"[CustomShaderX]\nps = \"a.hlsl\"\nvs = NULL\n[ResourceA]\nfilename = a.dds", crate::Origin::Included);
    let at = locations(&doc).collect::<Vec<_>>();
    assert_eq!(at.len(), 2);
    assert_eq!(paths(&doc), [("filename", at[0].path.clone())]);
    assert_eq!(shaders(&doc), [at[1].path.clone()]);
    assert_eq!((at[1].section, at[1].key, at[1].path.as_str()), (0, "ps", "a.hlsl"));
    assert_eq!(doc.text(at[1].value), b"\"a.hlsl\"");
}

/// `file`, named from the folder `there`, as an ini in the folder `here` names it: no `..` past a folder it goes into.
pub fn moved(there: &str, here: &str, file: &str) -> String {
    if there.eq_ignore_ascii_case(here) {
        return file.to_string();
    }
    let split = |path: &str| path.split(['\\', '/']).filter(|part| !part.is_empty() && *part != ".").map(str::to_string).collect::<Vec<_>>();
    let (there, here) = (split(there), split(here));
    let common = there.iter().zip(&here).take_while(|(a, b)| a.eq_ignore_ascii_case(b)).count();
    let mut out: Vec<String> = vec![String::from(".."); here.len() - common];
    for part in there[common..].iter().cloned().chain(split(file)) {
        match out.last() {
            Some(last) if part == ".." && last != ".." => _ = out.pop(),
            _ => out.push(part),
        }
    }
    out.join("/")
}
