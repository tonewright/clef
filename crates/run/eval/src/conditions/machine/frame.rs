// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! One frame of the loader: every section it enters, one the game may not draw leaving what it writes unknown.

use super::super::super::symbolic::unknown;
use super::{Machine, Path};

impl<'a> Machine<'a> {
    pub(super) fn frame(&mut self, sections: &[(usize, bool)]) {
        self.presents_away();
        sections.iter().for_each(|&(at, certain)| self.section(at, certain));
    }

    pub(super) fn section(&mut self, at: usize, certain: bool) {
        let root = Path::root();
        self.row = self.program.index.entries[at].unwrap_or(0);
        self.parted = self.program.sections[at].range().is_some();
        self.atom_set = crate::set_of(self.program, at, self.atom_sets.len());
        self.enter();
        self.forget_watched();
        self.watching.window.end();
        self.entered(at, &root);
        self.followed(at, &root);
        self.flags.end(&mut self.values);
        if certain {
            return;
        }
        let mut written = self.undo(0);
        for (slot, after) in written.drain(..) {
            // A resource is written by whichever of these the game does draw, and keeps what it was given: a
            // callback on a compute pass is exactly such a section, and it is what fills a shape-keyed buffer.
            if self.binding(slot as usize).is_some() {
                self.values[slot as usize] = after;
                continue;
            }
            let before = self.values[slot as usize].clone();
            let kept = self.copies[slot as usize] || self.resolved(slot, &before) == self.resolved(slot, &after);
            self.values[slot as usize] = if kept { before } else { Some(unknown()) };
        }
        self.spare.push(written);
    }

    pub(super) fn enter(&mut self) {
        for &slot in &self.engine.all {
            self.values[slot] = None;
        }
        self.forks.clear();
        self.journal.clear();
        self.flags.begin();
        self.left.begin();
        self.picture_entered();
    }
}
