// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use fx_hash::{FxMap, FxSet};

use xxmi_program::{Program, Stmt};
use xxmi_logic::symbolic::{num, unknown, Sym};
use xxmi_host::Host;
use super::super::{Holding, Passes, Shader, Shot, CALLED, HOME, PARAMS, SHADED, STATE, TESTED, WATCHED};
use super::beside::Parameter;
use super::{Beside, Machine, Path, Phase};

// Set on a shot's program number while a run goes, and taken off by `apart`: a pass another ini's list dispatches, and a
// draw merged into this one's.
const AWAY: u32 = 1 << 31;
const MERGED: u32 = 1 << 30;

pub(super) type Shots = FxMap<(usize, u32, u32), Vec<Shot>>;

#[derive(Clone, Copy)]
pub(super) enum Taken {
    Draw,
    Run,
    Pass,
    Away,
    State,
}

#[derive(Default)]
pub(super) struct Watching {
    runs: FxMap<usize, (bool, bool, bool)>,
    reads: Vec<(Option<usize>, Option<f64>, bool)>,
    calling: Vec<usize>,
    merges_away: FxSet<(usize, usize)>,
    merger_slots: Vec<u32>,
    calling_away: Vec<(usize, usize)>,
    pub(super) away: Vec<(usize, usize)>,
    pub(super) window: xxmi_bound::Window,
    pub(super) compute: Vec<bool>,
    pub(super) params: Vec<Parameter>,
    pub(super) read_back: Vec<Vec<Option<usize>>>,
    pub(super) named: FxMap<u32, String>,
    pub(super) shading: Vec<usize>,
    shaded: FxSet<usize>,
    told: usize,
    telling: Vec<bool>,
    pub(super) shaders: Vec<Shader>,
    interned: FxMap<(usize, usize), usize>,
}

pub(super) fn watching(program: &Program, host: &dyn Host, beside: Option<&Beside<'_>>) -> (Watching, Passes) {
    let slot = |name: &str| program.index.slots.get(name).copied();
    let mut watching = Watching::default();
    let mut passes = Passes::default();
    use xxmi_syntax::{Register, Stage};
    let computing = |name: &&str| matches!(xxmi_syntax::slot(name), Some((Register::Texture(Stage::Compute) | Register::Unordered(Stage::Compute) | Register::Constants(Stage::Compute), _)));
    watching.shaded = match beside {
        Some(b) => xxmi_program::shaded(b.programs, |q, to, id| b.reach[q].run(q, to, id), b.home),
        None => xxmi_program::shaded(&[program], |_, to, _| Some((0, to?)), 0),
    };
    let across = super::beside::across(program, beside.map_or(&[][..], |b| &b.extra[..]));
    watching.compute = across.iter().map(computing).collect();
    watching.params = super::beside::parameters(program, beside);
    watching.read_back = beside.map_or_else(|| vec![program.index.parameters()], |b| b.programs.iter().map(|p| p.index.parameters()).collect());
    let framework = host.framework();
    let mut runs = compute_runs(program);
    let merger = |target: &str| framework.merger.as_ref().is_some_and(|merger| xxmi_framework_table::pass_named(target, merger.names.iter().copied()).is_some());
    runs.retain(|(_, target, _)| merger(target) || framework.remapper_pass(target).is_some() || framework.importer_pass(target).is_none());
    for (q, theirs) in beside.into_iter().flat_map(|b| b.away().map(move |q| (q, b))) {
        for (id, target, _) in compute_runs(theirs.programs[q]).into_iter().filter(|(_, target, _)| framework.importer_pass(target).is_none()) {
            watching.merges_away.insert((q, id));
            if !merger(target) {
                passes.copies_away.insert((q as u32, theirs.lines[q][id] as u32), target.to_string());
            }
        }
    }
    if let Some(merger) = &framework.merger {
        passes.merger_at = Some(watching.reads.len());
        watching.reads.extend([merger.offset, merger.count].map(|name| (slot(name).or_else(|| beside?.variable(name)), None, false)));
        watching.merger_slots = across.iter().enumerate().filter(|(_, name)| [merger.reads, merger.writes].contains(name)).map(|(at, _)| at as u32).collect();
    }
    let remaps = runs.iter().any(|(_, target, _)| framework.remapper_pass(target).is_some());
    if let Some(remapper) = framework.remapper.as_ref().filter(|remapper| remaps || program.index.slots.get(remapper.map).is_some_and(|&at| program.zero[at])) {
        passes.remapper_at = Some(watching.reads.len());
        watching.reads.extend(remapper.reads().map(|(name, rest)| (slot(name), rest, true)));
    }
    for &(id, target, local) in &runs {
        let watched = match (merger(target), framework.remapper_pass(target)) {
            (true, _) => (false, true, false),
            (false, Some((_, theirs))) => (!local && theirs, false, true),
            (false, None) => (false, true, true),
        };
        watching.runs.insert(id, watched);
    }
    passes.runs = runs.into_iter().map(|(id, target, local)| (id, target.to_string(), local)).collect();
    passes.runs.sort_unstable_by_key(|(id, ..)| *id);
    passes.forward = framework.forward();
    (watching, passes)
}

fn compute_runs(program: &Program) -> Vec<(usize, &str, bool)> {
    let mut runs = Vec::new();
    program.sections.iter().for_each(|section| ran(&section.body, program, &mut runs));
    let custom = |target: &str| xxmi_syntax::SectionKind::of(target.as_bytes()) == xxmi_syntax::SectionKind::CustomShader;
    runs.retain(|(_, target, local)| if *local { program.index.sections.get(*target).is_some_and(|&at| program.sections[at].computes) } else { custom(target) });
    runs
}

pub(super) fn again(had: &mut Vec<Shot>, shot: Shot) {
    if let Some(at) = had.iter().position(|kept| *kept == shot) {
        had.remove(at);
    }
    had.push(shot);
}

pub(super) fn apart(all: Shots) -> (Shots, Shots, Shots) {
    let (mut shots, mut away, mut merged) = (Shots::default(), Shots::default(), Shots::default());
    for ((row, q, line), ways) in all {
        match q != HOME && q & AWAY != 0 {
            true => _ = away.insert((row, q & !AWAY, line), ways),
            false if q != HOME && q & MERGED != 0 => _ = merged.insert((row, q & !MERGED, line), ways),
            false => _ = shots.insert((row, q, line), ways),
        }
    }
    (shots, away, merged)
}

fn ran<'p>(body: &[Stmt], program: &'p Program, out: &mut Vec<(usize, &'p str, bool)>) {
    Stmt::each(body, &mut |stmt| match stmt {
        Stmt::Run { to: Some(at), id, .. } => out.push((*id, program.sections[*at].name.as_str(), true)),
        Stmt::Run { to: None, id, .. } => out.extend(program.elsewhere.get(id).map(|target| (*id, target.as_str(), false))),
        _ => {}
    });
}

impl Machine<'_> {
    pub(super) fn passing(&self, id: usize) -> bool {
        !self.pressing && self.home() && self.watching.runs.contains_key(&id)
    }

    pub(super) fn run_pass(&mut self, id: usize, at: usize, path: &Path, depth: usize, part: Option<Phase>) {
        let pass = self.passing(id);
        if pass {
            self.watching.calling.push(id);
        }
        self.call_part(at, path, depth + 1, part);
        if pass {
            self.watching.calling.pop();
        }
    }

    fn watches_away(&self, id: usize) -> bool {
        !self.home() && self.watching.merges_away.contains(&(self.at, id))
    }

    pub(super) fn take_away(&mut self, id: usize, path: &Path, taken: Taken) {
        if !self.watches_away(id) {
            return;
        }
        let offset = self.program.index.names.len();
        let held = |slot: &&u32| matches!(taken, Taken::Run) || self.watching.window.holds(**slot as usize + offset);
        let mut bound: Vec<(u32, Sym)> = self.watching.merger_slots.iter().filter(held).filter_map(|&slot| Some((slot, self.values[slot as usize + offset].clone()?))).collect();
        bound.extend(self.watched(true, false));
        let line = self.beside.as_ref().map_or(usize::MAX, |b| b.lines[self.at][id]);
        let bound = self.holdings.one(bound);
        self.keep_shot((self.row, MERGED + self.at as u32, line as u32), path, bound);
    }

    pub(super) fn running_pass(&self) -> Option<usize> {
        self.watching.calling.last().copied()
    }

    pub(super) fn dispatched(&mut self, id: usize, path: &Path) {
        self.mark(id, path);
        if let Some(&(program, section)) = self.watching.away.last() {
            if self.frames > 0 && !self.pressing {
                let mut bound = self.kept(Taken::Away);
                bound.extend(self.params(false));
                let bound = self.holdings.one(bound);
                self.keep_shot((self.row, AWAY + program as u32, section as u32), path, bound);
            }
            if let Some(&(program, run)) = self.watching.calling_away.last() {
                let here = std::mem::replace(&mut self.at, program);
                self.take_away(run, path, Taken::Pass);
                self.at = here;
            }
        } else if let Some(&run) = self.watching.calling.last() {
            self.take(run, path, Taken::Pass);
        }
    }

    // A value another section left set is whichever section ran last, which the loader's order decides: each entry
    // starts a watched variable unknown, so a way that sets none of its own reads none, but for a remapper's length,
    // which every run of the framework's sets back.
    pub(super) fn forgotten(&self) -> Vec<usize> {
        self.watching.reads.iter().filter_map(|&(slot, ..)| slot).collect()
    }

    pub(super) fn forget_watched(&mut self) {
        for &(slot, rest, _) in &self.watching.reads {
            if let Some(slot) = slot {
                self.values[slot] = Some(rest.map_or_else(unknown, num));
            }
        }
    }

    pub(super) fn shade(&mut self, at: usize) -> bool {
        let section = &self.here().sections[at];
        if section.shading.is_empty() {
            return false;
        }
        let program = if self.home() { usize::MAX } else { self.at };
        let next = self.watching.shaders.len();
        let id = *self.watching.interned.entry((program, at)).or_insert(next);
        if id == next {
            let stage = |key: &str| key.len() == 2 && xxmi_syntax::Stage::keyed(key).is_some_and(|stage| stage != xxmi_syntax::Stage::Compute);
            let shader = Shader { program, section: section.name.clone(), settings: section.shading.clone(), fade: xxmi_blend::Fade::stated(section.shading.iter().map(|(key, value)| (key.as_str(), value.as_str()))) };
            self.watching.telling.push(shader.sides() == Some(true) || shader.fade.is_some() || section.shading.iter().any(|(key, _)| stage(key)));
            self.watching.shaders.push(shader);
        }
        self.watching.told += usize::from(self.watching.telling[id]);
        self.watching.shading.push(id);
        true
    }

    pub(super) fn unshade(&mut self, shaded: bool) {
        if let Some(id) = self.watching.shading.pop_if(|_| shaded) {
            self.watching.told -= usize::from(self.watching.telling[id]);
        }
    }

    fn params(&mut self, by_condition: bool) -> Vec<(u32, Sym)> {
        let mut out = Vec::with_capacity(self.watching.params.len());
        for Parameter { cell, name, by } in &self.watching.params {
            let Some(value) = self.values[*cell].as_ref().filter(|value| by[self.at] || **value != num(0.0)) else { continue };
            self.watching.named.entry(*cell as u32).or_insert_with(|| name.clone());
            out.push((PARAMS + *cell as u32, if by_condition || value.constant().is_some() { value.clone() } else { unknown() }));
        }
        out
    }

    fn untold(&mut self, id: usize) {
        let (run, program, line) = self.shot_at(id);
        self.left.reached(run, program, line);
    }

    // A draw reads no compute register, which a pass the mod runs binds and leaves bound.
    pub(super) fn drawn(&mut self, id: usize, path: &Path) {
        match self.checks.depth {
            _ if self.pressing => {}
            0 => self.take(id, path, Taken::Draw),
            _ => self.untold(id),
        }
    }

    pub(super) fn shoot(&mut self, id: usize, path: &Path) {
        if self.checks.depth > 0 {
            return;
        }
        if !self.pressing {
            self.take(id, path, Taken::Run);
        }
        if self.home() && self.watching.runs.get(&id).is_some_and(|&(resets, ..)| resets) {
            for at in 0..self.watching.reads.len() {
                if let (Some(slot), Some(rest), true) = self.watching.reads[at] {
                    self.assign(slot, Some(num(rest)));
                }
            }
        }
    }

    pub(super) fn call_away(&mut self, at: usize, path: &Path, depth: usize, part: Option<Phase>) {
        let pass = self.here().sections[at].computes;
        if pass {
            self.watching.away.push((self.at, at));
        }
        self.call_part(at, path, depth + 1, part);
        if pass {
            self.watching.away.pop();
        }
    }

    pub(super) fn run_away(&mut self, (at, id): (Option<usize>, usize), path: &Path, depth: usize, part: Option<Phase>) {
        if let Some(at) = at {
            let watched = self.watches_away(id);
            if watched {
                self.watching.calling_away.push((self.at, id));
            }
            self.call_away(at, path, depth, part);
            if watched {
                self.watching.calling_away.pop();
            }
        }
        self.after_run(at, id);
    }

    #[inline(always)]
    fn kept(&self, taken: Taken) -> Vec<(u32, Sym)> {
        let offset = self.program.index.names.len();
        let held = |slot: usize| self.values[slot].as_ref().map(|value| ((slot - offset) as u32, value.clone()));
        let engine = &self.engine;
        let bound = |compute: bool| {
            let mut bound: Vec<usize> = self.watching.window.bound().iter().copied().filter(|&slot| engine.holds(slot) && (!compute || self.watching.compute.get(slot - offset).copied().unwrap_or(false))).collect();
            bound.sort_unstable();
            bound.into_iter().filter_map(held).collect()
        };
        match taken {
            Taken::Run => engine.all.iter().copied().filter_map(held).collect(),
            Taken::Draw => engine.drawn.iter().copied().filter_map(held).collect(),
            Taken::State => engine.state.iter().copied().filter_map(held).collect(),
            Taken::Pass => bound(false),
            Taken::Away => bound(true),
        }
    }

    pub(super) fn take(&mut self, id: usize, path: &Path, taken: Taken) {
        let mut bound = self.kept(taken);
        if matches!(taken, Taken::Draw) && self.watching.told > 0 {
            let shaded = self.watching.shading.iter().take((WATCHED - SHADED) as usize).enumerate();
            bound.extend(shaded.map(|(depth, &shader)| (SHADED + depth as u32, num(shader as f64))));
            let set = self.params(true);
            bound.extend(set);
        }
        if matches!(taken, Taken::Pass) {
            bound.extend(self.params(false));
            if self.home() {
                let mut state = self.kept(Taken::State);
                state.extend(self.params(true));
                let (row, ..) = self.shot_at(id);
                let state = self.holdings.one(state);
                self.keep_shot((row, HOME, STATE), path, state);
            }
        }
        bound.extend((matches!(taken, Taken::Draw) && self.under > 0).then(|| (TESTED, num(1.0))));
        let ranged = self.here().index.ranged.get(&(id as u32)).filter(|_| matches!(taken, Taken::Draw)).copied();
        if let Some(range) = ranged {
            bound.extend(range.exprs().iter().enumerate().map(|(k, &arg)| (WATCHED + k as u32, self.eval(arg))));
        }
        if let Some(&(_, merger, remapper)) = self.watching.runs.get(&id).filter(|_| self.home()) {
            bound.extend(self.watched(merger, remapper));
        }
        let bound = self.holdings.one(bound);
        if matches!(taken, Taken::Draw) && self.composes(id) {
            if !path.when(&self.memo).is_never() {
                self.compose(id, path.surely(&self.memo), (path.when(&self.memo).clone(), bound));
            }
            self.untold(id);
            return;
        }
        if matches!(taken, Taken::Draw) && !path.when(&self.memo).is_never() {
            self.rendering(id);
        }
        if matches!(taken, Taken::Draw) && self.home() && (ranged.is_some() || self.watching.shaded.contains(&id)) {
            let index = &self.program.index;
            let (called, top) = (index.record(self.row, id), index.record(self.row, self.top));
            self.keep_shot((called, HOME, CALLED), path, Holding::default());
            self.keep_shot((top, HOME, id as u32), path, Arc::clone(&bound));
        }
        let at = self.shot_at(id);
        self.keep_shot(at, path, bound);
    }

    fn watched(&self, merger: bool, remapper: bool) -> Vec<(u32, Sym)> {
        let reads = self.watching.reads.iter().enumerate().filter(|(_, &(_, _, spelled))| if spelled { remapper } else { merger });
        reads
            .map(|(k, &(slot, rest, spelled))| {
                let value = slot.map_or_else(|| rest.map_or_else(unknown, num), |slot| self.resolved(slot as u32, &self.values[slot]));
                (WATCHED + k as u32, if spelled { self.spelled(&value) } else { value })
            })
            .collect()
    }

    #[inline(always)]
    fn keep_shot(&mut self, at: (usize, u32, u32), path: &Path, bound: Holding) {
        if at.2 == STATE {
            let (taken, first) = self.earlier.entry((at.0, self.frames == 0)).or_insert_with(|| (self.frames, Vec::new()));
            if *taken == self.frames {
                first.push((path.when(&self.memo).clone(), Arc::clone(&bound)));
            }
        }
        again(self.took.shots.entry(at).or_default(), (path.when(&self.memo).clone(), bound));
    }
}
