// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether a scratch variable a join meets is read by a line still to come in the section the run entered, before
//! one writes it on every way.

use xxmi_program::{Program, Stmt};
use xxmi_fate::Linked;

use super::{Beside, Machine};

pub(super) enum Ahead<'a> {
    Lines { q: usize, body: &'a [Stmt], next: usize, post: bool },
    Post { q: usize, body: &'a [Stmt] },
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
        for ahead in self.ahead.iter().rev() {
            let (q, body, next, post) = match *ahead {
                Ahead::Lines { q, body, next, post } => (q, body, next, post),
                Ahead::Post { q, body } => (q, body, 0, true),
            };
            if let Some(read) = self.rests.read_first(&link, (q, body, post), cell, next) {
                return !read;
            }
        }
        true
    }
}
