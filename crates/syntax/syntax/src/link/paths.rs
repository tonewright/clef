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
