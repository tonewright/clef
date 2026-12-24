// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::super::super::symbolic::Sym;
use super::Machine;

impl Machine<'_> {
    pub(super) fn assign(&mut self, slot: usize, value: Option<Sym>) {
        let before = std::mem::replace(&mut self.values[slot], value);
        self.journal.push((slot as u32, before));
        self.forks.wrote(slot);
    }

    /// Take back every write since `mark`, answering each slot written with what it held last.
    pub(super) fn undo(&mut self, mark: usize) -> Vec<(u32, Option<Sym>)> {
        self.stamp += 1;
        self.flags.undone(mark);
        let mut after = self.spare.pop().unwrap_or_default();
        for &(slot, _) in &self.journal[mark..] {
            if self.stamps[slot as usize] != self.stamp {
                self.stamps[slot as usize] = self.stamp;
                after.push((slot, self.values[slot as usize].clone()));
            }
        }
        while self.journal.len() > mark {
            let (slot, before) = self.journal.pop().expect("a write to take back");
            self.values[slot as usize] = before;
            self.forks.wrote(slot as usize);
        }
        after
    }
}
