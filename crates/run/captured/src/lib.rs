// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the lists a mod's parts run capture of the game's bones, and which branch of a list binds it.

pub use xxmi_answer::bones::{Captured, Bound};

/// The registers the game binds a part's bones at.
pub const GAME_BONES: [&str; 2] = ["vs-cb4", "vs-cb3"];

/// The branches open at a line of a list read top to bottom, each numbered as it opens.
#[derive(Default)]
pub struct Arms {
    open: Vec<u32>,
    made: u32,
}

impl Arms {
    /// The list read on past `line`.
    pub fn step(&mut self, line: &str) {
        let word = line.split_whitespace().next().unwrap_or_default();
        let is = |what: &str| word.eq_ignore_ascii_case(what);
        if is("if") {
            self.made += 1;
            self.open.push(self.made);
        } else if is("elif") || is("else") {
            self.made += 1;
            if let Some(last) = self.open.last_mut() {
                *last = self.made;
            }
        } else if is("endif") {
            self.open.pop();
        }
    }

    /// The branches open now, outermost first.
    pub fn here(&self) -> Vec<u32> {
        self.open.clone()
    }
}
