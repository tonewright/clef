// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What each pass composing textures last drew at each state, whichever frame drew it: its textures stand until they are drawn again, so a guard that draws them only where something changed
//! says nothing of what they hold. The last frame that surely drew a pass counts, and where none surely did the first
//! that may have, which draws it whole where a later one may only touch it up, unless the last is known to bind
//! otherwise. Two runs of one frame are both kept, as a draw between them reads what the first drew.

use std::collections::{BTreeMap, BTreeSet};

use fx_hash::{FxMap, FxSet};
use xxmi_syntax::{Register, Stage};

use super::super::super::symbolic::{num, unknown, Leaf, Sym};
use super::super::composes::{Composes, Last};
use super::super::{Shot, When, HOME, PARAMS, SHADED};
use super::{Beside, Machine};
use crate::Program;

#[derive(Default)]
pub(super) struct Composing {
    draws: FxMap<(u32, u32), usize>,
    pub(super) taken: Vec<Taken>,
    passes: usize,
    rendered: FxMap<(u32, u32), bool>,
    into: FxMap<(u32, u32), Vec<usize>>,
    pub(super) made: FxMap<usize, When>,
    registers: FxSet<u32>,
    read: FxMap<(u32, u32), usize>,
}

#[derive(Clone)]
pub(super) struct Taken {
    frame: u32,
    row: usize,
    draw: (u32, u32),
    sure: When,
    shot: Shot,
}

impl Composing {
    pub(super) fn of(program: &Program, beside: Option<&Beside<'_>>) -> Self {
        let every: Vec<(u32, &Program)> = std::iter::once((HOME, program)).chain(beside.into_iter().flat_map(|b| b.away().map(move |q| (q as u32, b.programs[q])))).collect();
        let drawing = |at: u32, draws: &[usize]| draws.iter().map(|&id| (at, id as u32)).collect::<Vec<_>>();
        let mut out = Self { rendered: every.iter().flat_map(|&(at, program)| program.index.rendered.iter().flat_map(move |one| drawing(at, &one.draws))).map(|draw| (draw, false)).collect(), ..Self::default() };
        if every.iter().all(|(_, program)| program.index.composed.is_empty()) {
            return out;
        }
        let reads = |name: &str| matches!(xxmi_syntax::slot(name), Some((Register::Texture(Stage::Pixel | Stage::Vertex) | Register::Constants(Stage::Pixel | Stage::Vertex), Some(_))));
        let named = program.index.bindings.iter().map(String::as_str).chain(beside.into_iter().flat_map(|b| b.extra.iter().map(super::beside::Cell::binding)));
        out.registers = named.enumerate().filter(|(_, name)| reads(name)).map(|(at, _)| at as u32).collect();
        for (at, program) in every {
            let places: FxMap<&str, usize> = program.index.bindings.iter().enumerate().rev().map(|(at, name)| (name.as_str(), at)).collect();
            let place = |name: &str| places.get(name).copied();
            let held = |place: usize| match beside.filter(|_| at != HOME) {
                Some(b) => b.cells[at as usize].get(program.index.names.len() + place).map(|cell| cell - b.programs[b.home].index.names.len()),
                None => Some(place),
            };
            for one in &program.index.composed {
                let pass = out.passes;
                out.passes += 1;
                out.draws.extend(drawing(at, &one.draws).into_iter().map(|draw| (draw, pass)));
                let targets: Vec<usize> = one.targets.iter().filter_map(|(_, name)| held(place(name)?)).collect();
                out.made.extend(targets.iter().map(|&target| (target, When::never())));
                out.into.extend(drawing(at, &one.draws).into_iter().map(|draw| (draw, targets.clone())));
            }
            out.read.extend(program.index.atoms.iter().enumerate().filter_map(|(atom, name)| Some(((at, atom as u32), place(name.split('@').next()?)?))));
        }
        out
    }

    fn guarded(&self, program: &Program, beside: Option<&Beside<'_>>, rested: &FxMap<usize, When>) -> Vec<(Option<usize>, String)> {
        if !self.rendered.values().any(|drew| *drew) {
            return Vec::new();
        }
        let drew = |at: u32, one: &crate::Rendered| one.draws.iter().any(|&id| self.rendered.get(&(at, id as u32)) == Some(&true));
        let resting: FxSet<usize> = rested.iter().filter(|(_, when)| !when.is_never()).map(|(at, _)| at % program.index.statements.max(1)).collect();
        let own = program.index.rendered.iter().filter(|one| drew(HOME, one) && !one.draws.iter().any(|id| resting.contains(id))).map(|one| (None, one.shader.clone()));
        let away = beside.into_iter().flat_map(|b| b.away().flat_map(move |q| b.programs[q].index.rendered.iter().map(move |one| (q, one))));
        own.chain(away.filter(|(q, one)| drew(*q as u32, one)).map(|(q, one)| (Some(q), one.shader.clone()))).collect()
    }

    fn last(&mut self, rows: &dyn Fn(usize, u32) -> usize, ran: &mut FxMap<usize, When>) -> Vec<Last> {
        let mut passes: BTreeMap<usize, Vec<Taken>> = BTreeMap::new();
        for one in std::mem::take(&mut self.taken) {
            passes.entry(self.draws[&one.draw]).or_default().push(one);
        }
        let mut out = Vec::new();
        for taken in passes.into_values() {
            let frames: BTreeSet<u32> = taken.iter().map(|one| one.frame).collect();
            let over = |frame: u32, of: &dyn Fn(&Taken) -> &When| taken.iter().filter(|one| one.frame == frame).fold(When::never(), |all, one| all.or(of(one)));
            let mut covered = When::never();
            let mut chosen: FxMap<u32, When> = FxMap::default();
            let (Some(&first), Some(&last)) = (frames.first(), frames.last()) else { continue };
            let at = |frame: u32| taken.iter().filter(move |one| one.frame == frame);
            let settled = at(last).all(|one| self.agreed(one, at(first).filter(|had| had.draw == one.draw)));
            let surely = frames.iter().rev().map(|&frame| (frame, true));
            let maybe: Vec<u32> = if settled { frames.iter().copied().collect() } else { frames.iter().rev().copied().collect() };
            for (frame, sure) in surely.chain(maybe.into_iter().map(|frame| (frame, false))) {
                let drew = over(frame, &|one| if sure { &one.sure } else { &one.shot.0 });
                let here = drew.and(&covered.not());
                if !here.is_never() {
                    covered = covered.or(&here);
                    let had = chosen.entry(frame).or_insert_with(When::never);
                    *had = had.or(&here);
                }
            }
            for Taken { frame, row, draw, shot: (when, bound), .. } in taken {
                let Some(left) = chosen.get(&frame).map(|here| when.and(here)).filter(|left| !left.is_never()) else { continue };
                if draw.0 == HOME {
                    let at = rows(row, draw.1);
                    let joined = ran.get(&at).map_or_else(|| left.clone(), |had| had.or(&left));
                    ran.insert(at, joined);
                }
                out.push(Last { program: draw.0, draw: draw.1 as usize, shot: (left, bound) });
            }
        }
        out
    }

    fn agreed<'t>(&self, later: &Taken, first: impl Iterator<Item = &'t Taken>) -> bool {
        let (mut met, mut agreed) = (When::never(), When::never());
        for had in first.filter(|had| had.shot.0.meets(&later.shot.0)) {
            let both = had.shot.0.and(&later.shot.0);
            agreed = agreed.or(&both.and(&self.alike(&had.shot.1, &later.shot.1)));
            met = met.or(&both);
        }
        met.and(&agreed.not()).is_never()
    }

    fn alike(&self, first: &[(u32, Sym)], later: &[(u32, Sym)]) -> When {
        let unset = num(0.0);
        later.iter().filter(|(slot, _)| *slot >= PARAMS && *slot < SHADED || self.registers.contains(slot)).fold(When::always(), |all, (slot, now)| {
            let had = first.iter().find(|(at, _)| at == slot).map_or(&unset, |(_, had)| had);
            if had == now { all } else { all.and(&now.bind(|now| had.map(|had| now.is_unknown() || now == had))) }
        })
    }
}

impl Machine<'_> {
    pub(super) fn composed(&mut self) -> Composes {
        let (program, statements) = (self.program, self.program.index.statements);
        let guarded = self.composing.guarded(program, self.beside.as_ref(), &self.ran);
        Composes { last: self.composing.last(&|row, id| row * statements + id as usize, &mut self.ran), guarded }
    }

    pub(super) fn composes(&self, id: usize) -> bool {
        !self.composing.draws.is_empty() && self.composing.draws.contains_key(&(self.drawing_at(), id as u32))
    }

    pub(super) fn rendering(&mut self, id: usize) {
        if self.composing.rendered.is_empty() {
            return;
        }
        let draw = (self.drawing_at(), id as u32);
        if let Some(drew) = self.composing.rendered.get_mut(&draw) {
            *drew = true;
        }
    }

    pub(super) fn compose(&mut self, id: usize, sure: When, shot: Shot) {
        let draw = (self.drawing_at(), id as u32);
        for target in self.composing.into.get(&draw).into_iter().flatten() {
            if let Some(made) = self.composing.made.get_mut(target) {
                *made = made.or(&shot.0);
            }
        }
        self.composing.taken.push(Taken { frame: self.frames, row: self.row, draw, sure, shot });
    }

    pub(super) fn made(&self, atom: usize) -> Option<Sym> {
        if self.composing.made.is_empty() {
            return None;
        }
        let binding = *self.composing.read.get(&(self.drawing_at(), atom as u32))?;
        let cell = self.cell(self.here().index.names.len() + binding);
        let held = self.resolved(cell as u32, &self.values[cell]);
        let made = |leaf: &Leaf| if let Leaf::Num(n) = leaf { self.composing.made.get(&crate::standing(*n)?) } else { None };
        let any = held.leaves().any(|leaf| made(leaf).is_some());
        any.then(|| held.bind(|leaf| made(leaf).map_or_else(unknown, |made| made.select(&num(1.0), &num(crate::NULL)))))
    }

    fn drawing_at(&self) -> u32 {
        if self.home() { HOME } else { self.at as u32 }
    }
}
