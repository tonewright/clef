// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a file's `drawindexed` lines are: what a draw's ordinal indexes.

use crate::{bytes, statement::phased, Document, Line, Origin};

/// The line number of every `drawindexed` line of `source`, in order: what `DrawCall::ordinal` indexes. Empty for a
/// UTF-16 file, whose draws have no ordinal.
pub fn draw_line_numbers(source: &str) -> Vec<usize> {
    draw_lines(source, &Document::parse(source.as_bytes(), Origin::Included))
}

/// The line of `document` a draw on `line` was read from: itself, or the one a copy of its list was made from
/// ([`crate::repeats`]).
pub fn drawn_on(document: &Document, line: usize) -> usize {
    crate::repeats::origin(document, line as u32) as usize
}

/// As [`draw_line_numbers`], of the parsed `document` of `source`.
pub fn draw_lines(source: &str, document: &Document) -> Vec<usize> {
    if bytes::is_wide(source.as_bytes()) {
        return Vec::new();
    }
    let draws = |line: &Line| {
        matches!(line.text.of(source.as_bytes()).first(), Some(b'd' | b'D' | b'p' | b'P'))
            && bytes::entry(source.as_bytes(), line.text)
                .is_some_and(|(key, _)| phased(key.of(source.as_bytes())).1.eq_ignore_ascii_case(b"drawindexed"))
    };
    document.lines().iter().take(crate::repeats::end(document) as usize).enumerate().filter(|(_, line)| draws(line)).map(|(no, _)| no).collect()
}
