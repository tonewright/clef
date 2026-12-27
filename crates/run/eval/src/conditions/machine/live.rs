// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether a scratch variable a join meets is read by a line still to come in the section the run entered, before
//! one writes it on every way.

use fx_hash::FxMap;

use xxmi_program::{Program, Stmt};
use xxmi_fate::{Fate, Fates, Linked};

use super::{Beside, Machine};

pub(super) enum Ahead<'a> {
    Lines { q: usize, body: &'a [Stmt], next: usize, post: bool },
    Post { q: usize, body: &'a [Stmt] },
}

#[derive(Default)]
pub(super) struct Rests {
    fates: Fates,
    bodies: FxMap<(usize, usize, bool), Meets>,
}

#[derive(Default)]
struct Meets {
    cells: FxMap<usize, Vec<(usize, bool)>>,
}

impl Meets {
    fn of(fates: &mut Fates, link: &Link, q: usize, body: &[Stmt], post: bool) -> Meets {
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

struct Link<'b, 'a> {
    program: &'a Program,
    beside: Option<&'b Beside<'a>>,
}

impl Linked for Link<'_, '_> {
    fn program(&self, q: usize) -> &Program {
        self.beside.map_or(self.program, |b| b.programs[q])
    }

    fn id(&self, q: usize, slot: usize) -> Option<usize> {
        Some(self.beside.map_or(slot, |b| b.cells[q][slot]))
    }

    fn run(&self, q: usize, to: Option<usize>, id: usize) -> Option<(usize, usize)> {
        self.beside.map_or_else(|| to.map(|to| (q, to)), |b| b.reach[q].run(q, to, id))
    }
}

impl<'a> Machine<'a> {
    pub(super) fn passing_to(&mut self, at: usize) {
        if let Some(Ahead::Lines { next, .. }) = self.ahead.last_mut() {
            *next = at;
        }
    }

    pub(super) fn unread(&mut self, cell: usize) -> bool {
        if (self.pressing && self.click.is_none()) || !self.scratch[cell] {
            return false;
        }
        let link = Link { program: self.program, beside: self.beside.as_ref() };
        let Rests { fates, bodies } = &mut self.rests;
        for ahead in self.ahead.iter().rev() {
            let (q, body, next, post) = match *ahead {
                Ahead::Lines { q, body, next, post } => (q, body, next, post),
                Ahead::Post { q, body } => (q, body, 0, true),
            };
            let meets = bodies.entry((q, body.as_ptr() as usize, post)).or_insert_with(|| Meets::of(fates, &link, q, body, post));
            if let Some(read) = meets.first(cell, next) {
                return !read;
            }
        }
        true
    }
}
