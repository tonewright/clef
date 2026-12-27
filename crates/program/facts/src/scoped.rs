// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The draw range a section is scoped to, and the draws it runs in.

use xxmi_syntax::Document;

use crate::Range;

/// The range the section names, by the first index and the index count it matches; none where it names neither.
pub fn range(source: &str, document: &Document, section: u32) -> Option<Range> {
    let number = |key: &str| document.setting(section, key).and_then(|span| source.get(span.from as usize..span.to as usize)).and_then(xxmi_syntax::value::draw_match);
    let found = (number("match_first_index"), number("match_index_count"));
    (found != (None, None)).then_some(found)
}

/// Whether a section scoped to one range runs at an entry of another: none at an entry naming no range, as the loader
/// matches the draw it intercepts.
pub fn admits(section: Option<Range>, entry: Option<Range>) -> bool {
    let Some((first, count)) = section else { return true };
    let Some((at, of)) = entry else { return false };
    first.is_none_or(|first| Some(first) == at) && count.is_none_or(|count| Some(count) == of)
}
