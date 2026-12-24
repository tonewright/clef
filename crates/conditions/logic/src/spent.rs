// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Work counted as it is done.

use std::cell::Cell;

use crate::give_up;

/// The most statements run or read at once before a mod is given up: many times what a real mod's come to.
pub const STATEMENTS: usize = 1 << 25;

// What running a statement costs beside looking at one test of a value.
const STATEMENT: usize = 64;

/// What one run has done, by its statements and the size of what they hold: past [`STATEMENTS`] it is given up whole.
#[derive(Debug, Clone, Default)]
pub struct Spent(Cell<usize>);

impl Spent {
    /// One more statement.
    pub fn statement(&self) {
        self.took(STATEMENT);
    }

    /// Something of `size` looked at or made.
    pub fn took(&self, size: usize) {
        self.0.set(self.0.get().saturating_add(size));
        if self.0.get() > STATEMENTS * STATEMENT {
            give_up();
        }
    }
}
