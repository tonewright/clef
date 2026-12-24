// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_expr::Stage;

use crate::document::Document;

const KEYS: [&str; 4] = ["filename", "include", "include_recursive", "user_config"];

/// What `document` names by a path, each with its key (`filename`, `include`, `include_recursive` or
/// `user_config`), as its sections spell it, unquoted.
pub fn paths(document: &Document) -> Vec<(&'static str, String)> {
    under(document, &KEYS)
}

/// The files `document`'s custom shaders name their stages by, spelled as [`paths`] spells them.
pub fn shaders(document: &Document) -> Vec<String> {
    let named = under(document, &Stage::EVERY.map(Stage::key)).into_iter().map(|(_, path)| path);
    named.filter(|path| !path.eq_ignore_ascii_case("null")).collect()
}

fn under(document: &Document, keys: &[&'static str]) -> Vec<(&'static str, String)> {
    let sections = 0..document.sections().len() as u32;
    let spans = sections.flat_map(|section| keys.iter().flat_map(move |&key| document.settings(section, key).map(move |span| (key, span))));
    spans.map(|(key, span)| (key, String::from_utf8_lossy(document.text(span)).trim().trim_matches('"').to_string())).collect()
}
