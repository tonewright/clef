// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The colour space a `[Resource*]` section's `color_space` reads its file in.

use dxgi_family::ColourSpace;
use xxmi_syntax::{Fate, SectionKind};

/// The file of each `[Resource*]` section the loader keeps, with the space its `color_space` names where it is a word
/// the host knows.
pub fn read(document: &xxmi_syntax::Document) -> Vec<(String, Option<ColourSpace>)> {
    let kept = document.sections().iter().enumerate().filter(|(_, s)| s.fate == Fate::Kept && s.kind == SectionKind::Resource);
    kept.filter_map(|(at, _)| {
        let declared = xxmi_program::Resource::declared(document, at as u32);
        Some((declared.file?, declared.color_space.as_deref().and_then(ColourSpace::of_word)))
    })
    .collect()
}

#[cfg(test)]
mod tests;
