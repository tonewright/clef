// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use fx_hash::FxMap;
use xxmi_bound::Holdings;

use super::super::expr::{Expr, Value};
use crate::{Program, Stmt};
use super::super::symbolic::{self, input, num, unknown, Joins, Memo, Sym};
use super::super::{Host, CYCLE, FRAMES};
use xxmi_menu::{Found, Page};
use super::{Clicks, Conditions, Given, Inputs, Shot, When, EARLIER, HOME};

mod beside;
mod bound;
mod call;
mod checked;
mod click;
mod clock;
mod composing;
pub use click::cursor_axis;
mod copied;
mod engine;
mod flags;
mod followed;
mod held;
mod joined;
mod journal;
mod live;
mod looked;
mod mark;
mod path;
mod pictured;
mod ran;
mod rest;
mod pressed;
mod same;
pub(super) mod saved;
mod sets;
mod shots;
mod weigh;

pub(crate) use beside::{away, Beside};
use beside::Cell;
use path::Path;

#[derive(Default)]
pub(super) struct Under<'j> {
    pub(super) pins: Option<&'j crate::filters::Pins>,
    pub(super) joins: Option<&'j Joins>,
}

pub(super) fn run(program: &Program, host: &dyn Host, inputs: &Inputs, given: &Given, beside: Option<Beside<'_>>, under: Under<'_>) -> Conditions {
    work(program, host, inputs, given, beside, under, None).0
}

pub(super) fn clicked(program: &Program, host: &dyn Host, inputs: &Inputs, given: &Given, beside: Option<Beside<'_>>, tables: (&[Clicks], usize, &Page)) -> Option<Found> {
    work(program, host, inputs, given, beside, Under::default(), Some(tables)).1
}

fn work(program: &Program, host: &dyn Host, inputs: &Inputs, given: &Given, beside: Option<Beside<'_>>, Under { pins, joins }: Under<'_>, clicks: Option<(&[Clicks], usize, &Page)>) -> (Conditions, Option<Found>) {
    let index = &program.index;
    let slots = index.names.len();
    let told = program.looks_tested();
    let total = slots + index.bindings.len() + beside.as_ref().map_or(0, |b| b.extra.len()) + usize::from(told.is_some());
    let mut held = vec![false; total];
    let mut domains: Vec<Option<Box<[f64]>>> = vec![None; total];
    let mut named: Vec<String> = index.names.iter().cloned().chain(index.bindings.iter().map(|_| String::new())).chain(beside.iter().flat_map(Beside::named).map(str::to_string)).collect();
    let switch = |name: &str| inputs.switch(name);
    let mut fallback: Vec<Sym> = (0..slots)
        .map(|slot| {
            let name = &index.names[slot];
            let input = || input(slot as u32);
            if let Some(values) = switch(name) {
                held[slot] = true;
                domains[slot] = Some(values.clone().into());
                return input();
            }
            if program.zero[slot] {
                return num(given.starts.get(name).copied().unwrap_or(0.0));
            }
            if let Some(value) = given.variables.get(name) {
                return value.clone();
            }
            match host.variable(name) {
                Some(n) => num(n),
                None if inputs.hosted.contains(name.as_str()) => unknown(),
                None => {
                    held[slot] = true;
                    input()
                }
            }
        })
        .collect();
    // A resource holds itself until a line binds it; a slot holds what the game put there.
    fallback.extend(index.bindings.iter().enumerate().map(|(at, name)| num(crate::unbound(name, at))));
    let extra = beside.as_ref().map_or(&[][..], |b| &b.extra[..]);
    for (at, cell) in extra.iter().enumerate() {
        let here = slots + index.bindings.len() + at;
        fallback.push(match cell {
            Cell::Variable { name: Some(name), .. } if switch(name).is_some() => {
                held[here] = true;
                domains[here] = switch(name).map(|values| values.clone().into());
                input(here as u32)
            }
            Cell::Variable { zero: true, name } => num(name.as_ref().and_then(|name| given.starts.get(name)).copied().unwrap_or(0.0)),
            Cell::Variable { name, .. } => name.as_ref().and_then(|name| given.variables.get(name)).cloned().unwrap_or_else(unknown),
            Cell::Binding(name) => num(crate::unbound(name, index.bindings.len() + at)),
        });
    }
    let look = looked::cell(told, (&mut held, &mut domains), (&mut fallback, &mut named));
    let resting: Vec<bool> = named.iter().map(|name| inputs.resting.contains(name)).collect();
    let hosted: Vec<bool> = named.iter().map(|name| inputs.hosted.contains(name)).collect();
    let framed: Vec<bool> = named.iter().map(|name| inputs.framed.contains(name)).collect();
    let copies: Vec<bool> = named.iter().map(|name| inputs.copies.contains_key(name)).collect();
    copied::answer(&mut named, inputs, (&mut fallback, &mut held, &mut domains));
    let theirs = beside.as_ref().map(Beside::beyond).unwrap_or_default();
    let (places, outside) = held::given(&mut fallback, slots, (program, &theirs), &given.held);
    let away = (0..extra.len()).filter(|&at| matches!(&extra[at], Cell::Binding(name) if xxmi_program::reset_on_entry(name))).map(|at| slots + index.bindings.len() + at);
    let engine: Vec<usize> = index.bindings.iter().enumerate().filter(|(_, name)| xxmi_program::reset_on_entry(name)).map(|(at, _)| slots + at).chain(away).collect();
    let pictured = pictured::cells(program, slots, beside.as_ref());
    let across = beside::across(program, extra);
    let (sets, mut registers) = sets::sets(program, host, (&across, &crate::applied(&across).collect::<Vec<_>>()), slots);
    registers.extend(beside.iter().flat_map(|b| b.held.iter().cloned()));
    let held_at = sets::held_at(registers, &across, slots);
    let beyond: Vec<String> = theirs.into_iter().chain(outside.iter().cloned()).collect();
    let (watching, passes) = shots::watching(program, host, beside.as_ref());
    let composing = composing::Composing::of(program, beside.as_ref());
    let engine = engine::Engine::new(engine, (total, slots, index.bindings.len()), &watching.compute);
    let atom_sets = crate::filters::entry_sets(program, host, pins);
    let pools = xxmi_host::pools::Pools::of(program, host);
    let scratch = named.iter().enumerate().map(|(cell, name)| inputs.scratch.contains(name) && !held[cell] && !resting[cell] && !copies[cell]).collect();
    let memo = Memo::new(named).reaching(super::closed::reach(inputs));
    let memo = match joins {
        Some(joins) => memo.beside(joins),
        None => memo,
    };
    let mut machine = Machine {
        program,
        mark: mark::of(program, host, &atom_sets, &pools),
        pools,
        atom_sets,
        atom_set: 0,
        fallback,
        held,
        resting,
        hosted,
        framed,
        resting_away: false,
        copies,
        scratch,
        ahead: Vec::new(),
        given_up: vec![false; total],
        rests: live::Rests::default(),
        takes_written: inputs.takes_written,
        met_written: false,
        under: 0,
        domains,
        values: vec![None; total],
        journal: Vec::new(),
        forks: xxmi_logic::forks::Forks::default(),
        flags: xxmi_logic::flags::Flags::default(),
        stamps: vec![0; total],
        stamp: 0,
        row: 0,
        parted: false,
        savers: FxMap::default(),
        passes_wrote: super::Wrote::default(),
        ran: FxMap::default(),
        reached: vec![false; program.sections.len()],
        memo,
        spare: Vec::new(),
        holdings: Holdings::default(),
        slots: Vec::new(),
        engine,
        pictured,
        look,
        held_at,
        positions: index.bindings.iter().position(|name| super::positions(name)).map(|at| slots + at),
        sets,
        shots: FxMap::default(),
        watching,
        composing,
        frames: 0,
        rested: Vec::new(),
        pressing: false,
        click: None,
        at: beside.as_ref().map_or(0, |b| b.home),
        top: 0,
        checks: checked::Checking::default(),
        beside,
    };
    let root = Path::root();
    machine.flagged();

    machine.constants(&root);
    machine.lay_rest(&given.variables);
    let mut ran = std::mem::take(&mut machine.ran);
    let constants = std::mem::take(&mut machine.shots);
    let sections: Vec<(usize, bool)> = super::super::order(&[program], &[host], false).into_iter().map(|(_, at, certain)| (at, certain)).collect();
    let mut history = vec![machine.values.clone()];
    // What each of the last frames marked, so the frames that come to rest are
    // the ones kept rather than frames run again to record them.
    let mut recent: Vec<(FxMap<usize, When>, Vec<bool>)> = Vec::new();
    let mut length = None;
    for round in 0..2 * FRAMES {
        if round == FRAMES && !machine.widen(&history[history.len().saturating_sub(2)]) {
            break;
        }
        machine.frames += 1;
        machine.holdings.sweep();
        machine.frame(&sections);
        // Sized as the last frame was: a frame marks what the one before it did, and a map grown from nothing each frame
        // was a run's largest allocation.
        let marked = FxMap::with_capacity_and_hasher(machine.ran.len(), Default::default());
        recent.push((std::mem::replace(&mut machine.ran, marked), std::mem::replace(&mut machine.reached, vec![false; program.sections.len()])));
        if recent.len() > CYCLE {
            recent.remove(0);
        }
        match history.iter().rev().position(|h| *h == machine.values) {
            Some(back) => {
                length = Some(back + 1);
                break;
            }
            None => {
                history.push(machine.values.clone());
                if history.len() > CYCLE {
                    history.remove(0);
                }
            }
        }
    }
    let mut reached = vec![false; program.sections.len()];
    for (marks, seen) in recent.iter().rev().take(length.unwrap_or(1)) {
        for (&at, when) in marks {
            let joined = ran.get(&at).map_or_else(|| when.clone(), |had| had.or(when));
            ran.insert(at, joined);
        }
        reached.iter_mut().zip(seen).for_each(|(r, s)| *r |= s);
    }
    machine.ran = ran;
    // The frames that came to rest, and nothing older: a draw one of them no longer reaches is not drawn.
    let resting = machine.frames.saturating_sub(length.unwrap_or(1) as u32);
    machine.shots.retain(|&(_, q, kind), taken| {
        taken.retain(|(frame, _)| (q, kind) == (HOME, EARLIER) || *frame > resting);
        !taken.is_empty()
    });
    for (at, taken) in constants {
        machine.shots.entry(at).or_default().extend(taken);
    }
    let composes = machine.composed();
    machine.row = index.rows;
    for (at, section) in program.sections.iter().enumerate() {
        if section.shows && !reached[at] {
            machine.atom_set = crate::set_of(program, at, machine.atom_sets.len());
            machine.parted = section.range().is_some();
            machine.enter();
            machine.journal.clear();
            machine.flags.begin();
            machine.entered(at, &root);
            machine.flags.end(&mut machine.values);
            let mut written = machine.undo(0);
            written.clear();
            machine.spare.push(written);
        }
    }

    if let Some((tables, home, page)) = clicks {
        machine.shown(host);
        return (Conditions::none(), machine.clicks(tables, (home, page), &sections, ["window_width", "window_height"].map(|name| host.atom(name))));
    }

    machine.holdings = Holdings::default();
    let swaps = checked::unnamed(program, &mut machine.ran, &mut machine.shots);
    let fallen = |slot: usize| {
        let name = copied::answered(inputs, &index.names[slot]);
        inputs.hosted.contains(name.as_str())
            || inputs.watching.contains(name)
            || (!program.zero[slot] && !inputs.values.contains_key(name))
    };
    let mut claimed = vec![false; slots];
    program.overrides().for_each(|(_, section)| xxmi_program::written(&section.body, &mut |slot| claimed[slot] = true));
    let detects = |slot: usize| {
        let name = copied::answered(inputs, &index.names[slot]);
        let slot = index.slots.get(name).map_or(slot, |&from| from);
        claimed.get(slot).copied().unwrap_or(false) && (inputs.watching.contains(name) || !inputs.values.contains_key(name))
    };
    let pressed = machine.pressed(&|slot| fallen(slot) || detects(slot), &detects);

    let mut anywhere: FxMap<usize, When> = FxMap::default();
    for (&at, when) in &machine.ran {
        let id = at % index.statements.max(1);
        let joined = anywhere.get(&id).map_or_else(|| when.clone(), |had| had.or(when));
        anywhere.insert(id, joined);
    }
    let rested = if machine.rested.is_empty() { &history } else { &machine.rested };
    let frames = length.map(|n| &rested[rested.len() - n..]);
    let rest = super::exported::exported(program, frames, (&machine.held, machine.memo.names()), inputs);
    let held = held::rest(&places, &outside, slots, frames);
    let holds = given.held.iter().map(|(name, holds)| (name.clone(), holds.clone())).chain(held.clone()).collect();
    let given_up = machine.given_up();
    let (shots, away, merged_away) = shots::apart(machine.shots);
    let conditions = Conditions {
        index: Arc::clone(index),
        ran: machine.ran,
        anywhere,
        steady: length.is_some(),
        unconditioned: false,
        met_written: machine.met_written,
        binds: Vec::new(),
        pressed,
        shots,
        away,
        merged_away,
        composes,
        passes,
        shaders: machine.watching.shaders,
        inputs: if machine.watching.named.is_empty() { Vec::new() } else { machine.memo.into_names() },
        params: machine.watching.named,
        rest,
        held,
        holds,
        beyond,
        pictures: program.picture_filters().to_vec(),
        swaps,
        expanded: Default::default(),
        given_up,
        savers: machine.savers,
        passes_wrote: machine.passes_wrote,
        merged: FxMap::default(),
    }
    .classified(host)
    .merged(host, &machine.pools);
    (conditions, None)
}

struct Machine<'a> {
    program: &'a Program,
    /// The atoms' values with no part entered, then in each part's draw by the order of `Program::ranges`.
    atom_sets: Vec<Vec<Value>>,
    atom_set: usize,
    mark: Option<mark::Mark>,
    pools: xxmi_host::pools::Pools,
    /// What a slot reads as before anything writes it: an input as itself.
    fallback: Vec<Sym>,
    /// Inputs, which no statement writes.
    held: Vec<bool>,
    resting: Vec<bool>,
    hosted: Vec<bool>,
    framed: Vec<bool>,
    resting_away: bool,
    copies: Vec<bool>,
    scratch: Vec<bool>,
    ahead: Vec<live::Ahead<'a>>,
    given_up: Vec<bool>,
    rests: live::Rests,
    takes_written: bool,
    met_written: bool,
    under: u32,
    domains: Vec<Option<Box<[f64]>>>,
    values: Vec<Option<Sym>>,
    /// Every write, with what the slot held before, so a way through a branch can be taken back.
    journal: Vec<(u32, Option<Sym>)>,
    forks: xxmi_logic::forks::Forks<Option<Sym>>,
    flags: xxmi_logic::flags::Flags,
    stamps: Vec<u32>,
    stamp: u32,
    row: usize,
    parted: bool,
    savers: FxMap<usize, super::Saver>,
    passes_wrote: super::Wrote,
    ran: FxMap<usize, When>,
    reached: Vec<bool>,
    memo: Memo,
    /// Buffers a split or an undo hands back, taken again by the next: a run makes hundreds of thousands of each.
    spare: Vec<Vec<(u32, Option<Sym>)>>,
    slots: Vec<Vec<u32>>,
    /// The positions of the slots the game binds, which every entry starts from afresh.
    engine: engine::Engine,
    pictured: xxmi_program::PictureCells,
    look: Option<u32>,
    held_at: sets::HeldAt,
    positions: Option<usize>,
    sets: sets::Sets,
    /// Every draw's shots, each with the frame that took it: one table for the whole run, a frame replacing what
    /// the frames before it left rather than a table built and dropped per frame.
    shots: FxMap<(usize, u32, u32), Vec<(u32, Shot)>>,
    holdings: Holdings,
    watching: shots::Watching,
    composing: composing::Composing,
    /// Frames run so far; 0 while `[Constants]` runs.
    frames: u32,
    rested: Vec<Vec<Option<Sym>>>,
    pressing: bool,
    click: Option<Box<click::Click<'a>>>,
    beside: Option<Beside<'a>>,
    at: usize,
    top: usize,
    checks: checked::Checking,
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Pre,
    Post,
}

type Arms = [(Option<Expr>, Vec<Stmt>)];

impl<'a> Machine<'a> {
    fn frame(&mut self, sections: &[(usize, bool)]) {
        let root = Path::root();
        self.presents_away(&root);
        for &(at, certain) in sections {
            self.row = self.program.index.entries[at].unwrap_or(0);
            self.parted = self.program.sections[at].range().is_some();
            self.atom_set = crate::set_of(self.program, at, self.atom_sets.len());
            self.enter();
            self.forget_watched();
            self.journal.clear();
            self.flags.begin();
            self.watching.window.end();
            self.entered(at, &root);
            self.followed(at, &root);
            self.flags.end(&mut self.values);
            if !certain {
                let mut written = self.undo(0);
                for (slot, after) in written.drain(..) {
                    // A resource is written by whichever of these the game does draw, and keeps what it was given: a
                    // callback on a compute pass is exactly such a section, and it is what fills a shape-keyed buffer.
                    if self.binding(slot as usize).is_some() {
                        self.values[slot as usize] = after;
                        continue;
                    }
                    let before = self.values[slot as usize].clone();
                    let kept = self.copies[slot as usize] || self.resolved(slot, &before) == self.resolved(slot, &after);
                    self.values[slot as usize] = if kept { before } else { Some(unknown()) };
                }
                self.spare.push(written);
            }
        }
    }

    fn exec(&mut self, body: &'a [Stmt], phase: Phase, path: &Path, depth: usize) {
        self.ahead.push(live::Ahead::Lines { q: self.at, body, next: 0, post: phase == Phase::Post });
        self.lines(body, phase, path, depth);
        self.ahead.pop();
    }

    fn lines(&mut self, body: &'a [Stmt], phase: Phase, path: &Path, depth: usize) {
        for (at, stmt) in body.iter().enumerate() {
            if stmt.post().is_some_and(|post| post != (phase == Phase::Post)) {
                continue;
            }
            self.passing_to(at + 1);
            match stmt {
                Stmt::If(arms) => self.branch(arms, phase, path, depth),
                Stmt::Set { slot, value, id, .. } => {
                    self.mark(*id, path);
                    let slot = self.cell(*slot);
                    if !self.decides(slot) || (self.hosted[slot] && self.resting_away) {
                        continue;
                    }
                    let began = self.began(slot, *value);
                    let step = self.resting[slot] && began.is_none() && !value.is_some_and(|v| v.number(&self.here().nodes).is_some());
                    let (sets, step) = match &self.click {
                        Some(click) => (click.sets(self.running(), *id), false),
                        None => (self.pressing, step),
                    };
                    let copied = self.copies[slot] && value.is_some_and(|v| v.variable(&self.here().nodes).is_some());
                    if (!self.held[slot] || sets || copied) && !step {
                        let (set, past) = self.memo.weighed(|| value.map_or_else(unknown, |v| began.unwrap_or_else(|| self.tested(v))));
                        self.given_up[slot] |= past;
                        let set = if self.watching.params.iter().any(|one| one.cell == slot) { set } else { symbolic::worked(set) };
                        if self.click.is_some() {
                            self.computed(slot, *value, &set);
                        }
                        let set = self.weigh(slot, set);
                        if self.click.is_none() && !self.pressing {
                            self.flags.write(slot as u32, self.journal.len(), value.is_some_and(|v| v.number(&self.here().nodes).is_some()));
                        }
                        self.assign(slot, Some(set));
                    }
                }
                Stmt::Run { to, id, .. } => {
                    let part = stmt.half(phase == Phase::Post).map(|post| if post { Phase::Post } else { Phase::Pre });
                    self.run_list(*to, *id, (path, depth), part);
                }
                Stmt::Dispatch { id, .. } => self.dispatched(*id, path),
                Stmt::Check { target, id, .. } => {
                    self.mark(*id, path);
                    self.check(*target, phase, path, depth);
                }
                Stmt::Line { id, draws, .. } => {
                    self.mark(*id, path);
                    if *draws {
                        self.drawn(*id, path);
                    }
                }
                Stmt::Picture { .. } | Stmt::Snapshot { .. } => self.pictured(stmt),
                Stmt::Bind { to, from, unless_null, .. } => self.bind(*to, from, *unless_null),
            }
        }
    }

    /// Every slot the game binds back to what the game bound, as the loader finds them on entering an override.
    fn enter(&mut self) {
        for &slot in &self.engine.all {
            self.values[slot] = None;
        }
        self.forks.clear();
        self.picture_entered();
    }

    fn resolved(&self, slot: u32, value: &Option<Sym>) -> Sym {
        value.clone().unwrap_or_else(|| self.fallback[slot as usize].clone())
    }

    fn spelled(&self, value: &Sym) -> Sym {
        let domain = |slot: u32| self.domains[slot as usize].as_deref();
        symbolic::spelled(value, &domain, &self.memo)
    }

    fn eval(&self, expr: Expr) -> Sym {
        let look = |slot: usize| {
            let cell = self.cell(slot);
            self.resolved(cell as u32, &self.values[cell])
        };
        let domain = |slot: u32| self.domains[slot as usize].as_deref();
        let atoms = self.unmarked(&look, self.home()).unwrap_or_else(|| self.atoms());
        let kept = |slot: usize| symbolic::keyword(self.here().index.atoms.get(slot)?, if let Some(Value::Num(n)) = atoms.get(slot) { Some(*n) } else { None });
        let named = |slot| self.read_back(slot).or_else(|| self.pointed(slot)).or_else(|| kept(slot)).or_else(|| self.same(slot)).or_else(|| self.held_read(slot)).or_else(|| self.emptied(slot)).or_else(|| self.made(slot)).or_else(|| crate::filters::sighted(self.here(), atoms, slot)).or_else(|| self.looked(atoms, slot));
        symbolic::eval_named(&self.here().nodes, expr, &look, (atoms, &named), &domain, &self.memo)
    }

    fn guard(&self, expr: Expr, fallen: &dyn Fn(usize) -> bool) -> Sym {
        let look = |slot: usize| self.values[slot].clone().unwrap_or_else(|| self.fallback[slot].clone());
        let domain = |slot: u32| self.domains[slot as usize].as_deref();
        symbolic::guard(&self.program.nodes, expr, &look, self.unmarked(&look, true).unwrap_or(&self.atom_sets[self.atom_set]), &domain, &self.memo, fallen)
    }
}
