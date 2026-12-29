// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A run for each shader, side by side. A section is run once for all of them that enter it holding alike what it reads
//! and whose shader answers alike what it asks, in that frame or one of the last.

use fx_hash::{FxMap, FxSet};
use xxmi_logic::expr::Value;
use xxmi_logic::symbolic::Sym;
use xxmi_logic::Spent;

use crate::Asked;

/// All that one section leaves the next.
#[derive(Clone)]
pub struct Held<S, A> {
    /// What each variable and binding holds, by its cell.
    pub values: Vec<Option<Sym>>,
    /// What is kept of who saved into a cell.
    pub savers: Vec<Option<S>>,
    /// What else a section may read, compared whole.
    pub aside: A,
}

/// A run under one shader, or under several that no condition it met tells apart.
#[derive(Clone)]
pub struct Lane<S, A, X> {
    /// What it holds.
    pub held: Held<S, A>,
    /// What else goes with it.
    pub with: X,
    /// The work it has done, a section run for another of them not counted, one entered as before a statement's.
    pub spent: Spent,
    /// How many of its last frames it goes round in, once it has come to rest.
    pub rested: Option<usize>,
    kept: bool,
    runs: Vec<usize>,
    did: Vec<Vec<(Option<usize>, usize)>>,
}

/// A section run: what it asked, and each cell it touched as it was before and after.
pub struct Done<S, A> {
    /// The conditions it met.
    pub asked: Asked,
    /// The values touched.
    pub values: Vec<(usize, [Option<Sym>; 2])>,
    /// The savers touched.
    pub savers: Vec<(usize, [Option<S>; 2])>,
    /// What else it may have read, before it and after.
    pub aside: [A; 2],
}

/// The runs that go on.
pub struct Lanes<S, A, X> {
    lanes: Vec<Lane<S, A, X>>,
    trials: usize,
    frame: usize,
    frames: usize,
    done: FxMap<usize, Vec<Trial<S, A>>>,
    kept: FxSet<usize>,
}

struct Trial<S, A> {
    done: Done<S, A>,
    told: Vec<Value>,
    at: usize,
    last: usize,
}

/// What runs a section.
pub trait Runs<S, A, X> {
    /// Runs one of them through it under the shader of the number given: a trial, counted from 0 in the order they are
    /// made.
    fn run(&mut self, lane: &mut Lane<S, A, X>, shader: usize) -> Done<S, A>;

    /// The run enters it as it was entered for that trial, and is about to hold what that left.
    fn again(&mut self, lane: &Lane<S, A, X>, trial: usize);

    /// No run at rest went through that trial, and none is entered as it was again.
    fn gone(&mut self, trial: usize);
}

/// A section the runs go through.
pub struct Section<'s> {
    /// The number it goes by.
    pub at: usize,
    /// The part it is one of, none where it is no part's.
    pub part: Option<usize>,
    /// Whether a cell is set afresh as the section is entered, whatever it held.
    pub fresh: &'s dyn Fn(usize) -> bool,
    /// What the conditions met answer under a run's shader.
    pub answers: &'s dyn Fn(&Asked, usize) -> Vec<Value>,
}

impl<S: Copy + PartialEq, A: Clone + PartialEq> Held<S, A> {
    fn enters(&self, done: &Done<S, A>, fresh: &dyn Fn(usize) -> bool) -> bool {
        let values = || done.values.iter().all(|(cell, [had, _])| fresh(*cell) || self.values[*cell] == *had);
        self.aside == done.aside[0] && done.savers.iter().all(|(cell, [had, _])| self.savers[*cell] == *had) && values()
    }

    fn put(&mut self, done: &Done<S, A>, after: usize) {
        done.values.iter().for_each(|(cell, held)| self.values[*cell].clone_from(&held[after]));
        done.savers.iter().for_each(|(cell, saver)| self.savers[*cell] = saver[after]);
        self.aside.clone_from(&done.aside[after]);
    }
}

impl<S: Copy + PartialEq, A: Clone + PartialEq, X: Clone> Lanes<S, A, X> {
    /// `runs` runs, none told from another yet. A section is not run again where it is entered as in one of the last
    /// `frames` frames.
    pub fn of(runs: usize, frames: usize, held: Held<S, A>, with: X) -> Self {
        Self { lanes: vec![Lane { held, with, spent: Spent::default(), rested: None, kept: false, runs: (0..runs).collect(), did: vec![Vec::new()] }], trials: 0, frame: 0, frames, done: FxMap::default(), kept: FxSet::default() }
    }

    /// Whether every run has come to rest.
    pub fn rest(&self) -> bool {
        self.lanes.iter().all(|lane| lane.rested.is_some())
    }

    /// Has each run that goes on do `what`.
    pub fn each(&mut self, what: &mut dyn FnMut(&mut Lane<S, A, X>)) {
        self.lanes.iter_mut().filter(|lane| lane.rested.is_none()).for_each(what);
    }

    /// Begins a frame.
    pub fn frame(&mut self) {
        self.frame += 1;
        for lane in self.lanes.iter_mut().filter(|lane| lane.rested.is_some() && !lane.kept) {
            lane.kept = true;
            self.kept.extend(lane.did[lane.rests_from()..].iter().flatten().map(|&(_, trial)| trial));
        }
        self.each(&mut |lane| lane.did.push(Vec::new()));
    }

    /// Forgets which trials the runs went through but in the last frame.
    pub fn forget(&mut self) {
        self.each(&mut |lane| _ = lane.did.drain(..lane.did.len() - 1));
    }

    /// Has every run that goes on through the section.
    pub fn section(&mut self, Section { at, part, fresh, answers }: &Section, runs: &mut dyn Runs<S, A, X>) {
        let done = self.done.entry(*at).or_default();
        // What went before the first frame is never gone round again, and is in every run at rest.
        done.retain(|trial| {
            let keeps = trial.last == 0 || trial.last + self.frames >= self.frame;
            if !keeps && !self.kept.contains(&trial.at) {
                runs.gone(trial.at);
            }
            keeps
        });
        let mut next = 0;
        while next < self.lanes.len() {
            let lane = &mut self.lanes[next];
            next += 1;
            if lane.rested.is_some() {
                continue;
            }
            let shader = lane.runs[0];
            // Trials often ask the same questions under different shaders. The
            // answers for this shader are valid only for this section and lane.
            let mut last: Option<(&Asked, Vec<Value>)> = None;
            let again = done.iter().rposition(|trial| {
                if !lane.held.enters(&trial.done, fresh) {
                    return false;
                }
                let asked = &trial.done.asked;
                if let Some((had, told)) = &last {
                    if *had == asked {
                        return *told == trial.told;
                    }
                }
                let told = answers(asked, shader);
                let same = told == trial.told;
                last = Some((asked, told));
                same
            });
            let spent = lane.spent.clone();
            let which = again.unwrap_or_else(|| {
                let one = runs.run(lane, shader);
                done.push(Trial { told: answers(&one.asked, shader), done: one, at: self.trials, last: self.frame });
                self.trials += 1;
                done.len() - 1
            });
            done[which].last = self.frame;
            let Trial { done: one, told, at, .. } = &done[which];
            let (alike, apart): (Vec<usize>, Vec<usize>) = lane.runs.iter().partition(|&&run| run == shader || answers(&one.asked, run) == *told);
            let other = (!apart.is_empty()).then(|| {
                let mut other = Lane { runs: apart, spent, ..lane.clone() };
                other.held.put(one, 0);
                other
            });
            lane.runs = alike;
            if again.is_some() {
                lane.spent.statement();
                runs.again(lane, *at);
                lane.held.put(one, 1);
            }
            lane.did.last_mut().into_iter().for_each(|frame| frame.push((*part, *at)));
            self.lanes.extend(other);
        }
    }

    /// Of `parts` parts under each of `runs` runs, the trials that make up what the part does at rest, those before the
    /// first frame after them.
    pub fn did(&self, parts: usize, runs: usize) -> Vec<Vec<Vec<usize>>> {
        let mut of = vec![vec![Vec::new(); runs]; parts];
        for lane in &self.lanes {
            for &(part, trial) in lane.did[lane.rests_from()..].iter().chain(&lane.did[..1]).flatten() {
                part.iter().for_each(|&part| lane.runs.iter().for_each(|&run| of[part][run].push(trial)));
            }
        }
        of
    }

    /// The runs no condition told apart, and by frame, what went before the first among them, the trials they went
    /// through.
    pub fn alike(&self) -> impl Iterator<Item = (&[usize], impl Iterator<Item = (usize, usize)> + '_)> {
        self.lanes.iter().map(|lane| (&lane.runs[..], lane.went()))
    }

    /// The first of the runs.
    pub fn into_first(self) -> Lane<S, A, X> {
        self.lanes.into_iter().next().expect("a run")
    }
}

impl<S, A, X> Lane<S, A, X> {
    /// Each trial it went through, by the frame, what went before the first one 0.
    pub fn went(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.did.iter().enumerate().flat_map(|(frame, did)| did.iter().map(move |&(_, trial)| (frame, trial)))
    }

    /// The first of the frames it goes round in at rest.
    pub fn rests_from(&self) -> usize {
        self.did.len() - self.rested.unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Counted(Vec<usize>);

    impl Runs<(), usize, ()> for Counted {
        fn run(&mut self, lane: &mut Lane<(), usize, ()>, _: usize) -> Done<(), usize> {
            lane.spent.statement();
            let before = std::mem::replace(&mut lane.held.aside, 1);
            Done { asked: Asked::default(), values: Vec::new(), savers: Vec::new(), aside: [before, 1] }
        }

        fn again(&mut self, _: &Lane<(), usize, ()>, _: usize) {}

        fn gone(&mut self, trial: usize) {
            self.0.push(trial);
        }
    }

    fn lanes(runs: usize) -> Lanes<(), usize, ()> {
        Lanes::of(runs, 2, Held { values: Vec::new(), savers: Vec::new(), aside: 0 }, ())
    }

    fn statements(count: usize) -> String {
        let spent = Spent::default();
        (0..count).for_each(|_| spent.statement());
        format!("{spent:?}")
    }

    #[test]
    fn equal_questions_share_answers_only_within_one_shader_search() {
        let calls = std::cell::Cell::new(0);
        let answers = |_: &Asked, run: usize| {
            calls.set(calls.get() + 1);
            vec![Value::Num(run as f64)]
        };
        let mut lanes = lanes(4);
        lanes.section(&Section { at: 0, part: Some(0), fresh: &|_| false, answers: &answers }, &mut Counted::default());
        // Four trials, six checks to split the remaining runs and three searches
        // through prior trials. A search answers the same questions once.
        assert_eq!(lanes.trials, 4);
        assert_eq!(calls.get(), 4 + 6 + 3);
    }

    #[test]
    fn a_run_told_from_another_is_charged_for_its_own_work_alone() {
        let mut lanes = lanes(4);
        lanes.section(&Section { at: 0, part: Some(0), fresh: &|_| false, answers: &|_, run| vec![Value::Num(run as f64)] }, &mut Counted::default());
        let spent: Vec<String> = lanes.lanes.iter().map(|lane| format!("{:?}", lane.spent)).collect();
        assert_eq!(spent, vec![statements(1); 4]);
    }

    #[test]
    fn a_section_entered_as_in_a_frame_before_leaves_what_it_left_there_for_a_statement_s_work() {
        let (mut lanes, mut counted) = (lanes(1), Counted::default());
        for _ in 0..3 {
            lanes.each(&mut |lane| lane.held.aside = 0);
            lanes.frame();
            lanes.section(&Section { at: 0, part: Some(0), fresh: &|_| false, answers: &|_, _| Vec::new() }, &mut counted);
        }
        let trials: Vec<_> = lanes.lanes[0].went().collect();
        let lane = lanes.into_first();
        assert_eq!((trials, format!("{:?}", lane.spent), lane.held.aside), (vec![(1, 0), (2, 0), (3, 0)], statements(3), 1));
    }

    #[test]
    fn a_trial_no_run_went_through_in_the_last_frames_is_gone() {
        let (mut lanes, mut counted) = (lanes(1), Counted::default());
        for frame in 1..=5 {
            lanes.each(&mut |lane| lane.held.aside = 10 * frame);
            lanes.frame();
            lanes.section(&Section { at: 0, part: Some(0), fresh: &|_| false, answers: &|_, _| Vec::new() }, &mut counted);
        }
        assert_eq!(counted.0, [0, 1]);
    }
}
