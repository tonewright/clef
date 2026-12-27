// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a program's own tags ([`xxmi_tags`]) and conditions ask of the registers a draw binds.

use xxmi_facts::atoms::{register_of, unranged, Held};
use xxmi_facts::Range;
use xxmi_logic::expr::Value;

use super::Lowered;

impl Lowered {
    /// The one value every override matching the hash `marked` tags it with, where they all tag it alike.
    pub fn marked(&self, marked: u64) -> Option<Value> {
        self.tags.marked(marked)
    }

    /// The index ranges its sections match, each once, in the order the sections come.
    pub fn ranges(&self) -> Vec<Range> {
        let mut out: Vec<Range> = Vec::new();
        for range in self.sections.iter().filter_map(|s| s.range) {
            if !out.contains(&range) {
                out.push(range);
            }
        }
        out
    }

    /// The values its own sections tag shaders with, where a condition of it reads `ps`.
    pub fn shader_filters(&self) -> &[f64] {
        if self.shader_atom().is_some() { &self.tags.shaders } else { &[] }
    }

    /// The values its own sections tag shaders with that a condition compares `vs` with.
    pub fn vertex_filters(&self) -> Vec<f64> {
        self.tags.shaders.iter().copied().filter(|value| self.tags.tested().vertex.contains(value)).collect()
    }

    fn shader_atom(&self) -> Option<usize> {
        self.index.atoms.iter().position(|name| name.eq_ignore_ascii_case("ps"))
    }

    /// Whether a condition of it tests a pixel-stage register.
    pub fn reads_registers(&self) -> bool {
        self.index.atoms.iter().any(|name| unranged(name).is_some() || xxmi_facts::atoms::tests_look(name))
    }

    /// The pixel-stage constant buffer registers its conditions read, whose tags the sizes [`xxmi_facts::Facts`] holds settle.
    pub fn buffers_read(&self) -> Vec<u32> {
        self.registers_read(Held::Buffer)
    }

    /// The pixel-stage texture registers its conditions read, by tag or by format.
    pub fn textures_read(&self) -> Vec<u32> {
        self.registers_read(Held::Texture)
    }

    pub(crate) fn registers(&self) -> impl Iterator<Item = (Held, u32, bool)> + '_ {
        self.index.atoms.iter().filter_map(|name| register_of(name.split('@').next()?))
    }

    fn registers_read(&self, kind: Held) -> Vec<u32> {
        let mut read: Vec<u32> = self.registers().filter(|(held, ..)| *held == kind).map(|(_, at, _)| at).collect();
        read.sort_unstable();
        read.dedup();
        read
    }
}

/// Which of the sets of atoms' values a section reads, of `sets` sets: none entered first, then each of the program's
/// [`Lowered::ranges`].
pub fn set_of(program: &Lowered, at: usize, sets: usize) -> usize {
    let Some(range) = program.sections[at].range.filter(|_| sets > 1) else { return 0 };
    program.ranges().iter().position(|r| *r == range).map_or(0, |at| at + 1)
}
