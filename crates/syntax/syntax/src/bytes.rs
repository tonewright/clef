// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A line's bytes split as the loader splits them, for a reader that needs more than the document keeps.

use crate::Span;

/// A line split at its first `=`: the key, right-trimmed, and the value, left-trimmed.
pub fn entry(source: &[u8], text: Span) -> Option<(Span, Span)> {
    crate::document::split(source, text)
}

// Enough to meet a letter: in UTF-16 one has a NUL beside it, and no ini opens on so many bytes without one.
const OPENING: usize = 512;

// A NUL is in no 8-bit encoding an ini is written in, so one says UTF-16, with or without a byte-order mark.
pub(crate) fn is_wide(source: &[u8]) -> bool {
    matches!(source.first_chunk::<2>(), Some([0xFF, 0xFE] | [0xFE, 0xFF])) || source.iter().take(OPENING).any(|b| *b == 0)
}
