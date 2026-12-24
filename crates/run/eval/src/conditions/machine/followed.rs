// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{Machine, Path};

impl Machine<'_> {
    pub(super) fn followed(&mut self, at: usize, root: &Path) {
        let program = self.program;
        for &(_, after) in program.index.follows.iter().filter(|(part, _)| *part == at) {
            let mark = self.journal.len();
            self.call(after, root, 0);
            let mut written = self.undo(mark);
            written.clear();
            self.spare.push(written);
        }
    }
}
