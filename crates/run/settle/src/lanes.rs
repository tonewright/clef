// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a parameter of a mod's own pass follows from frame to frame:
//! the pass's runs replayed, from the mod at rest with every part drawn, over every sequence of three frames of the
//! parts that move it, each drawn or not, or nothing drawn, the pass run in each frame a part it runs on drew, as the
//! host runs it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use xxmi_framework_table::Framework;
use xxmi_host::{Host, Scene};
use xxmi_program::{Program, Stmt};
use xxmi_logic::expr::Value;

use super::concrete::{column, replayed, replaying, warmed, Column, Frame, Ran, Slot, Warm, Wired};
use super::flow::{Flow, Inis};
pub use xxmi_answer::bones::Lane;

/// What a parameter of a pass holds at its runs, as the replay finds it.
#[derive(Debug, Clone, PartialEq)]
pub enum Replayed {
    /// The same at every run: what the loader model says of it holds.
    Steady,
    Lane(Lane),
    /// Anything else.
    Moving,
    /// Asked of one part's runs, what the replay cannot tell: more of the parts write what moves it than it replays,
    /// or no frame it replays runs the pass there.
    Untold,
}

// Each class is drawn or not in each frame, so the replay runs (2^CLASSES + 1)^FRAMES sequences: 729 at three.
const CLASSES: usize = 3;

// Three frames is the least that shows `fresh`: one drawn, one without the body, one drawn again.
const FRAMES: u32 = 3;

/// The passes of one load set, replayed: which variables move which, what its overrides and `[Present]` write, the
/// replay's wiring and the rest every replay begins from, each worked out once, when the first pass asks, for every pass
/// of the set.
pub struct Replays<'p> {
    pub(super) framework: &'p Framework,
    pub(super) programs: &'p [&'p Program],
    flows: OnceLock<Flows>,
    wired: OnceLock<Wired>,
    warm: OnceLock<Warm>,
}

pub(super) struct Flows {
    pub(super) reach: Vec<xxmi_program::Reach>,
    pub(super) flow: Flow,
    moved: BTreeSet<u32>,
    pub(super) params: Vec<BTreeMap<String, usize>>,
}

impl<'p> Replays<'p> {
    /// The load set `programs` of a mod of `framework`.
    pub fn of(framework: &'p Framework, programs: &'p [&'p Program]) -> Self {
        Replays { framework, programs, flows: OnceLock::new(), wired: OnceLock::new(), warm: OnceLock::new() }
    }

    // A thread blocks on another's `get_or_init` here holding its hand: worked side by side inside, it would wait on the
    // hands of those blocked on it.
    pub(super) fn flows(&self) -> &Flows {
        self.flows.get_or_init(|| {
            let programs = self.programs;
            let reach = xxmi_program::reaching(programs);
            let inis = Inis { programs, reach: &reach };
            let flow = Flow::of(inis);
            let each = programs.iter().enumerate().flat_map(|(p, program)| program.overrides().map(|(at, _)| at).chain(program.section("present")).map(move |at| (p, at)));
            let moved: BTreeSet<u32> = each.flat_map(|at| flow.written(at)).collect();
            let params = programs.iter().map(|program| program.index.names.iter().enumerate().rev().filter_map(|(slot, name)| Some((xxmi_program::parameter_of(name)?.to_ascii_lowercase(), slot))).collect()).collect();
            Flows { reach, flow, moved, params }
        })
    }

    pub(super) fn inis(&self) -> Inis<'_> {
        Inis { programs: self.programs, reach: &self.flows().reach }
    }

    pub(super) fn wired(&self) -> &Wired {
        self.wired.get_or_init(|| replaying(self.programs, &self.flows().reach))
    }

    /// Each of `params` of the pass `pass` of `programs[home]`, whose draws are the parts `parts` names by section, run
    /// in a frame where one of the parts `on` was drawn: its name, and the variable the loader model reads it as at
    /// every run, which holds it steady where no part's draw writes that variable.
    pub fn lanes(&self, home: usize, pass: &str, (parts, on): (&BTreeMap<String, u32>, &[u32]), params: &[(&str, Option<&str>)]) -> Vec<Replayed> {
        self.heard((home, pass), (parts, on, None), params)
    }

    /// [`Self::lanes`] of the runs the sections of part `part` reach alone, or [`Replayed::Untold`] where the replay
    /// cannot tell.
    pub fn part_lanes(&self, home: usize, pass: &str, (parts, part): (&BTreeMap<String, u32>, u32), params: &[(&str, Option<&str>)]) -> Vec<Replayed> {
        let program = self.programs[home];
        let rows = rows_of(program, parts, part);
        match rows.is_empty() {
            true => vec![Replayed::Moving; params.len()],
            false => self.heard((home, pass), (parts, &[part], Some(&rows)), params),
        }
    }

    fn heard(&self, (home, pass): (usize, &str), (parts, on, under): (&BTreeMap<String, u32>, &[u32], Option<&[usize]>), params: &[(&str, Option<&str>)]) -> Vec<Replayed> {
        let programs = self.programs;
        let mut out = vec![Replayed::Steady; params.len()];
        let program = programs[home];
        let Some(at) = program.section(&pass.to_ascii_lowercase()) else { return out };
        let flows = self.flows();
        let held = parts.iter().filter_map(|(name, &id)| Some((name.to_ascii_lowercase(), id, program.section(&name.to_ascii_lowercase())?)));
        let writing: Vec<Writing> = held.map(|(name, id, at)| (name, id, flows.flow.written((home, at)))).collect();
        let mut groups: Groups = BTreeMap::new();
        for (k, &(name, read_as)) in params.iter().enumerate() {
            if read_as.is_some_and(|variable| !flows.flow.named(variable).is_some_and(|variable| writing.iter().any(|(.., written)| written.contains(&variable)))) {
                continue;
            }
            let name = name.to_ascii_lowercase();
            let Some(slot) = std::iter::once(home).chain(0..programs.len()).find_map(|p| Some((p, *flows.params[p].get(&name)?))) else { continue };
            let own = flows.flow.slot(slot);
            let mut read = flows.flow.feeding(own);
            if read.is_disjoint(&flows.moved) {
                continue;
            }
            read.insert(own);
            let classes = classes(&writing, &read);
            if classes.len() > CLASSES {
                out[k] = if under.is_some() { Replayed::Untold } else { Replayed::Moving };
                continue;
            }
            let key = classes.iter().map(|(names, _)| names.clone()).collect();
            groups.entry(key).or_insert_with(|| (classes, Vec::new())).1.push((k, slot));
        }
        if groups.is_empty() {
            return out;
        }
        let wired = self.wired();
        let pass = (home, runs(&program.sections[at].body, false));
        let named = |runs: bool| parts.iter().filter(|(_, id)| !runs || on.contains(id)).map(|(name, _)| name.to_ascii_lowercase()).collect();
        let body: (BTreeSet<String>, BTreeSet<String>) = (named(false), named(true));
        for (classes, members) in groups.into_values() {
            let slots: Vec<Slot> = members.iter().map(|&(_, slot)| slot).collect();
            for ((k, _), told) in members.into_iter().zip(replay(self.framework, (programs, wired, self.warm.get_or_init(|| warm(self.framework, programs, wired))), (&pass, &slots, under), (&body, &classes))) {
                out[k] = told;
            }
        }
        out
    }
}

pub(super) fn rows_of(program: &Program, parts: &BTreeMap<String, u32>, part: u32) -> Vec<usize> {
    let sections = parts.iter().filter(|&(_, &id)| id == part).filter_map(|(name, _)| program.section(&name.to_ascii_lowercase()));
    sections.filter_map(|at| program.index.entries[at]).collect()
}

type Writing = (String, u32, BTreeSet<u32>);

type Class = (BTreeSet<String>, Vec<u32>);

type Groups = BTreeMap<BTreeSet<BTreeSet<String>>, (Vec<Class>, Vec<(usize, Slot)>)>;

fn classes(writing: &[Writing], read: &BTreeSet<u32>) -> Vec<Class> {
    let mut by: BTreeMap<BTreeSet<u32>, Class> = BTreeMap::new();
    for (name, id, written) in writing {
        let moves: BTreeSet<u32> = written.intersection(read).copied().collect();
        if moves.is_empty() {
            continue;
        }
        let class = by.entry(moves).or_default();
        class.0.insert(name.clone());
        class.1.push(*id);
    }
    by.into_values().collect()
}

struct Kind {
    body: bool,
    on: bool,
    drawn: Vec<bool>,
}

type Asked<'a> = (&'a (usize, Vec<usize>), &'a [Slot], Option<&'a [usize]>);

fn overrides(programs: &[&Program]) -> BTreeSet<String> {
    programs.iter().flat_map(|program| program.overrides().map(|(_, section)| section.name.clone())).collect()
}

fn warm(framework: &Framework, programs: &[&Program], wired: &Wired) -> Warm {
    let every = overrides(programs);
    let scenes: Vec<Scene> = programs.iter().map(|program| Scene::sighted(framework, program, &every)).collect();
    let hosts: Vec<&dyn Host> = scenes.iter().map(|scene| scene as &dyn Host).collect();
    let columns: Vec<Column> = programs.iter().zip(&hosts).map(|(program, host)| column(programs, program, *host)).collect();
    warmed(wired, programs, &hosts, &Frame { columns: columns.iter().collect(), sections: xxmi_host::order(programs, &hosts, false) })
}

fn replay(framework: &Framework, (programs, wired, from): (&[&Program], &Wired, &Warm), ((home, lines), slots, under): Asked<'_>, ((parts, on), classes): (&(BTreeSet<String>, BTreeSet<String>), &[Class])) -> Vec<Replayed> {
    let every = overrides(programs);
    let off = |mask: usize, name: &String| classes.iter().enumerate().any(|(c, class)| mask >> c & 1 == 0 && class.0.contains(name));
    let seen: Vec<BTreeSet<String>> = (0..1usize << classes.len()).map(|mask| every.iter().filter(|name| !off(mask, name)).cloned().collect()).collect();
    let mut scenes: Vec<Vec<Scene>> = seen.iter().map(|seen| programs.iter().map(|program| Scene::sighted(framework, program, seen)).collect()).collect();
    scenes.push(programs.iter().map(|program| Scene::blank(framework, program)).collect());
    let hosts: Vec<Vec<&dyn Host>> = scenes.iter().map(|scenes| scenes.iter().map(|scene| scene as &dyn Host).collect()).collect();
    let kinds: Vec<Kind> = hosts
        .iter()
        .map(|hosts| {
            let drew = |name: &String| hosts[*home].drawn(name, true) != Some(false);
            Kind { body: parts.iter().any(drew), on: on.iter().any(drew), drawn: classes.iter().map(|class| class.0.iter().all(drew)).collect() }
        })
        .collect();
    let columns: Vec<Vec<Column>> = hosts.iter().map(|hosts| programs.iter().zip(hosts).map(|(program, host)| column(programs, program, *host)).collect()).collect();
    let frames: Vec<Frame> = hosts.iter().zip(&columns).map(|(hosts, columns)| Frame { columns: columns.iter().collect(), sections: xxmi_host::order(programs, hosts, false) }).collect();
    let (warm, n) = ((1usize << classes.len()) - 1, frames.len());
    let sequences: Vec<Vec<usize>> = (0..n.pow(FRAMES)).map(|at| (0..FRAMES).map(|f| at / n.pow(FRAMES - 1 - f) % n).collect()).collect();
    let runs = replayed(wired, programs, &hosts[warm], ((&frames[warm], from), &frames), FRAMES, (*home, lines, slots), under);
    let unheard = runs.iter().all(|ran| ran.iter().all(Option::is_none));
    match kinds[warm].on {
        true if unheard && under.is_some() => vec![Replayed::Untold; slots.len()],
        true => (0..slots.len()).map(|heard| lane_of((&runs, &sequences), (&kinds, warm), classes, heard)).collect(),
        false => vec![Replayed::Moving; slots.len()],
    }
}

// Where a custom shader runs: its draws where `drawn`, else its dispatches, or the others where it makes none of these.
pub(super) fn runs(body: &[Stmt], drawn: bool) -> Vec<usize> {
    let each = |draws: bool| {
        let mut out = Vec::new();
        Stmt::each(body, &mut |stmt| match stmt {
            Stmt::Line { id, draws: true, .. } if draws => out.push(*id),
            Stmt::Dispatch { id, .. } if !draws => out.push(*id),
            _ => {}
        });
        out
    };
    let asked = each(drawn);
    if asked.is_empty() { each(!drawn) } else { asked }
}

fn lane_of((runs, sequences): (&[Ran], &[Vec<usize>]), (kinds, warm): (&[Kind], usize), classes: &[Class], heard: usize) -> Replayed {
    let mut seen: Vec<(f64, bool, &[bool])> = Vec::new();
    for (ran, sequence) in runs.iter().zip(sequences) {
        for (frame, values) in ran.iter().enumerate() {
            if kinds[sequence[frame]].on != values.is_some() {
                return Replayed::Moving;
            }
            let Some(values) = values else { continue };
            let Value::Num(value) = values[heard] else { return Replayed::Moving };
            let since = sequence[..frame].iter().rev().map(|&kind| &kinds[kind]);
            let fresh = since.take_while(|kind| !kind.on).any(|kind| !kind.body);
            let before = match frame {
                0 => warm,
                _ => sequence[frame - 1],
            };
            seen.push((value, fresh, &kinds[before].drawn));
        }
    }
    let Some(&(first, ..)) = seen.first() else { return Replayed::Steady };
    if seen.iter().all(|&(value, ..)| value == first) {
        return Replayed::Steady;
    }
    let flag = |on: bool| if on { 1.0 } else { 0.0 };
    if seen.iter().all(|&(value, fresh, _)| value == flag(fresh)) {
        return Replayed::Lane(Lane::Fresh);
    }
    let drew = |before: &[bool], mask: usize| (0..classes.len()).all(|c| mask >> c & 1 == 0 || before[c]);
    let found = (1..1usize << classes.len()).find(|&mask| seen.iter().all(|&(value, _, before)| value == flag(drew(before, mask))));
    let Some(mask) = found else { return Replayed::Moving };
    let mut parts: Vec<u32> = classes.iter().enumerate().filter(|(c, _)| mask >> c & 1 == 1).flat_map(|(_, class)| class.1.iter().copied()).collect();
    parts.sort_unstable();
    Replayed::Lane(Lane::Before(parts))
}
