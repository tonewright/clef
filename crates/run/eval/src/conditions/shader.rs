// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

/// A custom shader that draws, as the draws reached under it are drawn: the ini it is in, by its place among the
/// programs run together, its section, lowercased, and what its lines set.
#[derive(Debug, Clone, PartialEq)]
pub struct Shader {
    pub program: usize,
    pub section: String,
    pub settings: Vec<(String, String)>,
}

impl Shader {
    /// Whether its last `cull` turns culling off, drawing both sides; `None` where it says nothing of culling.
    pub fn sides(&self) -> Option<bool> {
        self.settings.iter().rev().find(|(key, _)| key.eq_ignore_ascii_case("cull")).map(|(_, value)| value.trim().eq_ignore_ascii_case("none"))
    }

    /// Whether it draws in a file of its own for the vertex or the pixel stage.
    pub fn files(&self) -> bool {
        let last = |stage: &str| self.settings.iter().rev().find(|(key, _)| key.eq_ignore_ascii_case(stage));
        ["vs", "ps"].into_iter().filter_map(last).any(|(_, value)| !value.trim().eq_ignore_ascii_case("null"))
    }
}

/// Whether the innermost of a draw's custom shaders that says anything of culling turns it off.
pub fn both_sides(shaders: &[&Shader]) -> bool {
    shaders.iter().rev().find_map(|s| s.sides()).unwrap_or(false)
}
