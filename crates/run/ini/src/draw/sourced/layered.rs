// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The ways to a draw some layer reaches: a layer's read without the part's sheet
//! registers, so it does not split by the part's sheets, and what it binds there folded over its own shaders' ways
//! alone; every other way read whole.

use xxmi_eval::{Binding, Conditions, Run, Shader};

pub(super) type Layers<'c> = Vec<(Vec<&'c Shader>, Folded<'c>)>;

type Folded<'a> = (Vec<(u32, Binding<'a>)>, Vec<(u32, Vec<String>)>, Rowed<'a>);

type Taken<'a, 't> = (&'t [(u32, Binding<'a>)], &'t [(u32, Vec<String>)]);

type Rowed<'a> = Vec<(String, Option<xxmi_logic::Rows<Binding<'a>>>)>;

pub(super) fn split<'c>(read: impl Iterator<Item = Run<'c>>, all: Vec<Run<'c>>) -> (Vec<Run<'c>>, Vec<Run<'c>>) {
    let mut layered = Some(read.filter(xxmi_shaded::layer));
    let (mut runs, mut layers) = (Vec::new(), Vec::new());
    for run in all {
        match xxmi_shaded::layer(&run) {
            true => {
                runs.extend(layered.take().into_iter().flatten());
                layers.push(run);
            }
            false => runs.push(run),
        }
    }
    (runs, layers)
}

pub(super) fn folded<'c>(layers: Vec<Run<'c>>, sheets: &[Option<u32>], conditions: &Conditions) -> Layers<'c> {
    let mut own: Vec<(Vec<&'c Shader>, Vec<Run<'c>>)> = Vec::new();
    for run in layers {
        match own.iter_mut().find(|(shaders, _)| *shaders == run.shaders) {
            Some((_, ways)) => ways.push(run),
            None => own.push((run.shaders.clone(), vec![run])),
        }
    }
    own.into_iter().map(|(shaders, ways)| (shaders, fold(&ways, sheets, conditions))).collect()
}

pub(super) fn of<'l, 'c>(layers: &'l Layers<'c>, run: &Run) -> xxmi_shaded::Besides<'l, 'c> {
    match layers.iter().find(|(shaders, _)| *shaders == run.shaders) {
        Some((_, (agreed, mirrors, rowed))) => (agreed, mirrors, rowed),
        None => (&[], &[], &[]),
    }
}

fn fold<'a>(every: &[Run<'a>], sheets: &[Option<u32>], conditions: &Conditions) -> Folded<'a> {
    let agreed = agreed(every, sheets);
    let mirrors = super::mirrored::mirrored(every, sheets, &agreed, conditions);
    let rowed = by_way(every, sheets, (&agreed, &mirrors), conditions);
    (agreed, mirrors, rowed)
}

fn agreed<'a>(runs: &[Run<'a>], sheets: &[Option<u32>]) -> Vec<(u32, Binding<'a>)> {
    let Some((first, rest)) = runs.split_first() else { return Vec::new() };
    let sheet = |slot: u32| sheets.get(slot as usize).is_some_and(Option::is_some);
    let at = |run: &Run<'a>, slot: u32| run.bound.iter().find(|(had, _)| *had == slot).map(|(_, held)| *held);
    first
        .bound
        .iter()
        .filter(|(slot, held)| sheet(*slot) && matches!(held, Binding::Resource(_)))
        .filter(|(slot, held)| rest.iter().all(|run| at(run, *slot).as_ref() == Some(held)))
        .cloned()
        .collect()
}

fn by_way<'a>(runs: &[Run<'a>], sheets: &[Option<u32>], (agreed, mirrors): Taken<'a, '_>, conditions: &Conditions) -> Rowed<'a> {
    let taken = |slot: u32| agreed.iter().any(|(had, _)| *had == slot) || mirrors.iter().any(|(had, _)| *had == slot);
    let sheet = |slot: u32| sheets.get(slot as usize).is_some_and(Option::is_some) && !taken(slot);
    let held = |run: &Run<'a>| run.bound.iter().filter(|(slot, held)| sheet(*slot) && *held != Binding::Game).filter_map(|(slot, held)| Some((conditions.named(*slot)?.to_string(), *held))).collect();
    let ways: Vec<xxmi_shaded::Way<Binding<'a>>> = runs.iter().map(|run| (run.when.clone().into_owned(), held(run))).collect();
    xxmi_shaded::by_way(&ways, &|ways| conditions.any_of(ways))
}
