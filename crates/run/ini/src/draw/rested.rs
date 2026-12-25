// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A mod's dressed draws, worked out again with the `persist` menu choices its keys read at rest, and kept so where
//! every draw and every key's writes come out the same.

use std::collections::BTreeSet;

use xxmi_eval::load_set::Settled;
use xxmi_eval::{Clicks, Conditions, Framework, Inputs, Menu, Program, Scene};
use xxmi_kinds::{Kind, Variable};
use xxmi_press::{written, Written};
use xxmi_world::Asking;

use super::{preceding, waiting, Condition, DrawCall, Draws, Loaded};

type Read<'a> = (&'a [Program], &'a [&'a str]);
type Run = (Vec<Conditions>, Vec<Draws>);

pub(super) fn chosen(framework: &Framework, sources: &[&str], loaded: Loaded, read: Read, (own, drawn_by, keyed): (usize, &BTreeSet<String>, bool), (variables, clicks): (&[Variable], &[Clicks]), (inputs, worked, asking): (Inputs, &xxmi_eval::load_set::Worked, &Asking<'_>)) -> (Run, Vec<Menu>) {
    let guarded = waiting::guarded(read.0);
    let read = (guarded.as_deref().unwrap_or(read.0), read.1);
    let dressed = |ran: waiting::Ran| dress(framework, sources, loaded.0, read, ran.run);
    let mut buttons = Vec::new();
    let menus: BTreeSet<String> = variables.iter().filter(|v| v.kind == Kind::Menu && inputs.values.contains_key(&v.name)).map(|v| v.name.to_ascii_lowercase()).collect();
    if let (false, _) | (_, true) = (keyed, menus.is_empty()) {
        let run = dressed(waiting::drawn(framework, sources, loaded, read, (own, drawn_by), (inputs, worked, asking), (keyed.then_some((clicks, &mut buttons)), &|_, _| true, None)).expect("every draw is wanted"));
        return (run, buttons);
    }
    let rested = |programs: &[Program], names: &BTreeSet<String>, clicks: Option<waiting::Clicked<'_>>, wanted: waiting::Wanted<'_>, first: Option<(&Settled, bool)>, asking: &Asking<'_>| {
        let mut resting = inputs.clone();
        resting.values.retain(|name, _| !names.contains(&name.to_ascii_lowercase()));
        resting.resting.extend(variables.iter().filter(|v| names.contains(&v.name.to_ascii_lowercase())).map(|v| v.name.clone()));
        waiting::drawn(framework, sources, loaded, (programs, read.1), (own, drawn_by), (resting, worked, asking), (clicks, wanted, first))
    };
    let mut first = rested(read.0, &BTreeSet::new(), Some((clicks, &mut buttons)), &|_, _| true, None, asking).expect("every draw is wanted");
    let (composing, settled, mixed) = (first.composing.take(), first.settled.clone(), first.mixed);
    let running = composing.as_deref().unwrap_or(read.0);
    let first = dressed(first);
    let programs = &read.0[..own];
    let told = told_apart(&menus, programs, (&first.0, &first.1));
    if told.is_empty() {
        return (first, buttons);
    }
    let writes: Vec<Written> = programs.iter().zip(&first.0).map(|(program, found)| written(program, found)).collect();
    let writing = |at: usize, found: &Conditions| written(&programs[at], found) == writes[at];
    let same = |again: &Run| (0..own).all(|at| writing(at, &again.0[at])) && again.1 == first.1;
    let refused: BTreeSet<&String> = told.iter().filter(|name| variables.iter().any(|v| v.name.eq_ignore_ascii_case(name) && refused(v, &inputs, (own, read.0, &first.0), &settled))).collect();
    let told: Vec<&String> = told.iter().collect();
    let (mut names, mut kept, mut next) = (BTreeSet::new(), None, 0);
    loop {
        let left = (next..told.len()).filter(|&at| !names.is_empty() || !refused.contains(told[at]));
        let wave: Vec<usize> = left.take(side_by_side::width()).collect();
        let Some(&last) = wave.last() else { break };
        let tried = side_by_side::side_by_side(&wave, |&at| {
            let mut with = names.clone();
            with.insert(told[at].clone());
            let trial = asking.trial();
            let again = rested(running, &with, None, &writing, Some((&settled, mixed)), &trial).map(dressed).filter(same);
            (again, trial.asked())
        });
        let mut tried = tried.into_iter().enumerate();
        // Past the first that comes out the same a trial is thrown away, and how many are is the threads' to say.
        let same = tried.find_map(|(at, (again, asked))| {
            asking.keep(asked);
            Some((at, again?))
        });
        match same {
            Some((at, again)) => {
                names.insert(told[wave[at]].clone());
                kept = Some(again);
                next = wave[at] + 1;
            }
            None => next = last + 1,
        }
    }
    (kept.unwrap_or(first), buttons)
}

fn dress(framework: &Framework, sources: &[&str], documents: &[&xxmi_syntax::Document], (programs, paths): Read, (found, mut draws): Run) -> Run {
    if let [_, _, ..] = sources {
        let dressings: Vec<_> = sources.iter().zip(documents).zip(programs).zip(&found).map(|(((source, document), program), conditions)| preceding::of(source, document, conditions, &Scene::drawing(framework, program))).collect();
        draws.iter_mut().enumerate().for_each(|(at, one)| preceding::dress(one, at, paths, &dressings));
    }
    (found, draws)
}

// Right only of a trial with no other choice at rest, whose steps the first run took and that trial does not. A trial
// starts from what the first run settled on, so a value there that follows the choice may never come to what it rests at.
fn refused(one: &Variable, inputs: &Inputs, (own, programs, found): (usize, &[Program], &[Conditions]), settled: &Settled) -> bool {
    let (at, values) = (one.default, inputs.values.get(&one.name).map_or(&[][..], Vec::as_slice));
    if !values.contains(&at) || inputs.copies.iter().any(|(copy, of)| *copy == one.name || *of == one.name) {
        return false;
    }
    let stood = |pressed: bool| found.iter().flat_map(move |found| found.stood(&one.name, pressed));
    let stands = stood(true).all(|to| to.is_finite()) && stood(false).next().is_some() && stood(false).all(|&to| to == at);
    let whole = values.iter().all(|v| v.fract() == 0.0 && v.abs() < f64::from(i32::MAX));
    let less = || programs[..own].iter().zip(found).any(|(program, found)| xxmi_press::writes_less(program, found, (&one.name, at as i32)));
    let known = stood(false).all(|to| to.is_nan() || values.contains(to));
    stands && whole && !settled.follows(&one.name) && less() || known && xxmi_press::only_steps(programs, &found[..own], (&one.name, values))
}

// A resting choice is no input of the run, so no draw of a trial can depend on it: a trial of a choice a draw of the
// first run depends on never comes out as the first run did.
fn told_apart(menus: &BTreeSet<String>, programs: &[Program], (found, draws): (&[Conditions], &[Draws])) -> BTreeSet<String> {
    let drawn: BTreeSet<String> = draws.iter().flat_map(|one| one.calls.iter().chain(&one.layers)).flat_map(ways).flat_map(|condition| condition.meaning().support()).map(str::to_ascii_lowercase).collect();
    let mut told = BTreeSet::new();
    for (program, found) in programs.iter().zip(found) {
        for position in program.keys().iter().flat_map(|k| found.pressed(&k.section)) {
            let pieces = position.groups.iter().flatten().map(|piece| &piece.when);
            for name in std::iter::once(&position.guard).chain(pieces).flat_map(|when| when.support()) {
                let name = name.to_ascii_lowercase();
                if menus.contains(&name) && !drawn.contains(&name) {
                    told.insert(name);
                }
            }
        }
    }
    told
}

fn ways(call: &DrawCall) -> impl Iterator<Item = &Condition> {
    std::iter::once(&call.condition).chain(&call.cut).chain(call.bound.iter().flatten().map(|way| &way.condition))
}
