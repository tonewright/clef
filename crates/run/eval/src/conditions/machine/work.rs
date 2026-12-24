// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a run has done, how deep it stands, and the section its conditions are given up in.

use std::collections::BTreeSet;

use xxmi_logic::{give_up, Spent};
use xxmi_program::NESTED;

use super::Machine;

#[derive(Default)]
pub(super) struct Work {
    pub(super) spent: Spent,
    levels: usize,
    section: Option<usize>,
    pub(super) wide: BTreeSet<String>,
}

impl Work {
    pub(super) fn down(&mut self) {
        self.levels += 1;
        if self.levels > NESTED {
            give_up();
        }
    }

    pub(super) fn up(&mut self) {
        self.levels -= 1;
    }
}

impl Machine<'_> {
    /// Goes on in `section`, what was given up since the last told of the one it stood in, which this answers.
    pub(super) fn stands_in(&mut self, section: Option<usize>) -> Option<usize> {
        if self.memo.gave_up() {
            self.work.wide.extend(self.work.section.map(|at| self.program.sections[at].name.clone()));
        }
        std::mem::replace(&mut self.work.section, section)
    }
}
