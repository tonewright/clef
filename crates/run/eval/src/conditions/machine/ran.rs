// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where each statement of the home ini ran, joined over every way to it.

use super::{Machine, Path};

impl Machine<'_> {
    pub(super) fn mark(&mut self, id: usize, path: &Path) {
        if self.pressing || self.checks.depth > 0 || !self.home() {
            return;
        }
        let at = self.row * self.program.index.statements + id;
        let here = path.when(&self.memo);
        self.work.spent.took(here.size());
        match self.took.ran.entry(at) {
            std::collections::hash_map::Entry::Occupied(mut had) => {
                if had.get() != here {
                    let joined = self.memo.or(had.get(), here);
                    *had.get_mut() = joined;
                }
            }
            std::collections::hash_map::Entry::Vacant(open) => {
                open.insert(here.clone());
            }
        }
    }
}
