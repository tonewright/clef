// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The frames of a run, or of a run for each shader the ini tells apart, side by side, each to its own rest. A section one
//! of the last frames ran is not run again where it is entered alike: what it left, and what it told, are taken. The
//! frames a click is read by are run so too.

use std::collections::BTreeSet;
use std::rc::Rc;

use fx_hash::{FxMap, FxSet};
use xxmi_host::filters::{Pinned, Pins};
use xxmi_composing::Taken;
use xxmi_menu::Form;
use xxmi_program::resolved;
use xxmi_tried::{Done, Held, Lane, Lanes, Met, Runs, Section};

use super::super::super::CYCLE;
use super::super::super::expr::Expr;
use super::super::super::symbolic::{Joins, Sym};
use super::super::When;
use super::saved::Saver;
use super::shots::{again, Shots};
use super::{Machine, Path, Resting};

#[derive(Default)]
pub(crate) struct Under<'j> {
    pub(crate) pins: Option<&'j Pins>,
    pub(crate) tries: &'j [Vec<Pinned>],
    pub(crate) joins: Option<&'j Joins>,
}

#[derive(Clone)]
pub(super) struct With {
    loose: Vec<usize>,
    pub(super) resting: Resting,
}

pub(super) type One = Lane<Saver, Aside, With>;
type PinsAt = FxMap<(usize, usize), usize>;

#[derive(Clone, Default, PartialEq)]
pub(super) struct Aside {
    pub(super) made: FxMap<usize, When>,
    pub(super) forms: FxMap<usize, (Form, Vec<usize>)>,
}

pub(super) struct Laps<'a> {
    pub(super) lanes: Lanes<Saver, Aside, With>,
    pub(super) took: Vec<Took>,
    apart: Option<Apart<'a>>,
    reset_by_any: Vec<usize>,
    reset_by_ours: Vec<usize>,
}

#[derive(Default)]
pub(super) struct Took {
    pub(super) ran: FxMap<usize, When>,
    pub(super) shots: Shots,
    pub(super) reached: FxSet<usize>,
    pub(super) taken: Vec<Taken>,
    pub(super) wrote: Vec<(usize, u32, Sym)>,
    pub(super) present: Option<Vec<(usize, Option<Sym>)>>,
    cuts: [Vec<f64>; 2],
}

impl Took {
    pub(super) fn after(&mut self, later: &Took) {
        self.ran_too(&later.ran);
        later.shots.iter().for_each(|(at, shots)| {
            let had = self.shots.entry(*at).or_default();
            shots.iter().for_each(|shot| again(had, shot.clone()));
        });
        self.reached.extend(&later.reached);
    }

    pub(super) fn ran_too(&mut self, ran: &FxMap<usize, When>) {
        for (&at, when) in ran {
            self.ran.entry(at).and_modify(|had| *had = had.or(when)).or_insert_with(|| when.clone());
        }
    }
}

#[derive(Clone, Copy)]
enum Step {
    Constants,
    Away,
    Section(usize, bool),
}

struct Entering<'m, 'a> {
    machine: &'m mut Machine<'a>,
    took: &'m mut Vec<Took>,
    step: Step,
    pins: Option<(usize, &'m PinsAt, &'a [Pinned])>,
}

impl Runs<Saver, Aside, With> for Entering<'_, '_> {
    fn run(&mut self, lane: &mut One, shader: usize) -> Done<Saver, Aside> {
        let Self { machine, step, pins, .. } = self;
        if let Some((part, pins, choices)) = *pins {
            machine.pin(pins, part, &choices[shader % choices.len()]);
        }
        let before = lane.held.aside.clone();
        let cuts = machine.click.as_ref().map(|click| click.cuts.each_ref().map(Vec::len));
        machine.change(lane);
        machine.values.touched();
        machine.savers.touched();
        match *step {
            Step::Constants => machine.constants(&Path::root()),
            Step::Away => machine.presents_away(),
            Step::Section(at, certain) => machine.section(at, certain),
        }
        let values = machine.values.touched().into_iter().map(|(cell, had)| (cell, [had, machine.values[cell].clone()])).collect();
        let savers = machine.savers.touched().into_iter().map(|(cell, had)| (cell, [had, machine.savers[cell]])).collect();
        machine.change(lane);
        let took = std::mem::take(&mut machine.took);
        self.took.push(match (cuts, &machine.click) {
            (Some([across, down]), Some(click)) => Took { cuts: [click.cuts[0][across..].to_vec(), click.cuts[1][down..].to_vec()], ..Took::default() },
            _ => took,
        });
        Done { asked: machine.met.as_ref().map(|met| met.take()).unwrap_or_default(), values, savers, aside: [before, lane.held.aside.clone()] }
    }

    fn again(&mut self, lane: &One, trial: usize) {
        let Took { wrote, present, cuts, .. } = &self.took[trial];
        if let Some(click) = &mut self.machine.click {
            click.cuts.iter_mut().zip(cuts).for_each(|(had, cuts)| had.extend(cuts));
        }
        wrote.iter().for_each(|(run, binding, held)| self.machine.passes_wrote.wrote_over(*run, *binding, held));
        if let Some(present) = present {
            let mut values = lane.held.values.clone();
            present.iter().for_each(|(cell, value)| values[*cell].clone_from(value));
            self.machine.presented(values);
        }
    }

    // A picture last drawn in a frame before the rest is still what its texture holds.
    fn gone(&mut self, trial: usize) {
        let taken = std::mem::take(&mut self.took[trial].taken);
        self.took[trial] = Took { taken, ..Took::default() };
    }
}

struct Apart<'a> {
    choices: &'a [Vec<Pinned>],
    pins: Vec<PinsAt>,
}

impl<'a> Machine<'a> {
    pub(super) fn laps(&mut self, sections: &[(usize, bool)], given: &FxMap<String, Sym>, choices: &'a [Vec<Pinned>]) -> Laps<'a> {
        let mut laps = self.begun(choices);
        self.step(&mut laps, Step::Constants);
        self.each(&mut laps, &|machine, lane| {
            machine.lay_rest(given);
            lane.with.resting = Resting::from(machine.values.clone());
        });
        while !laps.lanes.rest() {
            self.each(&mut laps, &|machine, lane| lane.with.resting.frame(machine));
            self.frames += 1;
            self.holdings.sweep();
            self.lap(&mut laps, sections);
            self.each(&mut laps, &|machine, lane| lane.rested = lane.with.resting.after(machine));
        }
        laps
    }

    pub(super) fn begun(&mut self, choices: &'a [Vec<Pinned>]) -> Laps<'a> {
        let apart = (!choices.is_empty()).then(|| self.apart(choices));
        self.values.trace();
        self.savers.trace();
        let held = Held { values: self.values.clone(), savers: self.savers.clone(), aside: self.aside.clone() };
        let lanes = Lanes::of(choices.iter().map(Vec::len).max().unwrap_or(1), CYCLE, held, With { loose: Vec::new(), resting: Resting::from(Vec::new()) });
        let reset_by_any = (0..self.values.len()).filter(|&cell| self.engine.holds(cell) || self.pictured.flag == Some(cell)).collect();
        Laps { lanes, took: Vec::new(), apart, reset_by_any, reset_by_ours: self.forgotten() }
    }

    pub(super) fn lap(&mut self, laps: &mut Laps<'a>, sections: &[(usize, bool)]) {
        laps.lanes.frame();
        self.step(laps, Step::Away);
        sections.iter().for_each(|&(at, certain)| self.step(laps, Step::Section(at, certain)));
    }

    fn apart(&mut self, choices: &'a [Vec<Pinned>]) -> Apart<'a> {
        let names: BTreeSet<&str> = choices.iter().flatten().flatten().map(|(name, _)| name.as_str()).collect();
        let (programs, home) = self.beside.as_ref().map_or_else(|| (vec![self.program], 0), |b| (b.programs.to_vec(), b.home));
        let ranges = self.program.ranges();
        let pins = |part: usize| {
            let mut out = PinsAt::default();
            for (q, program) in programs.iter().enumerate().filter(|(q, _)| *q == home || self.beside.as_ref().is_some_and(|b| !b.atoms[*q].is_empty())) {
                let read = program.index.atoms.iter().map(|atom| resolved(atom, part.checked_sub(1).map(|at| ranges[at])));
                out.extend(read.enumerate().filter_map(|(atom, name)| Some(((q, atom), choices[part][0].iter().position(|(pin, _)| *pin == name)?))));
            }
            out
        };
        let pins = (0..choices.len()).map(pins).collect();
        self.met = Some(Rc::new(Met::none(programs, &names)));
        Apart { choices, pins }
    }

    pub(super) fn each(&mut self, laps: &mut Laps<'a>, what: &dyn Fn(&mut Self, &mut One)) {
        laps.lanes.each(&mut |lane| {
            self.change(lane);
            what(self, lane);
            self.change(lane);
        });
    }

    fn step(&mut self, Laps { lanes, took, apart, reset_by_any, reset_by_ours }: &mut Laps<'a>, step: Step) {
        let (number, part) = match step {
            Step::Away if self.beside.is_none() => return,
            Step::Constants => (0, 0),
            Step::Away => (1, 0),
            Step::Section(at, _) => (at + 2, crate::set_of(self.program, at, self.atom_sets.len())),
        };
        let fresh = |cell: usize| !matches!(step, Step::Constants) && reset_by_any.binary_search(&cell).is_ok() || matches!(step, Step::Section(..)) && reset_by_ours.contains(&cell);
        let pins = apart.as_ref().map(|apart| (part, &apart.pins[part], &apart.choices[part][..]));
        let met = self.met.clone();
        let answers = |asked: &_, run: usize| met.as_ref().zip(pins).map(|(met, (_, pins, choices))| met.answers(asked, pins, &choices[run % choices.len()])).unwrap_or_default();
        let hovering = self.click.as_ref().is_some_and(|click| click.hover);
        let section = Section { at: 2 * number + usize::from(hovering), part: (!matches!(step, Step::Away)).then_some(part), fresh: &fresh, answers: &answers };
        lanes.section(&section, &mut Entering { machine: self, took, step, pins });
    }

    pub(super) fn change(&mut self, lane: &mut One) {
        std::mem::swap(&mut *self.values, &mut lane.held.values);
        std::mem::swap(&mut *self.savers, &mut lane.held.savers);
        std::mem::swap(&mut self.aside, &mut lane.held.aside);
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
