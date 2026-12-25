// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A program at rest but for its counters: a variable that only goes up or down by one number a frame, past every number
//! a line tests it against, leaves each frame as the one before.

use xxmi_fate::Counted;

use super::super::super::symbolic::{Leaf, Sym};
use super::Machine;

// A loader's number is a float, which holds every whole number below this.
const WHOLE: f64 = (1u32 << 23) as f64;

impl Machine<'_> {
    /// How many frames it goes round in and the counters it leaves moving, where the frames of `history` do no more.
    pub(super) fn counts(&mut self, history: &[Vec<Option<Sym>>]) -> Option<(usize, Vec<usize>)> {
        (1..=(history.len() - 1) / 2).find_map(|back| {
            let of = |frames: usize| &history[history.len() - 1 - frames * back][..];
            Some((back, self.moved_by([of(2), of(1), of(0)])?))
        })
    }

    // One step alone may be a variable set, which stands from then on: with all else alike over two, the second is
    // the first run again, so what it moves it counts.
    fn moved_by(&mut self, frames: [&[Option<Sym>]; 3]) -> Option<Vec<usize>> {
        let [first, then, now] = frames;
        let moved = (0..now.len()).filter(|&cell| now[cell] != then[cell] || then[cell] != first[cell]);
        moved.map(|cell| self.passed(cell, frames.map(|values| &values[cell]), 0).then_some(cell)).collect()
    }

    /// Whether `cell`, as it stood in three frames as far apart, is a counter that was past every test of it `from` the
    /// frame there.
    pub(super) fn passed(&mut self, cell: usize, [first, then, now]: [&Option<Sym>; 3], from: usize) -> bool {
        let (Some(first), Some(then), Some(now)) = (whole(first), whole(then), whole(now)) else { return false };
        if then == first || now - then != then - first {
            return false;
        }
        if self.counted.is_none() {
            self.counted = Some(self.count());
        }
        self.counted.as_ref().is_some_and(|counted| counted.passed(cell, [first, then, now][from], then - first))
    }

    fn count(&self) -> Counted {
        let mut out = Counted::new(self.values.len());
        match &self.beside {
            None => out.program(self.program, &Some),
            Some(beside) => beside.programs.iter().zip(&beside.cells).for_each(|(program, cells)| out.program(program, &|slot| cells.get(slot).copied())),
        }
        let names = self.memo.names();
        let bare = |cell: usize| self.copies[cell] || names[cell].is_empty() || crate::is_parameter(&names[cell]) || self.look == Some(cell as u32) || self.watching.params.iter().any(|one| one.cell == cell);
        (0..self.values.len()).filter(|&cell| bare(cell)).for_each(|cell| out.read_elsewhere(cell));
        out
    }
}

fn whole(value: &Option<Sym>) -> Option<f64> {
    match value.as_ref()?.constant()? {
        Leaf::Num(n) if n.fract() == 0.0 && n.abs() < WHOLE => Some(*n),
        _ => None,
    }
}
