// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The passes composing textures, as the run draws them.

use fx_hash::FxMap;
use xxmi_composing::{Composing, Taken};

use xxmi_logic::symbolic::{num, unknown, Leaf, Sym};
use super::super::composes::Composes;
use super::super::{Shot, When, PARAMS, SHADED};
use super::{Beside, Machine};
use xxmi_program::Program;

fn every<'p>(program: &'p Program, beside: Option<&Beside<'p>>) -> Vec<(Option<usize>, &'p Program)> {
    std::iter::once((None, program)).chain(beside.into_iter().flat_map(|b| b.away().map(|q| (Some(q), b.programs[q])))).collect()
}

pub(super) fn composing(program: &Program, beside: Option<&Beside<'_>>) -> (Composing, FxMap<usize, When>) {
    let named = program.index.bindings.iter().map(String::as_str).chain(beside.into_iter().flat_map(|b| b.extra.iter().map(super::beside::Cell::binding)));
    let held = |of: Option<usize>, place: usize| match beside.zip(of) {
        Some((b, q)) => b.cells[q].get(b.programs[q].index.names.len() + place).map(|cell| cell - b.programs[b.home].index.names.len()),
        None => Some(place),
    };
    Composing::of(&every(program, beside), named, &held, PARAMS..SHADED)
}

impl Machine<'_> {
    pub(super) fn composed(&self, taken: impl Iterator<Item = (usize, Taken)>, ran: &mut FxMap<usize, When>) -> Composes {
        let (program, statements) = (self.program, self.program.index.statements);
        let guarded = self.composing.guarded(&every(program, self.beside.as_ref()), ran);
        Composes { last: self.composing.last(taken, &|row, id| row * statements + id as usize, ran), guarded }
    }

    pub(super) fn composes(&self, id: usize) -> bool {
        self.composing.composes((self.drawing_at(), id as u32))
    }

    pub(super) fn rendering(&mut self, id: usize) {
        self.composing.drew((self.drawing_at(), id as u32));
    }

    pub(super) fn compose(&mut self, id: usize, sure: When, shot: Shot) {
        let draw = (self.drawing_at(), id as u32);
        for target in self.composing.drawn_into(draw) {
            if let Some(made) = self.aside.made.get_mut(target) {
                *made = made.or(&shot.0);
            }
        }
        self.took.taken.push(Taken { row: self.row, draw, sure, shot });
    }

    pub(super) fn made(&self, atom: usize) -> Option<Sym> {
        if self.aside.made.is_empty() {
            return None;
        }
        let binding = self.composing.read(self.drawing_at(), atom as u32)?;
        let cell = self.cell(self.here().index.names.len() + binding);
        let held = self.resolved(cell as u32, &self.values[cell]);
        let made = |leaf: &Leaf| if let Leaf::Num(n) = leaf { self.aside.made.get(&xxmi_bound::standing(*n)?) } else { None };
        let any = held.leaves().any(|leaf| made(leaf).is_some());
        any.then(|| held.bind(|leaf| made(leaf).map_or_else(unknown, |made| made.select(&num(1.0), &num(xxmi_bound::NULL)))))
    }

    fn drawing_at(&self) -> Option<usize> {
        (!self.home()).then_some(self.at)
    }
}
