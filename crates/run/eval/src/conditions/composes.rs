// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The passes of a mod's own that compose textures of its own (`xxmi_program::Composed`), each as it last drew at each
//! state.

use xxmi_composing::Last;

use super::{Conditions, Run};

#[derive(Debug, Default, Clone)]
pub(super) struct Composes {
    pub(super) last: Vec<Last>,
    pub(super) guarded: Vec<(Option<usize>, String)>,
}

impl Conditions {
    /// Each pass drawing one texture a register wears that no draw at rest is read as drawing, by its section, lowercased,
    /// and the program it lies in, where not this one's: a guard runs it once and its texture stands, or a list of
    /// another ini holds it.
    pub fn guarded(&self) -> &[(Option<usize>, String)] {
        &self.composes.guarded
    }

    /// Whether some state last drew one of `draws`, as [`Self::composed`] is asked by.
    pub fn composes(&self, away: Option<usize>, draws: &[usize]) -> bool {
        self.composes.last.iter().any(|one| one.program == away && draws.contains(&one.draw))
    }

    /// Every way the draws `draws` of a pass composing textures last drew, by the draw's statement, those no state last drew left out:
    /// a pass of this ini's program, or of the program at `away` in a list this ini's sections reach.
    pub fn composed(&self, away: Option<usize>, draws: &[usize]) -> Vec<(usize, Vec<Run<'_>>)> {
        let of = |&draw: &usize| {
            let mut runs = Vec::new();
            let last = self.composes.last.iter().filter(|one| (one.program, one.draw) == (away, draw));
            self.ways(last.map(|one| &one.shot), &mut runs);
            (draw, runs)
        };
        draws.iter().map(of).filter(|(_, runs)| !runs.is_empty()).collect()
    }
}
