// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;
use std::sync::Arc;

use fx_hash::FxMap;

use xxmi_eval::{Host, Program, Source, Stmt, Value, CYCLE, DEPTH, FRAMES, NULL};
use xxmi_logic::expr;

use super::{Bound, Rests, Settled};

type Ways = BTreeMap<usize, Vec<Vec<(u32, Bound)>>>;
type Crossed = Vec<(usize, usize, usize, bool)>;
type Values = Vec<Option<Value>>;

mod checked;
mod clicked;
mod lanes;
mod pictured;
mod wired;

pub(crate) use clicked::clicked;
pub(crate) use lanes::{replayed, warmed, Frame, Heard, Ran, Slot, Warm};
pub(crate) use wired::{clicking, column, replaying, wired, Column, Wired};

pub(super) fn run_wired(wiring: (&Wired, &[&Column]), programs: &[&Program], hosts: &[&dyn Host], pinned: &[&BTreeMap<String, f64>], reversed: bool) -> Vec<Settled> {
    let mut machine = start(wiring, programs, hosts, pinned);
    let sections = xxmi_eval::order(programs, hosts, reversed);
    let present = present(programs, &sections);
    let (steady, rests) = match machine.rest(&sections, present) {
        Ok(()) => (true, None),
        Err(last) => (false, machine.clone().resting(&last, (&sections, present))),
    };
    machine.settled(steady, rests)
}

fn present(programs: &[&Program], sections: &[(usize, usize, bool)]) -> usize {
    sections.len() - programs.iter().filter(|program| program.section("present").is_some()).count()
}

fn atoms_of<'a>(columns: &[&'a Column], programs: usize) -> Vec<Vec<&'a [Vec<Value>]>> {
    (0..programs).map(|home| columns.iter().map(|column| column[home].as_slice()).collect()).collect()
}

fn start<'a>((wired, columns): (&'a Wired, &[&'a Column]), programs: &'a [&'a Program], hosts: &[&dyn Host], pinned: &[&BTreeMap<String, f64>]) -> Machine<'a> {
    let Wired { elsewhere, lines, together, map, count, word, words, unbound, cells, own, engine, pictured, record, parameters } = wired;
    let (together, count, words, record) = (*together, *count, *words, *record);
    let mut fallback: Vec<Option<Value>> = vec![None; count];
    let mut zero = vec![false; count];
    let mut held = vec![false; count];
    let mut values = vec![None; count];
    for (p, program) in programs.iter().enumerate() {
        for (slot, name) in program.index.names.iter().enumerate() {
            let gid = map[p][slot];
            zero[gid] |= program.zero[slot];
            let Some(said) = (!zero[gid]).then(|| hosts[p].variable(name)).flatten().map(Value::Num) else { continue };
            fallback[gid] = match fallback[gid] {
                Some(had) if had != said => Some(Value::Unknown),
                had => had.or(Some(said)),
            };
        }
        for (name, value) in pinned[p] {
            if let Some(&slot) = program.index.slots.get(name) {
                held[map[p][slot]] = true;
                values[map[p][slot]] = Some(Value::Num(*value));
            }
        }
    }
    let mut machine = Machine {
        programs,
        parameters,
        elsewhere,
        lines,
        together,
        map,
        held,
        fallback: fallback.into_iter().zip(&zero).map(|(f, &zero)| if zero { Value::Num(0.0) } else { f.unwrap_or(Value::Unknown) }).collect(),
        felt: values.clone(),
        values,
        atoms: atoms_of(columns, programs.len()),
        set: 0,
        bound: vec![None; if record { unbound.len() } else { 0 }],
        unbound,
        cells,
        own,
        engine,
        pictured,
        record,
        drawn: vec![Ways::new(); programs.len()],
        crossed: vec![Crossed::new(); programs.len()],
        sure: vec![0; words],
        seen: vec![0; words],
        word,
        log: Vec::new(),
        stamp: Vec::new(),
        epoch: 0,
        pressing: false,
        home: 0,
        at: 0,
        row: 0,
        doubt: 0,
        heard: Heard::default(),
        identities: pinned.iter().map(|pinned| pinned.iter().filter(|(name, _)| xxmi_eval::is_identity(name)).map(|(name, value)| (name.clone(), *value as u32)).collect()).collect(),
        entry: None,
        checking: 0,
        this: None,
    };
    for (p, program) in programs.iter().enumerate() {
        if let Some(at) = program.section("constants") {
            (machine.home, machine.at, machine.row) = (p, p, program.index.entries[at].unwrap_or(0));
            machine.call(at, 0);
        }
    }
    machine
}

impl Machine<'_> {
    fn rest(&mut self, sections: &[(usize, usize, bool)], present: usize) -> Result<(), Vec<Values>> {
        let mut history = vec![self.values.clone()];
        for _ in 0..FRAMES {
            self.frame(sections, present);
            let Some(back) = history.iter().rev().position(|h| *h == self.values) else {
                history.push(self.values.clone());
                if history.len() > CYCLE {
                    history.remove(0);
                }
                continue;
            };
            let (mut sure, mut seen, mut values, mut felt) = (self.sure.clone(), self.seen.clone(), self.values.clone(), self.felt.clone());
            let (mut drawn, mut crossed) = (taken(&mut self.drawn), taken(&mut self.crossed));
            for _ in 0..back {
                self.frame(sections, present);
                sure.iter_mut().zip(&self.sure).for_each(|(s, m)| *s &= m);
                seen.iter_mut().zip(&self.seen).for_each(|(s, m)| *s |= m);
                join(&mut values, &self.values);
                join(&mut felt, &self.felt);
                for (had, ways) in drawn.iter_mut().zip(taken(&mut self.drawn)) {
                    for (at, ways) in ways {
                        let had = had.entry(at).or_default();
                        had.extend(ways.into_iter().filter(|way| !had.contains(way)).collect::<Vec<_>>());
                    }
                }
                for (had, more) in crossed.iter_mut().zip(taken(&mut self.crossed)) {
                    meet(had, more);
                }
            }
            (self.sure, self.seen, self.values, self.felt, self.drawn, self.crossed) = (sure, seen, values, felt, drawn, crossed);
            return Ok(());
        }
        Err(history)
    }

    // Unknown covers every value a count comes to, and an unknown condition takes both ways, so a frame that then changes
    // nothing holds for every later one: a number left is at rest however long the count runs.
    fn resting(mut self, last: &[Values], (sections, present): (&[(usize, usize, bool)], usize)) -> Option<Rests> {
        for (cell, value) in self.values.iter_mut().enumerate() {
            if last.iter().any(|had| had[cell] != *value) {
                *value = Some(Value::Unknown);
            }
        }
        self.rest(sections, present).ok().map(|()| Rests { values: self.values, felt: self.felt })
    }

    fn settled(self, steady: bool, mut rests: Option<Rests>) -> Vec<Settled> {
        let Machine { programs, together, map, mut values, mut felt, sure, seen, word, drawn, crossed, .. } = self;
        let bits = |all: &[u64], p: usize| all[word[p]..word[p + 1]].to_vec();
        let each = map.iter().enumerate().map(|(p, map)| (map, bits(&sure, p), bits(&seen, p))).zip(drawn).zip(crossed);
        programs
            .iter()
            .zip(each)
            .map(|(program, (((map, sure, seen), drawn), crossed))| Settled {
                steady,
                order_dependent: false,
                guessed: false,
                rests: if together { rests.as_ref().map(|rests| rests.of(map)) } else { rests.take() },
                values: if together { map.iter().map(|&gid| values[gid]).collect() } else { std::mem::take(&mut values) },
                felt: if together { map.iter().map(|&gid| felt[gid]).collect() } else { std::mem::take(&mut felt) },
                felt_back: Vec::new(),
                sure,
                seen,
                drawn,
                crossed,
                index: Arc::clone(&program.index),
            })
            .collect()
    }
}

fn taken<T: Default>(each: &mut [T]) -> Vec<T> {
    each.iter_mut().map(std::mem::take).collect()
}

fn meet(had: &mut Crossed, more: Crossed) {
    let same = |a: &(usize, usize, usize, bool), b: &(usize, usize, usize, bool)| (a.0, a.1, a.2) == (b.0, b.1, b.2);
    for one in had.iter_mut() {
        one.3 &= more.iter().any(|m| same(m, one) && m.3);
    }
    for one in more {
        if !had.iter().any(|h| same(h, &one)) {
            had.push((one.0, one.1, one.2, false));
        }
    }
}

#[derive(Clone)]
struct Machine<'a> {
    programs: &'a [&'a Program],
    parameters: &'a [Vec<Option<usize>>],
    elsewhere: &'a [xxmi_eval::Reach],
    lines: &'a [Vec<usize>],
    together: bool,
    map: &'a [Vec<usize>],
    held: Vec<bool>,
    fallback: Vec<Value>,
    values: Vec<Option<Value>>,
    /// What the variables held once the last frame's overrides and `[Present]` lines had run and its `post` lines had not.
    felt: Vec<Option<Value>>,
    /// By the program entered, each program's atoms with no part entered, then in each of its parts' draws.
    atoms: Vec<Vec<&'a [Vec<Value>]>>,
    set: usize,
    bound: Vec<Option<Value>>,
    unbound: &'a [Value],
    cells: &'a [Vec<usize>],
    own: &'a [FxMap<usize, u32>],
    engine: &'a [Vec<(u32, usize)>],
    pictured: &'a xxmi_eval::PictureCells,
    record: bool,
    drawn: Vec<Ways>,
    crossed: Vec<Crossed>,
    sure: Vec<u64>,
    seen: Vec<u64>,
    word: &'a [usize],
    log: Vec<(usize, Option<Value>)>,
    stamp: Vec<u32>,
    epoch: u32,
    pressing: bool,
    home: usize,
    at: usize,
    row: usize,
    doubt: usize,
    heard: Heard,
    identities: Vec<FxMap<String, u32>>,
    entry: Option<xxmi_eval::Range>,
    checking: u32,
    this: Option<usize>,
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Pre,
    Post,
}

impl Machine<'_> {
    /// Every `[Present]` is one list the loader merged across the files, so each one's `pre` lines run before any
    /// one's `post` lines: an ini's `post $active = 0` has not yet run when the next ini's `[Present]` reads it.
    fn frame(&mut self, sections: &[(usize, usize, bool)], present: usize) {
        self.sure.fill(0);
        self.seen.fill(0);
        self.drawn.iter_mut().for_each(BTreeMap::clear);
        self.crossed.iter_mut().for_each(Vec::clear);
        for &(p, at, certain) in &sections[..present] {
            self.enter(p, at, true);
            if certain {
                self.call(at, 0);
            } else {
                let mark = self.log.len();
                self.doubt += 1;
                self.call(at, 0);
                self.doubt -= 1;
                self.rejoin(mark, &[]);
            }
        }
        for phase in [Phase::Pre, Phase::Post] {
            if phase == Phase::Post {
                self.felt.clone_from(&self.values);
            }
            for &(p, at, _) in &sections[present..] {
                self.enter(p, at, phase == Phase::Pre);
                self.part(at, phase, 0);
            }
        }
    }

    fn enter(&mut self, p: usize, at: usize, fresh: bool) {
        (self.home, self.at, self.row) = (p, p, self.programs[p].index.entries[at].unwrap_or(0));
        self.set = xxmi_eval::set_of(self.programs[p], at, self.atoms[p][p].len());
        self.entry = self.programs[p].sections[at].range();
        if fresh {
            for &(_, cell) in &self.engine[p] {
                self.bound[cell] = None;
            }
            self.picture_entered();
        }
    }

    fn get(&self, cell: usize) -> Option<Value> {
        match cell.checked_sub(self.values.len()) {
            None => self.values[cell],
            Some(at) => self.bound[at],
        }
    }

    fn put(&mut self, cell: usize, value: Option<Value>) {
        let held = match cell.checked_sub(self.values.len()) {
            None => &mut self.values[cell],
            Some(at) => &mut self.bound[at],
        };
        if *held == value {
            return;
        }
        let old = std::mem::replace(held, value);
        if self.doubt > 0 {
            self.log.push((cell, old));
        }
    }

    fn undo(&mut self, mark: usize) {
        while self.log.len() > mark {
            let (cell, old) = self.log.pop().expect("above the mark");
            match cell.checked_sub(self.values.len()) {
                None => self.values[cell] = old,
                Some(at) => self.bound[at] = old,
            }
        }
    }

    fn rejoin(&mut self, mark: usize, arm: &[(usize, Option<Value>)]) {
        self.epoch += 1;
        if self.stamp.len() < self.values.len() + self.bound.len() {
            self.stamp = vec![0; self.values.len() + self.bound.len()];
        }
        let end = self.log.len();
        for &(cell, value) in arm {
            self.stamp[cell] = self.epoch;
            if self.get(cell) != value {
                self.put(cell, Some(Value::Unknown));
            }
        }
        for at in mark..end {
            let (cell, before) = self.log[at];
            if self.stamp[cell] == self.epoch {
                continue;
            }
            self.stamp[cell] = self.epoch;
            if self.get(cell) != before {
                self.put(cell, Some(Value::Unknown));
            }
        }
        if self.doubt == 0 {
            self.log.clear();
        }
    }

    fn call(&mut self, at: usize, depth: usize) {
        self.part(at, Phase::Pre, depth);
        self.part(at, Phase::Post, depth);
    }

    fn part(&mut self, at: usize, phase: Phase, depth: usize) {
        let section = &self.programs[self.at].sections[at];
        if phase == Phase::Pre {
            for &slot in &section.locals {
                let gid = self.gid(slot);
                self.put(gid, None);
            }
        }
        self.exec(&section.body, phase, depth);
    }

    fn exec(&mut self, body: &[Stmt], phase: Phase, depth: usize) {
        for stmt in body {
            if stmt.post().is_some_and(|post| post != (phase == Phase::Post)) {
                continue;
            }
            match stmt {
                Stmt::If(arms) => self.branch(arms, phase, depth),
                Stmt::Set { slot, value, id, .. } => {
                    self.mark(*id);
                    if self.checking > 0 && !self.programs[self.at].checks.decides(*slot) {
                        continue;
                    }
                    let value = value.as_ref().map_or(Value::Unknown, |v| self.eval(*v));
                    let gid = self.gid(*slot);
                    if self.pressing {
                        self.held[gid] = false;
                    }
                    if !self.held[gid] {
                        self.put(gid, Some(value));
                    }
                }
                Stmt::Run { to, id, .. } => {
                    self.mark(*id);
                    if depth >= DEPTH {
                        continue;
                    }
                    let target = to.map(|at| (self.at, at)).or_else(|| self.elsewhere.get(self.at).and_then(|reach| reach.runs.get(id)).copied());
                    if let Some((q, at)) = target {
                        let back = std::mem::replace(&mut self.at, q);
                        match stmt.half(phase == Phase::Post) {
                            Some(post) => self.part(at, if post { Phase::Post } else { Phase::Pre }, depth + 1),
                            None => self.call(at, depth + 1),
                        }
                        self.at = back;
                    }
                }
                Stmt::Dispatch { id, .. } => {
                    self.mark(*id);
                    self.hear(*id);
                }
                Stmt::Check { target, id, .. } => {
                    self.mark(*id);
                    self.check(*target, phase, depth);
                }
                Stmt::Line { id, draws, .. } => {
                    self.mark(*id);
                    if *draws && self.record && self.checking == 0 {
                        self.shoot(*id);
                    }
                }
                Stmt::Bind { .. } | Stmt::Picture { .. } | Stmt::Snapshot { .. } if !self.record => {}
                Stmt::Picture { filter, from, .. } => {
                    let cells = &self.cells[self.at];
                    self.picture(cells[*filter as usize], from.map(|from| cells[from as usize]));
                }
                Stmt::Snapshot { restore: false, .. } => self.snapshot(),
                Stmt::Snapshot { restore: true, .. } => self.restore(),
                Stmt::Bind { to, from, unless_null, .. } => {
                    let Some(target) = self.target_of(*to) else { continue };
                    let cells = &self.cells[self.at];
                    let value = match from {
                        Source::Null => Value::Num(NULL),
                        Source::Binding(at) => self.bound[cells[*at as usize]].unwrap_or(self.unbound[cells[*at as usize]]),
                        Source::Own => self.unbound[target],
                        Source::Written { .. } | Source::Pool(_) => continue,
                    };
                    if !(*unless_null && value == Value::Num(NULL)) {
                        self.put(self.values.len() + target, Some(value));
                    }
                }
            }
        }
    }

    fn shoot(&mut self, id: usize) {
        if self.at != self.home {
            let one = (self.row, self.at, self.lines[self.at][id], self.doubt == 0);
            let had = &mut self.crossed[self.home];
            match had.iter_mut().find(|h| (h.0, h.1, h.2) == (one.0, one.1, one.2)) {
                Some(h) => h.3 |= one.3,
                None => had.push(one),
            }
            return;
        }
        let p = self.at;
        let way: Vec<(u32, Bound)> = self.engine[p]
            .iter()
            .filter_map(|&(slot, cell)| {
                let bound = match self.bound[cell]? {
                    Value::Num(n) if n == NULL => Bound::Null,
                    Value::Num(n) if xxmi_eval::is_game(n) => Bound::Game,
                    Value::Num(n) => xxmi_eval::standing(n).and_then(|at| self.own[p].get(&at)).map_or(Bound::Unknown, |&at| Bound::Resource(at)),
                    _ => Bound::Unknown,
                };
                Some((slot, bound))
            })
            .collect();
        let at = self.row * self.programs[p].index.statements + id;
        let had = self.drawn[p].entry(at).or_default();
        if !had.contains(&way) {
            had.push(way);
        }
    }

    fn mark(&mut self, id: usize) {
        if self.at != self.home || self.checking > 0 {
            return;
        }
        let at = self.row * self.programs[self.at].index.statements + id;
        let word = self.word[self.at] + at / 64;
        self.seen[word] |= 1 << (at % 64);
        if self.doubt == 0 {
            self.sure[word] |= 1 << (at % 64);
        }
    }

    /// **An unknown condition takes both ways.** The arm runs and so does the rest of the chain, each from the same state,
    /// and a variable they leave different is unknown after; taking the arm alone can switch a whole mod off.
    fn branch(&mut self, arms: &[(Option<expr::Expr>, Vec<Stmt>)], phase: Phase, depth: usize) {
        for (at, (condition, body)) in arms.iter().enumerate() {
            let truth = match condition {
                None => Some(true),
                Some(condition) => self.eval(*condition).truth(),
            };
            match truth {
                Some(true) => return self.exec(body, phase, depth),
                Some(false) => continue,
                None => {
                    let mark = self.log.len();
                    self.doubt += 1;
                    self.exec(body, phase, depth);
                    let taken: Vec<(usize, Option<Value>)> = self.log[mark..].iter().map(|&(cell, _)| (cell, self.get(cell))).collect();
                    self.undo(mark);
                    self.branch(&arms[at + 1..], phase, depth);
                    self.doubt -= 1;
                    self.rejoin(mark, &taken);
                    return;
                }
            }
        }
    }

    fn gid(&self, slot: usize) -> usize {
        match self.together {
            true => self.map[self.at][slot],
            false => slot,
        }
    }

    fn eval(&self, expr: expr::Expr) -> Value {
        let sets = &self.atoms[self.home][self.at];
        let (nodes, atoms) = (&self.programs[self.at].nodes, &sets[self.set.min(sets.len() - 1)]);
        let look = |slot: usize| {
            let gid = self.gid(slot);
            self.values[gid].unwrap_or(self.fallback[gid])
        };
        let params = self.parameters.get(self.at);
        expr::eval_named(nodes, expr, &look, (atoms, &|atom| params.and_then(|params| params[atom]).map(look)))
    }
}

fn join(into: &mut [Option<Value>], other: &[Option<Value>]) {
    for (mine, theirs) in into.iter_mut().zip(other) {
        if *mine != *theirs {
            *mine = Some(Value::Unknown);
        }
    }
}

#[cfg(test)]
mod tests;
