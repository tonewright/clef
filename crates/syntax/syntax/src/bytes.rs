// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A line's bytes split as the loader splits them, for a reader that needs more than the document keeps.

use crate::Span;

/// A line split at its first `=`: the key, right-trimmed, and the value, left-trimmed.
pub fn entry(source: &[u8], text: Span) -> Option<(Span, Span)> {
    crate::document::split(source, text)
}

/// UTF-16 in either order, with or without a byte-order mark. A NUL cannot appear in any 8-bit text encoding an
/// ini is written in, so one in the first stretch of the file is conclusive.
pub fn is_wide(source: &[u8]) -> bool {
    matches!(source.first_chunk::<2>(), Some([0xFF, 0xFE] | [0xFE, 0xFF])) || source.iter().take(512).any(|b| *b == 0)
}
