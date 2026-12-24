// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The registers the game binds again on entering an override, and the ones a shot of each kind can keep.

pub(super) struct Engine {
    pub(super) all: Vec<usize>,
    pub(super) drawn: Vec<usize>,
    pub(super) state: Vec<usize>,
    at: Vec<bool>,
}

impl Engine {
    pub(super) fn new(all: Vec<usize>, (total, slots, bindings): (usize, usize, usize), compute: &[bool]) -> Self {
        let computes = |slot: usize| compute.get(slot - slots).copied().unwrap_or(false);
        let drawn = all.iter().copied().filter(|&slot| !computes(slot)).collect();
        let state = all.iter().copied().filter(|&slot| computes(slot) && slot - slots < bindings).collect();
        let mut at = vec![false; total];
        all.iter().for_each(|&slot| at[slot] = true);
        Self { all, drawn, state, at }
    }

    pub(super) fn holds(&self, slot: usize) -> bool {
        self.at.get(slot).copied().unwrap_or(false)
    }
}
