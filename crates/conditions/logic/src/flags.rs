// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a draw's own tests leave in its variables until the draw ends: one of the numbers their arms gave in a flag,
//! the colour pass's in one the draw reset before the test.

use super::symbolic::{self, Leaf, Sym};

/// The cells that are flags, and those of them that hold one of several numbers.
#[derive(Debug, Default)]
pub struct Flags {
    flags: Vec<bool>,
    split: Vec<u32>,
    told: Vec<Told>,
    written: Vec<Written>,
}

#[derive(Debug)]
struct Told {
    cell: u32,
    before: Option<Sym>,
    holds: Option<Sym>,
}

#[derive(Debug)]
struct Written {
    cell: u32,
    at: usize,
    number: bool,
}

impl Flags {
    /// Makes `cell` a flag.
    pub fn flag(&mut self, cell: usize) {
        if self.flags.len() <= cell {
            self.flags.resize(cell + 1, false);
        }
        self.flags[cell] = true;
    }

    /// Whether `cell` is a flag.
    pub fn is_flag(&self, cell: usize) -> bool {
        self.flags.get(cell) == Some(&true)
    }

    /// `cell` left at `value` where two arms meet.
    pub fn met(&mut self, cell: usize, value: Option<&Sym>) {
        if self.is_flag(cell) && value.is_some_and(|value| value.leaves().any(|leaf| matches!(leaf, Leaf::Either(_)))) {
            self.split.push(cell as u32);
        }
        if let Some(told) = self.told.iter_mut().find(|told| told.cell as usize == cell) {
            told.holds = value.cloned();
        }
    }

    /// A draw begins, which has written nothing yet.
    pub fn begin(&mut self) {
        self.written.clear();
    }

    /// A line of the draw writes `cell`, a `number` or anything else, as its write `at`.
    pub fn write(&mut self, cell: u32, at: usize, number: bool) {
        self.told.retain(|told| told.cell != cell);
        self.written.push(Written { cell, at, number });
    }

    /// The draw's writes from `mark` on are taken back.
    pub fn undone(&mut self, mark: usize) {
        while self.written.last().is_some_and(|written| written.at >= mark) {
            self.written.pop();
        }
    }

    /// Whether the last line of the draw to write `cell`, on every way here, wrote a number.
    pub fn reset(&self, cell: u32) -> bool {
        self.written.iter().rev().find(|written| written.cell == cell).is_some_and(|written| written.number)
    }

    /// `cell`, which holds `before`, takes what a test of the draw's render targets gives it.
    pub fn tell(&mut self, cell: u32, before: Option<Sym>) {
        if !self.told.iter().any(|told| told.cell == cell) {
            self.told.push(Told { cell, before, holds: None });
        }
    }

    /// `value` as anything but a comparison reads it.
    pub fn read(&self, value: Sym) -> Sym {
        match self.split.is_empty() {
            true => value,
            false => symbolic::widened(&value).unwrap_or(value),
        }
    }

    /// A draw ends: a flag in `values` that holds one of several numbers is unknown to the next, and a variable that
    /// holds what a test of the render targets gave it is what it was before the test.
    pub fn end(&mut self, values: &mut [Option<Sym>]) {
        for Told { cell, before, holds } in self.told.drain(..) {
            let held = &mut values[cell as usize];
            if *held == holds {
                *held = before;
            }
        }
        for cell in self.split.drain(..) {
            let held = &mut values[cell as usize];
            if let Some(wide) = held.as_ref().and_then(symbolic::widened) {
                *held = Some(wide);
            }
        }
    }
}
