// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A mod's draws worked out, and worked out again taking what a pass writes where one way waits on it;
//! none where what an ini's lines run under is not `wanted` either way, which is known before any draw is. One held
//! against a `first` run starts from what that settled on, and where that took nothing a pass writes is not worked out
//! again taking it.

use std::collections::BTreeMap;

use xxmi_eval::{load_set::Settled, Conditions};
use xxmi_menu::{Clicks, Menu};
use xxmi_given::Inputs;
use xxmi_program::Program;
use xxmi_host::Scene;
use xxmi_shaded::Refused;

use super::loaded::Loaded;
use super::{draws_in, lists, Draws};

pub(super) type Clicked<'a> = (&'a [Clicks], &'a mut Vec<Menu>);

pub(super) type Wanted<'a> = &'a dyn Fn(usize, &Conditions) -> bool;

pub(super) struct Ran {
    pub(super) run: (Vec<Conditions>, Vec<Draws>),
    pub(super) composing: Option<Vec<Program>>,
    pub(super) settled: Settled,
    pub(super) mixed: bool,
}

pub(super) fn drawn(loaded: Loaded, programs: &[Program], inputs: Inputs, (clicks, wanted, first): (Option<Clicked<'_>>, Wanted<'_>, Option<(&Settled, bool)>)) -> Option<Ran> {
    let Loaded { framework, sources, documents, registered, own, .. } = loaded;
    let every: Vec<&Program> = programs.iter().collect();
    let replays = xxmi_settle::Replays::of(framework, &every);
    let over = |found: &[Conditions]| {
        let elsewhere = lists::elsewhere(loaded, programs, found);
        side_by_side::side_by_side(&(0..own).collect::<Vec<_>>(), |&at| super::lanes::read(&replays, at, draws_in(sources[at], documents[at], &found[at], &Scene::drawing(framework, &programs[at]), (&elsewhere, at), &registered[at].repeated)))
    };
    let read = xxmi_eval::load_set::read_from(framework, programs, &inputs, loaded.worked, first.map(|(settled, _)| settled));
    let unwanted: Vec<usize> = (0..own).filter(|&at| !wanted(at, &read.found[at])).collect();
    if !unwanted.is_empty() {
        if first.is_some_and(|(_, mixed)| !mixed) {
            return None;
        }
        let again = read.taking_written();
        if unwanted.iter().any(|&at| again.as_ref().is_none_or(|again| !wanted(at, &again[at]))) {
            return None;
        }
    }
    let (found, draws) = read.clicks_beside(clicks.as_ref().map_or(&[], |(tables, _)| tables), || over(&read.found));
    if let Some((_, menus)) = clicks {
        *menus = found;
    }
    if let Some(composing) = composed(programs, &read.found, &draws) {
        let ran = drawn(loaded, &composing, inputs, (None, wanted, first))?;
        return Some(Ran { composing: ran.composing.or(Some(composing)), ..ran });
    }
    let again = if draws.iter().all(|one| one.remaps.undrawn == 0) { None } else { read.taking_written() };
    let settled = read.settled();
    let first = read.found;
    let Some(again) = again else { return Some(Ran { run: (first, draws), composing: None, settled, mixed: false }) };
    let mixed: Vec<Conditions> = first.iter().zip(again).enumerate().map(|(at, (first, again))| if draws.get(at).is_some_and(|read| read.remaps.undrawn != 0) { again } else { first.clone() }).collect();
    let redrawn = over(&mixed);
    let left = |read: &[Draws]| read.iter().map(|one| one.remaps.undrawn).sum::<usize>();
    let mixes = left(&redrawn) < left(&draws);
    Some(Ran { run: if mixes { (mixed, redrawn) } else { (first, draws) }, composing: None, settled, mixed: mixes })
}

pub(super) fn guarded(programs: &[Program]) -> Option<Vec<Program>> {
    let made: Vec<Option<Program>> = programs.iter().map(|program| program.composing(&program.guarded())).collect();
    made.iter().any(Option::is_some).then(|| made.into_iter().zip(programs).map(|(made, program)| made.unwrap_or_else(|| program.clone())).collect())
}

fn composed(programs: &[Program], found: &[Conditions], draws: &[Draws]) -> Option<Vec<Program>> {
    let live = |render: &Result<xxmi_shaded::Render, Refused>| match render {
        Ok(render) => render.left.iter().any(|(_, left)| *left == xxmi_shaded::Left::Picture),
        Err(why) => may_compose(why),
    };
    let refused = draws.iter().enumerate().flat_map(|(at, read)| read.renders.iter().filter(|(_, render)| live(render)).map(move |(section, _)| (at, section.to_ascii_lowercase())));
    let guarded = found.iter().enumerate().flat_map(|(home, found)| found.guarded().iter().map(move |(at, shader)| (at.unwrap_or(home), shader.clone())));
    let mut shaders: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    refused.chain(guarded).for_each(|(at, shader)| shaders.entry(at).or_default().push(shader));
    let mut more: Option<Vec<Program>> = None;
    for (at, shaders) in shaders {
        if let Some(made) = programs[at].composing(&shaders) {
            more.get_or_insert_with(|| programs.to_vec())[at] = made;
        }
    }
    more
}

fn may_compose(why: &Refused) -> bool {
    match why {
        Refused::Replaces | Refused::Stale | Refused::Worn(_) | Refused::Draws(_) | Refused::Unreached => true,
        Refused::Shared(_) | Refused::Undeclared(_) | Refused::Format(_) | Refused::Size(_) | Refused::VertexBuffer | Refused::Writes(_) | Refused::Gap(_) | Refused::DrawnBy(_) => false,
        Refused::Topology(_) | Refused::Instances(_) | Refused::Stage(_) | Refused::Stages | Refused::Blends(_) | Refused::Masked(_) | Refused::States(_) => false,
    }
}
