// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The branch of a list a line stands in.

#[derive(Default)]
pub(super) struct Arms {
    open: Vec<u32>,
    made: u32,
}

impl Arms {
    pub(super) fn step(&mut self, line: &str) {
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

    pub(super) fn here(&self) -> Vec<u32> {
        self.open.clone()
    }
}
