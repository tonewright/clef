// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What each part does under each shader the ini tells apart: a run for each of them, side by side, each to its own rest.

use std::collections::BTreeSet;
use std::rc::Rc;

use fx_hash::FxMap;
use xxmi_host::filters::{Pinned, Pins};
use xxmi_swapped::Swaps;
use xxmi_tried::{Done, Held, Lane, Lanes, Met, Section, Trial, Tried};
use xxmi_program::resolved;

use super::super::super::CYCLE;
use super::super::super::expr::Expr;
use super::super::super::symbolic::{Joins, Sym};
use super::super::{When, HOME};
use super::saved::Saver;
use super::composing::Taken;
use super::shots::{apart, Shots};
use super::{Machine, Path, Resting};

#[derive(Default)]
pub(crate) struct Under<'j> {
    pub(crate) pins: Option<&'j Pins>,
    pub(crate) tries: &'j [Vec<Pinned>],
    pub(crate) joins: Option<&'j Joins>,
}

#[derive(Clone)]
struct With {
    loose: Vec<usize>,
    resting: Resting,
}

type One = Lane<Saver, With>;

struct Trying<'t> {
    choices: &'t [Vec<Pinned>],
    pins: Vec<FxMap<(usize, usize), usize>>,
    reset_by_any: Vec<bool>,
    reset_by_ours: Vec<usize>,
    trials: Vec<(FxMap<usize, When>, Shots)>,
    taken: Vec<Vec<Taken>>,
}

#[derive(Clone, Copy)]
enum Step {
    Constants,
    Away,
    Section(usize, bool),
}

impl<'a> Machine<'a> {
    pub(super) fn tried(&mut self, sections: &[(usize, bool)], given: &FxMap<String, Sym>, choices: &'a [Vec<Pinned>]) -> (Tried, Swaps) {
        let names: BTreeSet<&str> = choices.iter().flatten().flatten().map(|(name, _)| name.as_str()).collect();
        let (programs, home) = self.beside.as_ref().map_or_else(|| (vec![self.program], 0), |b| (b.programs.to_vec(), b.home));
        let ranges = self.program.ranges();
        let pins = |part: usize| {
            let mut out = FxMap::default();
            for (q, program) in programs.iter().enumerate().filter(|(q, _)| *q == home || self.beside.as_ref().is_some_and(|b| !b.atoms[*q].is_empty())) {
                let read = program.index.atoms.iter().map(|atom| resolved(atom, part.checked_sub(1).map(|at| ranges[at])));
                out.extend(read.enumerate().filter_map(|(atom, name)| Some(((q, atom), choices[part][0].iter().position(|(pin, _)| *pin == name)?))));
            }
            out
        };
        let pins = (0..choices.len()).map(pins).collect();
        let runs = choices.iter().map(Vec::len).max().unwrap_or(0);
        self.met = Some(Rc::new(Met::none(programs, &names)));
        self.values.trace();
        self.savers.trace();
        let held = Held { values: self.values.clone(), savers: self.savers.clone(), made: self.composing.made.clone() };
        let mut lanes = Lanes::of(runs, held, With { loose: Vec::new(), resting: Resting::from(Vec::new()) });
        let reset_by_any = (0..self.values.len()).map(|cell| self.engine.holds(cell) || self.pictured.flag == Some(cell)).collect();
        let mut trying = Trying { choices, pins, reset_by_any, reset_by_ours: self.forgotten(), trials: Vec::new(), taken: Vec::new() };
        self.step(&mut lanes, &mut trying, Step::Constants);
        self.each(&mut lanes, &|machine, lane| {
            machine.lay_rest(given);
            lane.with.resting = Resting::from(machine.values.clone());
        });
        while !lanes.rest() {
            self.each(&mut lanes, &|machine, lane| lane.with.resting.frame(machine));
            lanes.frame();
            self.frames += 1;
            self.step(&mut lanes, &mut trying, Step::Away);
            sections.iter().for_each(|&(at, certain)| self.step(&mut lanes, &mut trying, Step::Section(at, certain)));
            self.each(&mut lanes, &|machine, lane| lane.rested = lane.with.resting.after(machine).map(|(length, _)| length));
            let needed = lanes.needs(CYCLE);
            trying.trials.iter_mut().zip(needed).filter(|(_, needed)| !needed).for_each(|(trial, _)| *trial = Default::default());
        }
        let Trying { mut trials, taken, .. } = trying;
        let mut of = lanes.did(choices.len(), runs);
        let mut part_of = vec![None; self.program.index.rows + 1];
        for (at, row) in self.program.index.entries.iter().enumerate() {
            row.iter().for_each(|&row| part_of[row] = Some(crate::set_of(self.program, at, choices.len())));
        }
        for (runs, went) in lanes.alike() {
            // A picture last drawn in a frame before the rest is still what its texture holds.
            self.composing.taken = went.flat_map(|trial| &taken[trial]).cloned().collect();
            if !self.composing.taken.is_empty() {
                self.composed();
                let mut drew = vec![FxMap::default(); choices.len()];
                for (at, when) in std::mem::take(&mut self.ran) {
                    part_of[at / self.program.index.statements].iter().for_each(|&part: &usize| _ = drew[part].insert(at, when.clone()));
                }
                for (part, ran) in drew.into_iter().enumerate() {
                    runs.iter().for_each(|&run| of[part][run].push(trials.len()));
                    trials.push((ran, Shots::default()));
                }
            }
        }
        trials.iter_mut().for_each(|(ran, _)| xxmi_swapped::unnamed(self.program, ran));
        let swaps = Swaps::of(self.program, trials.iter_mut().flat_map(|(_, shots)| shots.values_mut().flatten()).map(|(_, shot)| shot));
        let trial = |(ran, shots)| {
            let mut shots = apart(shots).0;
            shots.retain(|key, _| key.1 != HOME || key.2 == HOME);
            Trial { shots, ran }
        };
        (Tried { trials: trials.into_iter().map(trial).collect(), of }, swaps)
    }

    fn each(&mut self, lanes: &mut Lanes<Saver, With>, what: &dyn Fn(&mut Self, &mut One)) {
        lanes.each(&mut |lane| {
            self.change(lane);
            what(self, lane);
            self.change(lane);
        });
    }

    fn step(&mut self, lanes: &mut Lanes<Saver, With>, trying: &mut Trying<'a>, step: Step) {
        let part = match step {
            Step::Away if self.beside.is_none() => return,
            Step::Constants | Step::Away => 0,
            Step::Section(at, _) => crate::set_of(self.program, at, self.atom_sets.len()),
        };
        let choice = |run: usize| &trying.choices[part][run % trying.choices[part].len()];
        let fresh = |cell: usize| !matches!(step, Step::Constants) && trying.reset_by_any[cell] || matches!(step, Step::Section(..)) && trying.reset_by_ours.contains(&cell);
        let Some(met) = self.met.clone() else { return };
        let (pins, trials, taken) = (&trying.pins[part], &mut trying.trials, &mut trying.taken);
        let section = Section { part: (!matches!(step, Step::Away)).then_some(part), fresh: &fresh, answers: &|asked, run| met.answers(asked, pins, choice(run)) };
        lanes.section(&section, |lane, run| {
            self.pin(pins, part, choice(run));
            let done = self.run(lane, step);
            trials.push((std::mem::take(&mut self.ran), std::mem::take(&mut self.shots)));
            taken.push(std::mem::take(&mut self.composing.taken));
            done
        });
    }

    fn run(&mut self, lane: &mut One, step: Step) -> Done<Saver> {
        let before = lane.held.made.clone();
        self.change(lane);
        self.values.touched();
        self.savers.touched();
        match step {
            Step::Constants => self.constants(&Path::root()),
            Step::Away => self.presents_away(),
            Step::Section(at, certain) => self.section(at, certain),
        }
        let values = self.values.touched().into_iter().map(|(cell, had)| (cell, [had, self.values[cell].clone()])).collect();
        let savers = self.savers.touched().into_iter().map(|(cell, had)| (cell, [had, self.savers[cell]])).collect();
        self.change(lane);
        Done { asked: self.met.as_ref().map(|met| met.take()).unwrap_or_default(), values, savers, made: [before, lane.held.made.clone()] }
    }

    fn change(&mut self, lane: &mut One) {
        std::mem::swap(&mut *self.values, &mut lane.held.values);
        std::mem::swap(&mut *self.savers, &mut lane.held.savers);
        std::mem::swap(&mut self.composing.made, &mut lane.held.made);
        std::mem::swap(&mut self.loose, &mut lane.with.loose);
        std::mem::swap(&mut self.work.spent, &mut lane.spent);
    }

    pub(super) fn meet(&self, expr: Expr) {
        if let Some(met) = &self.met {
            met.meet(self.at, expr);
        }
    }

    fn pin(&mut self, pins: &FxMap<(usize, usize), usize>, part: usize, pinned: &Pinned) {
        for (&(q, atom), &at) in pins {
            let value = pinned[at].1;
            match &mut self.beside {
                Some(b) if b.home != q => b.atoms[q][part][atom] = value,
                _ => {
                    self.atom_sets[part][atom] = value;
                    self.mark.iter_mut().for_each(|mark| mark.pin(part, atom, value));
                }
            }
        }
    }
}
