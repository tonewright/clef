// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The frames a program at rest but for its counters need not be run for: a variable that only goes up or down by one
//! number a frame, past every number a line tests it against, leaves each frame as the one before.

use xxmi_fate::Counted;
use xxmi_logic::symbolic::num;

use super::super::super::symbolic::{Leaf, Sym};
use super::Machine;
use crate::CYCLE;

// A loader's number is a float, which holds every whole number below this.
const WHOLE: f64 = (1u32 << 23) as f64;

impl Machine<'_> {
    /// Passes over as many of the `left` frames still to run as would each be one already run, the counters moved on
    /// as those frames would have; the last [`CYCLE`] are left to run.
    pub(super) fn pass_over(&mut self, history: &[Vec<Option<Sym>>], left: usize) -> usize {
        for back in 1..=(history.len() - 1) / 2 {
            let times = left.saturating_sub(CYCLE) / back;
            let of = |frames: usize| &history[history.len() - 1 - frames * back][..];
            let Some(moved) = self.moved_by([of(2), of(1), of(0)]).filter(|_| times > 0) else { continue };
            for (cell, now, step) in moved {
                self.values[cell] = Some(num(now + step * times as f64));
            }
            self.frames += (times * back) as u32;
            return times * back;
        }
        0
    }

    // One step alone may be a variable set, which stands from then on: with all else alike over two, the second is
    // the first run again, so what it moves it counts.
    fn moved_by(&mut self, [first, then, now]: [&[Option<Sym>]; 3]) -> Option<Vec<(usize, f64, f64)>> {
        let mut moved = Vec::new();
        for cell in (0..now.len()).filter(|&cell| now[cell] != then[cell] || then[cell] != first[cell]) {
            let (from, between, to) = (whole(&first[cell])?, whole(&then[cell])?, whole(&now[cell])?);
            if to - between != between - from {
                return None;
            }
            moved.push((cell, from, to));
        }
        let counted = self.counted.take().unwrap_or_else(|| self.count());
        let passed = moved.iter().all(|&(cell, from, to)| counted.passed(cell, from, to - from));
        self.counted = Some(counted);
        passed.then(|| moved.into_iter().map(|(cell, from, to)| (cell, to, (to - from) / 2.0)).collect())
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
