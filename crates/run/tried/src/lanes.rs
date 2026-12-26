// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A run for each shader, side by side. A section is run once for all of them that enter it holding alike what it reads
//! and whose shader answers alike what it asks.

use fx_hash::FxMap;
use xxmi_logic::expr::Value;
use xxmi_logic::symbolic::Sym;
use xxmi_logic::Spent;

use crate::{Asked, When};

/// All that one section leaves the next.
#[derive(Clone)]
pub struct Held<S> {
    /// What each variable and binding holds, by its cell.
    pub values: Vec<Option<Sym>>,
    /// What is kept of who saved into a cell.
    pub savers: Vec<Option<S>>,
    /// The textures passes drew, and when.
    pub made: FxMap<usize, When>,
}

/// A run under one shader, or under several that no condition it met tells apart.
#[derive(Clone)]
pub struct Lane<S, X> {
    /// What it holds.
    pub held: Held<S>,
    /// What else goes with it.
    pub with: X,
    /// The work it has done, a section run for another of them not counted.
    pub spent: Spent,
    /// How many of its last frames it goes round in, once it has come to rest.
    pub rested: Option<usize>,
    runs: Vec<usize>,
    did: Vec<Vec<(Option<usize>, usize)>>,
}

/// A section run: what it asked, and each cell it touched as it was before and after.
pub struct Done<S> {
    /// The conditions it met.
    pub asked: Asked,
    /// The values touched.
    pub values: Vec<(usize, [Option<Sym>; 2])>,
    /// The savers touched.
    pub savers: Vec<(usize, [Option<S>; 2])>,
    /// The textures drawn, before it and after.
    pub made: [FxMap<usize, When>; 2],
}

/// The runs that go on.
pub struct Lanes<S, X> {
    lanes: Vec<Lane<S, X>>,
    trials: usize,
}

/// A section the runs go through.
pub struct Section<'s> {
    /// The part it is one of, none where it is no part's.
    pub part: Option<usize>,
    /// Whether a cell is set afresh as the section is entered, whatever it held.
    pub fresh: &'s dyn Fn(usize) -> bool,
    /// What the conditions met answer under a run's shader.
    pub answers: &'s dyn Fn(&Asked, usize) -> Vec<Value>,
}

impl<S: Copy + PartialEq> Held<S> {
    fn enters(&self, done: &Done<S>, fresh: &dyn Fn(usize) -> bool) -> bool {
        let values = || done.values.iter().all(|(cell, [had, _])| fresh(*cell) || self.values[*cell] == *had);
        self.made == done.made[0] && done.savers.iter().all(|(cell, [had, _])| self.savers[*cell] == *had) && values()
    }

    fn put(&mut self, done: &Done<S>, after: usize) {
        done.values.iter().for_each(|(cell, held)| self.values[*cell].clone_from(&held[after]));
        done.savers.iter().for_each(|(cell, saver)| self.savers[*cell] = saver[after]);
        self.made.clone_from(&done.made[after]);
    }
}

impl<S: Copy + PartialEq, X: Clone> Lanes<S, X> {
    /// `runs` runs, none told from another yet.
    pub fn of(runs: usize, held: Held<S>, with: X) -> Self {
        Self { lanes: vec![Lane { held, with, spent: Spent::default(), rested: None, runs: (0..runs).collect(), did: vec![Vec::new()] }], trials: 0 }
    }

    /// Whether every run has come to rest.
    pub fn rest(&self) -> bool {
        self.lanes.iter().all(|lane| lane.rested.is_some())
    }

    /// Has each run that goes on do `what`.
    pub fn each(&mut self, what: &mut dyn FnMut(&mut Lane<S, X>)) {
        self.lanes.iter_mut().filter(|lane| lane.rested.is_none()).for_each(what);
    }

    /// Begins a frame.
    pub fn frame(&mut self) {
        self.each(&mut |lane| lane.did.push(Vec::new()));
    }

    /// Has every run that goes on through `section`, `run` running one of them through it under the shader of the number
    /// given: a trial, counted from 0 in the order they are made.
    pub fn section(&mut self, Section { part, fresh, answers }: &Section, mut run: impl FnMut(&mut Lane<S, X>, usize) -> Done<S>) {
        let mut done: Vec<(Done<S>, Vec<Value>, usize)> = Vec::new();
        let mut at = 0;
        while at < self.lanes.len() {
            let lane = &mut self.lanes[at];
            at += 1;
            if lane.rested.is_some() {
                continue;
            }
            let shader = lane.runs[0];
            let again = done.iter().position(|(done, told, _)| lane.held.enters(done, fresh) && answers(&done.asked, shader) == *told);
            let which = again.unwrap_or(done.len());
            let spent = lane.spent.clone();
            if again.is_none() {
                let one = run(lane, shader);
                let told = answers(&one.asked, shader);
                done.push((one, told, self.trials));
                self.trials += 1;
            }
            let (one, told, trial) = &done[which];
            let (alike, apart): (Vec<usize>, Vec<usize>) = lane.runs.iter().partition(|&&run| run == shader || answers(&one.asked, run) == *told);
            let other = (!apart.is_empty()).then(|| {
                let mut other = Lane { runs: apart, spent, ..lane.clone() };
                other.held.put(one, 0);
                other
            });
            lane.runs = alike;
            if again.is_some() {
                lane.held.put(one, 1);
            }
            lane.did.last_mut().into_iter().for_each(|frame| frame.push((*part, *trial)));
            self.lanes.extend(other);
        }
    }

    /// Of `parts` parts under each of `runs` runs, the trials that make up what the part does at rest, those before the
    /// first frame after them.
    pub fn did(&self, parts: usize, runs: usize) -> Vec<Vec<Vec<usize>>> {
        let mut of = vec![vec![Vec::new(); runs]; parts];
        for lane in &self.lanes {
            let rest = lane.did.len() - lane.rested.unwrap_or(0);
            for &(part, trial) in lane.did[rest..].iter().chain(&lane.did[..1]).flatten() {
                part.iter().for_each(|&part| lane.runs.iter().for_each(|&run| of[part][run].push(trial)));
            }
        }
        of
    }

    /// Whether each trial is one a run at rest, or one that comes to rest within `frames` frames, may be made of.
    pub fn needs(&self, frames: usize) -> Vec<bool> {
        let mut out = vec![false; self.trials];
        for lane in &self.lanes {
            let rest = lane.did.len().saturating_sub(lane.rested.unwrap_or(frames));
            lane.did[rest..].iter().chain(&lane.did[..1]).flatten().for_each(|&(_, trial)| out[trial] = true);
        }
        out
    }

    /// The runs no condition told apart, and every trial they went through.
    pub fn alike(&self) -> impl Iterator<Item = (&[usize], impl Iterator<Item = usize> + '_)> {
        self.lanes.iter().map(|lane| (&lane.runs[..], lane.did.iter().flatten().map(|&(_, trial)| trial)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_told_from_another_is_charged_for_its_own_work_alone() {
        let mut lanes: Lanes<(), ()> = Lanes::of(4, Held { values: Vec::new(), savers: Vec::new(), made: FxMap::default() }, ());
        let section = Section { part: Some(0), fresh: &|_| false, answers: &|_, run| vec![Value::Num(run as f64)] };
        lanes.section(&section, |lane, _| {
            lane.spent.statement();
            Done { asked: Asked::default(), values: Vec::new(), savers: Vec::new(), made: Default::default() }
        });
        let one = Spent::default();
        one.statement();
        let spent: Vec<String> = lanes.lanes.iter().map(|lane| format!("{:?}", lane.spent)).collect();
        assert_eq!(spent, vec![format!("{one:?}"); 4]);
    }
}
