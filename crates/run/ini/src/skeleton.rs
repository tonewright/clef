// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether an ini names another's merged skeleton.

const NAME: &[u8] = b"\\mergedskeleton";

pub(crate) fn reaches_another_namespace_s(source: &str) -> bool {
    let word = |c: &u8| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'\\';
    source.lines().filter(|line| !line.trim_start().starts_with(';')).any(|line| {
        let bytes = line.as_bytes();
        line.match_indices('\\').any(|(at, _)| bytes.get(at..at + NAME.len()).is_some_and(|w| w.eq_ignore_ascii_case(NAME)) && !bytes.get(at + NAME.len()).is_some_and(word))
    })
}

#[cfg(test)]
mod tests;
