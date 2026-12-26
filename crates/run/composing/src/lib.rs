// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What each pass composing textures (`xxmi_program::Composed`) last drew at each state, whichever frame drew it: its
//! textures stand until they are drawn again, so a guard that draws them only where something changed says nothing of what
//! they hold. The last frame that surely drew a pass counts, and where none surely did the first that may have, which
//! draws it whole where a later one may only touch it up, unless the last is known to bind otherwise. Two runs of one
//! frame are both kept, as a draw between them reads what the first drew.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use fx_hash::{FxMap, FxSet};
use xxmi_bound::{Shot, When};
use xxmi_logic::symbolic::{num, Sym};
use xxmi_program::{Program, Rendered};
use xxmi_syntax::{Register, Stage};

/// A draw: the other ini it is of, none where it is the ini's own, and its statement.
pub type Draw = (Option<usize>, u32);

/// The passes a run may meet that compose textures.
#[derive(Default)]
pub struct Composing {
    draws: FxMap<Draw, usize>,
    passes: usize,
    rendered: FxMap<Draw, bool>,
    into: FxMap<Draw, Vec<usize>>,
    registers: FxSet<u32>,
    params: Range<u32>,
    read: FxMap<(Option<usize>, u32), usize>,
}

/// One time such a pass drew.
#[derive(Clone)]
pub struct Taken {
    /// The row of the entry it drew in.
    pub row: usize,
    /// Its draw.
    pub draw: Draw,
    /// When it surely drew.
    pub sure: When,
    /// When it may have, and what it held.
    pub shot: Shot,
}

/// A way a pass last drew.
#[derive(Debug, Clone)]
pub struct Last {
    /// The other ini it is of, none where it is the ini's own.
    pub program: Option<usize>,
    /// The draw's statement.
    pub draw: usize,
    /// When, and what it held.
    pub shot: Shot,
}

impl Composing {
    /// The passes of `every` ini, the run's own first. `named` are the bindings the run has, `held` where a binding of an
    /// ini is among them, and `params` the slots a draw holds the ini parameters at. Beside them, the textures they draw,
    /// none drawn yet.
    pub fn of<'n>(every: &[(Option<usize>, &Program)], named: impl Iterator<Item = &'n str>, held: &dyn Fn(Option<usize>, usize) -> Option<usize>, params: Range<u32>) -> (Self, FxMap<usize, When>) {
        let drawing = |at: Option<usize>, draws: &[usize]| draws.iter().map(|&id| (at, id as u32)).collect::<Vec<_>>();
        let mut made = FxMap::default();
        let mut out = Self { rendered: every.iter().flat_map(|&(at, program)| program.index.rendered.iter().flat_map(move |one| drawing(at, &one.draws))).map(|draw| (draw, false)).collect(), params, ..Self::default() };
        if every.iter().all(|(_, program)| program.index.composed.is_empty()) {
            return (out, made);
        }
        let reads = |name: &str| matches!(xxmi_syntax::slot(name), Some((Register::Texture(Stage::Pixel | Stage::Vertex) | Register::Constants(Stage::Pixel | Stage::Vertex), Some(_))));
        out.registers = named.enumerate().filter(|(_, name)| reads(name)).map(|(at, _)| at as u32).collect();
        for &(at, program) in every {
            let places: FxMap<&str, usize> = program.index.bindings.iter().enumerate().rev().map(|(at, name)| (name.as_str(), at)).collect();
            let place = |name: &str| places.get(name).copied();
            for one in &program.index.composed {
                let pass = out.passes;
                out.passes += 1;
                out.draws.extend(drawing(at, &one.draws).into_iter().map(|draw| (draw, pass)));
                let targets: Vec<usize> = one.targets.iter().filter_map(|(_, name)| held(at, place(name)?)).collect();
                made.extend(targets.iter().map(|&target| (target, When::never())));
                out.into.extend(drawing(at, &one.draws).into_iter().map(|draw| (draw, targets.clone())));
            }
            out.read.extend(program.index.atoms.iter().enumerate().filter_map(|(atom, name)| Some(((at, atom as u32), place(name.split('@').next()?)?))));
        }
        (out, made)
    }

    /// Whether `draw` is one of such a pass.
    pub fn composes(&self, draw: Draw) -> bool {
        !self.draws.is_empty() && self.draws.contains_key(&draw)
    }

    /// The textures `draw` draws into, by their places among the bindings.
    pub fn drawn_into(&self, draw: Draw) -> &[usize] {
        self.into.get(&draw).map_or(&[], Vec::as_slice)
    }

    /// The binding `atom` of an ini reads, by its place among that ini's.
    pub fn read(&self, of: Option<usize>, atom: u32) -> Option<usize> {
        self.read.get(&(of, atom)).copied()
    }

    /// The run drew `draw`.
    pub fn drew(&mut self, draw: Draw) {
        if let Some(drew) = self.rendered.get_mut(&draw) {
            *drew = true;
        }
    }

    /// Each pass of `every` ini that a guard draws once: it drew, and no line of it is in `rested`, where the run's own
    /// lines ran at rest.
    pub fn guarded(&self, every: &[(Option<usize>, &Program)], rested: &FxMap<usize, When>) -> Vec<(Option<usize>, String)> {
        if !self.rendered.values().any(|drew| *drew) {
            return Vec::new();
        }
        let drew = |at: Option<usize>, one: &Rendered| one.draws.iter().any(|&id| self.rendered.get(&(at, id as u32)) == Some(&true));
        let statements = every.first().map_or(1, |(_, own)| own.index.statements.max(1));
        let resting: FxSet<usize> = rested.iter().filter(|(_, when)| !when.is_never()).map(|(at, _)| at % statements).collect();
        let rests = |at: Option<usize>, one: &Rendered| at.is_none() && one.draws.iter().any(|id| resting.contains(id));
        let all = every.iter().flat_map(|&(at, program)| program.index.rendered.iter().map(move |one| (at, one)));
        all.filter(|&(at, one)| drew(at, one) && !rests(at, one)).map(|(at, one)| (at, one.shader.clone())).collect()
    }

    /// Of `all`, each with the frame it drew in, what the draws last drew. Where one of the ini's own did is told to `ran`,
    /// each at the line `rows` gives its entry's row and its statement.
    pub fn last(&self, all: impl Iterator<Item = (usize, Taken)>, rows: &dyn Fn(usize, u32) -> usize, ran: &mut FxMap<usize, When>) -> Vec<Last> {
        let mut passes: BTreeMap<usize, Vec<(usize, Taken)>> = BTreeMap::new();
        for (frame, one) in all {
            passes.entry(self.draws[&one.draw]).or_default().push((frame, one));
        }
        let mut out = Vec::new();
        for taken in passes.into_values() {
            let frames: BTreeSet<usize> = taken.iter().map(|&(frame, _)| frame).collect();
            let at = |frame: usize| taken.iter().filter(move |(at, _)| *at == frame).map(|(_, one)| one);
            let over = |frame: usize, of: &dyn Fn(&Taken) -> &When| at(frame).fold(When::never(), |all, one| all.or(of(one)));
            let mut covered = When::never();
            let mut chosen: FxMap<usize, When> = FxMap::default();
            let (Some(&first), Some(&last)) = (frames.first(), frames.last()) else { continue };
            let settled = at(last).all(|one| self.agreed(one, at(first).filter(|had| had.draw == one.draw)));
            let surely = frames.iter().rev().map(|&frame| (frame, true));
            let maybe: Vec<usize> = if settled { frames.iter().copied().collect() } else { frames.iter().rev().copied().collect() };
            for (frame, sure) in surely.chain(maybe.into_iter().map(|frame| (frame, false))) {
                let drew = over(frame, &|one| if sure { &one.sure } else { &one.shot.0 });
                let here = drew.and(&covered.not());
                if !here.is_never() {
                    covered = covered.or(&here);
                    let had = chosen.entry(frame).or_insert_with(When::never);
                    *had = had.or(&here);
                }
            }
            for (frame, Taken { row, draw, shot: (when, bound), .. }) in taken {
                let Some(left) = chosen.get(&frame).map(|here| when.and(here)).filter(|left| !left.is_never()) else { continue };
                if draw.0.is_none() {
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
        later.iter().filter(|(slot, _)| self.params.contains(slot) || self.registers.contains(slot)).fold(When::always(), |all, (slot, now)| {
            let had = first.iter().find(|(at, _)| at == slot).map_or(&unset, |(_, had)| had);
            if had == now { all } else { all.and(&now.bind(|now| had.map(|had| now.is_unknown() || now == had))) }
        })
    }
}
