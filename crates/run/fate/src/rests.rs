// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What is left of a body of statements from one on: which of its cells a line still to come reads before one writes it.

use fx_hash::FxMap;
use xxmi_program::Stmt;

use crate::{Fate, Fates, Linked};

/// The fates of each line of the bodies asked about, each body worked out once.
#[derive(Default)]
pub struct Rests {
    fates: Fates,
    bodies: FxMap<(usize, usize, bool), Meets>,
}

#[derive(Default)]
struct Meets {
    cells: FxMap<usize, Vec<(usize, bool)>>,
}

impl Rests {
    /// Whether `cell` is read before it is written from line `from` on of `body`, one of program `q`'s, run in its
    /// `post` phase or not; none where no line there touches it.
    pub fn read_first(&mut self, link: &dyn Linked, (q, body, post): (usize, &[Stmt], bool), cell: usize, from: usize) -> Option<bool> {
        let Self { fates, bodies } = self;
        bodies.entry((q, body.as_ptr() as usize, post)).or_insert_with(|| Meets::of(fates, link, (q, body, post))).first(cell, from)
    }
}

impl Meets {
    fn of(fates: &mut Fates, link: &dyn Linked, (q, body, post): (usize, &[Stmt], bool)) -> Meets {
        let mut meets = Meets::default();
        for at in 0..body.len() {
            let mut fate = Fate::default();
            // A walk round a loop of lists stops short, but a load set with one has no scratch variable to ask
            // about (`read_first` reads every variable first there).
            _ = fates.lines(link, q, &body[at..=at], post, &mut fate);
            fate.read.iter().for_each(|&cell| meets.cells.entry(cell).or_default().push((at, true)));
            fate.written.difference(&fate.read).for_each(|&cell| meets.cells.entry(cell).or_default().push((at, false)));
        }
        meets
    }

    fn first(&self, cell: usize, from: usize) -> Option<bool> {
        let meets = self.cells.get(&cell)?;
        meets.get(meets.partition_point(|&(at, _)| at < from)).map(|&(_, read)| read)
    }
}
