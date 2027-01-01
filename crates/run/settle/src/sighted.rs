// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a detected variable settles to for each set of the meshes it watches for on screen: the program run once for each set, so a caller that knows which meshes a figure draws reads the
//! variable off, without the program.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use xxmi_framework_table::Framework;
use xxmi_host::{Host, Scene};
use xxmi_program::Program;
use xxmi_kinds::{Kind, Sighted, Variable};

use super::flow::{Flow, Inis};
use super::concrete::{column, wired, Column, Wired};
use super::{settle_in, trimmed::trimmed};

// Hashes one variable may depend on before it is left unresolved: each set of them is a run of the program.
const WATCHED: usize = 10;

type Drawn = (Vec<usize>, Option<usize>);

pub(super) fn sighted(framework: &Framework, programs: &[&Program], variables: &mut [Variable]) {
    let detected: Vec<usize> = (0..variables.len()).filter(|&at| variables[at].kind == Kind::Detected).collect();
    let watched: Vec<String> = programs.iter().flat_map(|program| program.hashes()).collect::<BTreeSet<_>>().into_iter().collect();
    if detected.is_empty() || watched.is_empty() {
        return;
    }
    let names: Vec<String> = detected.iter().map(|&at| variables[at].name.clone()).collect();
    let keys: Vec<(String, f64)> = variables.iter().filter(|v| matches!(v.kind, Kind::Key | Kind::Menu | Kind::Slider)).flat_map(|v| v.values.iter().filter(|&&value| value != v.default).map(|&value| (v.name.clone(), value))).collect();
    let reach = xxmi_program::reaching(programs);
    let inis = Inis { programs, reach: &reach };
    let flow = Flow::of(inis);
    let named: Vec<Option<u32>> = names.iter().map(|name| flow.named(name)).collect();
    let trimmed = trimmed(inis, &flow, &named.iter().flatten().copied().collect::<Vec<_>>());
    let ran: Vec<&Program> = trimmed.as_ref().map_or_else(|| programs.to_vec(), |trimmed| trimmed.iter().collect());
    let (wired, mut columns) = (wired(&ran, trimmed.is_none()), Columns::new());
    let mut runs: BTreeMap<Drawn, Vec<Option<f64>>> = BTreeMap::new();
    let mut run = |on: Vec<usize>, key: Option<usize>| {
        let pin = key.map(|at| (keys[at].0.as_str(), keys[at].1));
        runs.entry((on.clone(), key)).or_insert_with(|| settled_with(framework, ((programs, &ran), &wired, &mut columns), &on.iter().map(|&bit| watched[bit].clone()).collect(), &names, pin)).clone()
    };
    let moves: Vec<BTreeSet<u32>> = watched.iter().map(|hash| flow.moved_by(inis, hash)).collect();
    let none = run(Vec::new(), None);
    for (at, &variable) in detected.iter().enumerate() {
        let relevant: Vec<usize> = (0..watched.len()).filter(|&bit| named[at].is_some_and(|name| moves[bit].contains(&name))).collect();
        if relevant.is_empty() || relevant.len() > WATCHED {
            continue;
        }
        let drawn = |seen: usize| -> Vec<usize> { relevant.iter().enumerate().filter(|(i, _)| seen >> i & 1 == 1).map(|(_, &bit)| bit).collect() };
        let values: Vec<Option<f64>> = (0..1usize << relevant.len()).map(|seen| run(drawn(seen), None)[at]).collect();
        let known: Vec<f64> = values.iter().flatten().copied().collect();
        let last = values[values.len() - 1];
        let with = |bit: usize, base: &[usize]| -> Vec<usize> { let mut on = base.to_vec(); on.push(bit); on.sort_unstable(); on };
        let feeding = named[at].map(|name| flow.feeding(name)).unwrap_or_default();
        let others: Vec<usize> = (0..watched.len()).filter(|bit| !relevant.contains(bit)).collect();
        if known.iter().any(|v| *v != known[0])
            && values[0] == none[at]
            && others.iter().all(|&bit| run(with(bit, &[]), None)[at] == values[0] && run(with(bit, &relevant), None)[at] == last)
            && (0..keys.len()).filter(|&key| flow.named(&keys[key].0).is_some_and(|key| feeding.contains(&key))).all(|key| (0..values.len()).filter(|&seen| values[seen].is_some()).all(|seen| run(drawn(seen), Some(key))[at] == values[seen]))
        {
            variables[variable].sighted = Some(Sighted { hashes: relevant.iter().map(|&bit| watched[bit].clone()).collect(), values });
        }
    }
}

type Columns = BTreeMap<(usize, BTreeSet<String>), Rc<Column>>;

fn settled_with(framework: &Framework, ((programs, ran), wired, columns): ((&[&Program], &[&Program]), &Wired, &mut Columns), seen: &BTreeSet<String>, names: &[String], pin: Option<(&str, f64)>) -> Vec<Option<f64>> {
    let sections: Vec<BTreeSet<String>> = programs.iter().map(|program| program.sections_of(seen)).collect();
    let scenes: Vec<Scene> = programs.iter().zip(&sections).map(|(program, sections)| Scene::sighted(framework, program, sections)).collect();
    let hosts: Vec<&dyn Host> = scenes.iter().map(|scene| scene as &dyn Host).collect();
    let held: Vec<Rc<Column>> = sections.iter().enumerate().map(|(p, sections)| Rc::clone(columns.entry((p, sections.clone())).or_insert_with(|| Rc::new(column(programs, programs[p], hosts[p]))))).collect();
    let (nothing, pinned_to) = (BTreeMap::new(), pin.map(|(key, value)| BTreeMap::from([(key.to_string(), value)])));
    let pinned: Vec<&BTreeMap<String, f64>> = programs.iter().map(|program| pinned_to.as_ref().filter(|p| p.keys().all(|key| program.index.slots.contains_key(key))).unwrap_or(&nothing)).collect();
    let ordered = |reversed| {
        let mut sections = xxmi_host::order(programs, &hosts, reversed);
        sections.retain(|&(p, at, _)| !ran[p].sections[at].body.is_empty() || ran[p].sections[at].name == "present");
        sections
    };
    let rests = settle_in((wired, &held.iter().map(|column| &**column).collect::<Vec<_>>()), ran, &hosts, &pinned, [false, true].map(ordered));
    names.iter().map(|name| rests.iter().find_map(|rest| rest.felt_at_rest(name))).collect()
}
