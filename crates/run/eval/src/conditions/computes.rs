// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The passes of a mod's own, run when the loader entered a section, with what each register held for them: what a
//! reader of such a pass reads its tables and its output by, never by the pass's name or its lines.

use std::collections::{BTreeMap, BTreeSet};

use fx_hash::{FxMap, FxSet};
use xxmi_logic::Rows;
use xxmi_syntax::{Register, Stage};

use xxmi_logic::{symbolic::{Leaf, Sym}};
use super::{Binding, Conditions, Param, Run, EARLIER, HOME, STATE, When};

/// A pass of the mod's own a list of another ini ran for a section's entry: that ini, the pass's section in it, and what
/// each way to it held.
#[derive(Debug, Clone, PartialEq)]
pub struct Away<'a> {
    pub program: usize,
    pub section: usize,
    pub bound: Vec<Vec<(&'a str, &'a str)>>,
    /// When each of `bound` is the way it ran.
    pub when: Vec<When>,
    /// The ini parameters each of `bound` ran with, as the loader model read them, one taking several values unknown.
    pub params: Vec<Vec<(&'a str, Rows<Param<'a>>)>>,
    /// What each register held on each of `bound` that is no resource: the game's bones saved, nothing, or unknown.
    pub others: Vec<Vec<(&'a str, Binding<'a>)>>,
    /// Each register of `bound` the pass writes, once ([`xxmi_program::Writes`]).
    pub writes: Vec<&'a str>,
}

/// A pass of the mod's own a section's entry ran: its section, lowercased, and each register's resource every way
/// it ran, the register as the program names it.
#[derive(Debug, Clone, PartialEq)]
pub struct Computed<'a> {
    pub pass: &'a str,
    /// The `run` statement that ran it, as a draw's [`super::Run::wrote`] names the pass that wrote what it binds.
    pub run: usize,
    pub bound: Vec<(&'a str, &'a str)>,
    /// Each way it ran: when, and what each register held on it.
    pub ways: Vec<(When, Vec<(&'a str, &'a str)>)>,
    /// The ini parameters each of `ways` ran with, as the loader model read them, each by condition.
    pub params: Vec<Vec<(&'a str, Rows<Param<'a>>)>>,
    /// What each register held on each of `ways` that is no resource: the game's bones saved, nothing, or unknown.
    pub others: Vec<Vec<(&'a str, Binding<'a>)>>,
    /// Each register of `bound` the pass writes, once ([`xxmi_program::Writes`]).
    pub writes: Vec<&'a str>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Slots {
    pub(crate) runs: xxmi_program::Runs,
    away: FxMap<u32, xxmi_program::Runs>,
}

impl Slots {
    pub(crate) fn of(programs: &[&xxmi_program::Program], reach: &[xxmi_program::Reach], at: usize, away: &FxMap<(usize, u32, u32), Vec<super::Shot>>) -> Self {
        let index = &programs[at].index;
        if index.passes.is_empty() && index.handed.is_empty() && away.is_empty() {
            return Self::default();
        }
        let near: Vec<usize> = super::away(reach, at).into_iter().enumerate().filter(|&(q, far)| q == at || far).map(|(q, _)| q).collect();
        let local = |q: usize| near.binary_search(&q).unwrap_or(usize::MAX);
        let reach: Vec<xxmi_program::Reach> = near.iter().map(|&q| reach[q].within(local)).collect();
        let writes = xxmi_program::Writes::of(&near.iter().map(|&q| programs[q]).collect::<Vec<_>>(), &|q, id| reach.get(q)?.runs.get(&id).copied());
        let away = away.keys().map(|&(_, q, _)| (q, writes.entered(local(q as usize)))).collect();
        Self { runs: writes.runs(local(at)), away }
    }

    pub(crate) fn renumbered(&mut self, at: &dyn Fn(u32) -> u32) {
        self.away = std::mem::take(&mut self.away).into_iter().map(|(q, entered)| (at(q), entered)).collect();
    }

    fn away(&self, q: u32, section: u32, slot: &str) -> bool {
        self.away.get(&q).is_some_and(|entered| entered.reaches(section as usize, slot))
    }
}

impl Conditions {
    /// Every pass of the mod's own run when the loader entered `entry`, a copy of a framework's pass known by what it
    /// binds among them, in the order the program states them; none of the framework's own.
    pub fn computes(&self, entry: Option<usize>) -> Vec<Computed<'_>> {
        self.computed(entry, STATE)
    }

    /// Each pass [`Self::computes`] gives, with every slot it writes and what the slot held on any way it ran, once.
    pub fn written_by(&self, entry: Option<usize>) -> impl Iterator<Item = (&str, BTreeSet<(&str, &str)>)> {
        self.own().filter_map(move |(id, pass)| {
            let shots = self.shots.get(&(entry? * self.index.statements.max(1) + id, HOME, STATE))?;
            let mut out = BTreeSet::new();
            self.any_way(shots, &|slot| self.passes.slots.runs.reaches(id, slot), &mut |slot, held| {
                if let Binding::Resource(name) = held {
                    out.insert((slot, name));
                }
            });
            Some((pass, out))
        })
    }

    fn own(&self) -> impl Iterator<Item = (usize, &str)> {
        self.passes.runs.iter().filter(|(id, _, local)| *local && !self.passes.known.get(id).is_some_and(|&(_, theirs)| theirs)).map(|(id, pass, _)| (*id, pass.as_str()))
    }

    fn computed(&self, entry: Option<usize>, kind: u32) -> Vec<Computed<'_>> {
        let Some(row) = entry else { return Vec::new() };
        self.own()
            .filter_map(|(id, pass)| {
                let shots = self.shots.get(&(row * self.index.statements.max(1) + id, HOME, kind))?;
                let mut ways = Vec::new();
                self.ways(shots, &mut ways);
                let held = ways.iter().flat_map(|run| self.held_by(run));
                let bound: Vec<(&str, &str)> = held.collect::<BTreeSet<_>>().into_iter().collect();
                let (params, others) = ways.iter().map(|run| (within(&run.params, &run.when), self.others_by(run))).unzip();
                let mut writes: Vec<&str> = bound.iter().map(|&(at, _)| at).filter(|slot| self.passes.slots.runs.reaches(id, slot)).collect();
                writes.dedup();
                Some(Computed { pass, run: id, bound, ways: ways.iter().map(|run| (run.when.clone().into_owned(), self.held_by(run))).collect(), params, others, writes })
            })
            .collect()
    }

    /// The passes this ini's own `[Present]` runs whose output a draw at `draws` (an entry and a draw's line each) binds
    /// as a constant buffer or a pixel shader's texture, or as a vertex buffer where it is no copy of a framework's
    /// pass, each way joined with the states where a draw binds what it wrote, a way none binds left out.
    /// Where it does not run at rest, as a pass whose guard holds only once what it
    /// reads changes, it is read as it first ran.
    pub fn computes_read(&self, draws: &[(Option<usize>, usize)]) -> Vec<Computed<'_>> {
        let present = self.entry("present");
        let (ran, first) = (self.computed(present, STATE), self.computed(present, EARLIER));
        if ran.is_empty() && first.is_empty() {
            return Vec::new();
        }
        let register = |slot: u32| self.named(slot).and_then(xxmi_syntax::slot).map(|(register, _)| register);
        let read_at = |slot: u32| matches!(register(slot), Some(Register::Constants(_) | Register::Vertex | Register::Texture(Stage::Pixel)));
        let known = |slot: u32, by: usize| register(slot) == Some(Register::Vertex) && self.passes.known.contains_key(&by);
        let mut read: BTreeMap<usize, When> = BTreeMap::new();
        let mut met: FxSet<(&When, &Sym, bool)> = FxSet::default();
        let shots = draws.iter().filter_map(|&(entry, line)| self.shots.get(&(entry? * self.index.statements + self.id(line)?, HOME, HOME)));
        for (path, bound) in shots.flatten() {
            let wrote = |slot: u32, leaf: &Leaf| matches!(self.swaps.otherwise(*leaf), Leaf::Num(n) if super::writer(n).is_some_and(|by| !known(slot, by)));
            for (slot, value) in bound.iter().filter(|(slot, value)| read_at(*slot) && value.leaves().any(|leaf| wrote(*slot, leaf))) {
                if !met.insert((path, value, register(*slot) == Some(Register::Vertex))) {
                    continue;
                }
                for (leaf, when) in path.apply(value, |on, leaf| on.then_some(*leaf)).regions() {
                    let Some(Leaf::Num(n)) = leaf.map(|leaf| self.swaps.otherwise(leaf)) else { continue };
                    if let Some(by) = super::writer(n).filter(|&by| !known(*slot, by)) {
                        let joined = read.get(&by).map_or_else(|| when.clone(), |had| had.or(&when));
                        read.insert(by, joined);
                    }
                }
            }
        }
        read.iter().filter_map(|(&run, when)| resting((&ran, &first), run, when)).collect()
    }

    /// Every pass this ini's own `[Present]` runs, one that does not run at rest read as it first ran, as
    /// [`Self::computes_read`] reads one.
    pub fn computes_present(&self) -> Vec<Computed<'_>> {
        let present = self.entry("present");
        let (ran, first) = (self.computed(present, STATE), self.computed(present, EARLIER));
        let runs: BTreeSet<usize> = ran.iter().chain(&first).map(|c| c.run).collect();
        runs.into_iter().filter_map(|run| resting((&ran, &first), run, &When::always())).collect()
    }

    /// Every pass of the mod's own run when the loader entered `entry` by a list another ini of the load set holds, by that
    /// ini and the pass's section in it; `bound` is what each way to it held, so registers that change together stay together.
    pub fn computes_away(&self, entry: Option<usize>) -> Vec<Away<'_>> {
        let Some(row) = entry else { return Vec::new() };
        let mut out: Vec<Away<'_>> = self
            .away
            .iter()
            .filter(|((at, ..), _)| *at == row)
            .map(|(&(_, program, section), shots)| {
                let mut ways = Vec::new();
                self.ways(shots, &mut ways);
                let bound: Vec<Vec<(&str, &str)>> = ways.iter().map(|run| self.held_by(run).into_iter().collect::<BTreeSet<_>>().into_iter().collect()).collect();
                let params = ways.iter().map(one_each).collect();
                let others = ways.iter().map(|run| self.others_by(run)).collect();
                let writes = bound.iter().flatten().map(|&(at, _)| at).filter(|slot| self.passes.slots.away(program, section, slot)).collect::<BTreeSet<_>>().into_iter().collect();
                Away { program: program as usize, section: section as usize, bound, when: ways.iter().map(|run| run.when.clone().into_owned()).collect(), params, others, writes }
            })
            .collect();
        out.sort_by_key(|away| (away.program, away.section));
        out
    }

    /// What a run no framework row knows binds at a compute shader's unordered view, every way the loader reached it from
    /// any section, here or in a list another ini of the load set holds: what the mod's own shaders write.
    pub fn written(&self) -> BTreeSet<&str> {
        let unknown = self.passes.runs.iter().filter(|(id, ..)| !self.passes.known.contains_key(id));
        let mut out = BTreeSet::new();
        for id in unknown.map(|&(id, ..)| id) {
            let shots = (0..=self.index.rows).filter_map(|row| self.shots.get(&(row * self.index.statements.max(1) + id, HOME, HOME)));
            shots.for_each(|shots| self.ever_held(shots, &|slot| self.passes.slots.runs.reaches(id, slot), &mut out));
        }
        self.away.iter().for_each(|(&(_, q, section), shots)| self.ever_held(shots, &|slot| self.passes.slots.away(q, section, slot), &mut out));
        out
    }

    /// Each resource a dispatch of the mod's own writes, as its program reads its passes, as [`Self::bound_as`] names
    /// each ([`xxmi_program::Index::dispatched`]).
    pub fn dispatched(&self) -> BTreeSet<&str> {
        self.index.dispatched(&|run| self.passes.slots.runs.run(run)).into_iter().map(|resource| self.bound_as(resource)).collect()
    }

    /// Whether a dispatch the statement at `line` makes or reaches writes what is bound at the slot `slot`, by name, as
    /// the line runs ([`xxmi_program::Runs::writes`]).
    pub fn writes_bound(&self, line: usize, slot: &str) -> bool {
        self.id(line).is_some_and(|id| self.passes.slots.runs.writes(id, slot))
    }

    /// Each slot the draw pass `section`, lowercased, writes but a target ([`xxmi_program::Index::drawn_beside`]).
    pub fn drawn_beside(&self, section: &str) -> Vec<&str> {
        self.index.drawn_beside(section)
    }

    fn others_by<'a>(&'a self, run: &Run<'a>) -> Vec<(&'a str, Binding<'a>)> {
        let named = |slot: u32| self.bindings().nth(slot as usize).map(String::as_str);
        run.bound.iter().filter(|(_, held)| !matches!(held, Binding::Resource(_))).filter_map(|(slot, held)| Some((named(*slot)?, *held))).collect()
    }

    fn held_by<'a>(&'a self, run: &Run<'a>) -> Vec<(&'a str, &'a str)> {
        let named = |slot: u32| self.bindings().nth(slot as usize).map(String::as_str);
        run.bound.iter().filter_map(|(slot, held)| match held {
            Binding::Resource(name) => Some((named(*slot)?, *name)),
            _ => None,
        }).collect()
    }
}

fn resting<'c>((ran, first): (&[Computed<'c>], &[Computed<'c>]), run: usize, when: &When) -> Option<Computed<'c>> {
    let rest = ran.iter().find(|c| c.run == run);
    let at_rest = rest.iter().flat_map(|c| &c.ways).fold(When::never(), |had, (way, _)| had.or(way));
    let before = first.iter().find(|c| c.run == run).map(|c| (c, when.and(&at_rest.not())));
    joined(&rest.map(|c| (c, when.clone())).into_iter().chain(before).collect::<Vec<_>>())
}

fn joined<'c>(taken: &[(&Computed<'c>, When)]) -> Option<Computed<'c>> {
    let (first, _) = taken.first()?;
    let mut kept = Computed { bound: Vec::new(), ways: Vec::new(), params: Vec::new(), others: Vec::new(), ..(*first).clone() };
    for (c, when) in taken {
        let ways = c.ways.iter().zip(&c.params).zip(&c.others).map(|(((way, held), params), others)| (way.and(when), held, params, others));
        for (way, held, params, others) in ways.filter(|(way, ..)| !way.is_never()) {
            kept.params.push(within(params, &way));
            kept.ways.push((way, held.clone()));
            kept.others.push(others.clone());
        }
    }
    kept.bound = kept.ways.iter().flat_map(|(_, held)| held.iter().copied()).collect::<BTreeSet<_>>().into_iter().collect();
    let writes: BTreeSet<&str> = taken.iter().flat_map(|(c, _)| c.writes.iter().copied()).collect();
    kept.writes = writes.into_iter().filter(|slot| kept.bound.iter().any(|(at, _)| at == slot)).collect();
    (!kept.ways.is_empty()).then_some(kept)
}

// Each parameter by its own rows, never the ways they take values together: those double with each parameter a switch
// of its own sets.
fn within<'a>(params: &[(&'a str, Rows<Param<'a>>)], when: &When) -> Vec<(&'a str, Rows<Param<'a>>)> {
    params.iter().map(|(name, rows)| (*name, rows.within(when))).collect()
}

fn one_each<'a>(run: &Run<'a>) -> Vec<(&'a str, Rows<Param<'a>>)> {
    let one = |rows: &Rows<Param<'a>>| match rows.rows() {
        [(_, param)] => Rows::always(*param),
        _ => Rows::always(Param::Unknown),
    };
    run.params.iter().map(|(name, rows)| (*name, one(rows))).collect()
}
