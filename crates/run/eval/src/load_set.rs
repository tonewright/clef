// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use fx_hash::{FxMap, FxSet};
use xxmi_logic::{symbolic::input, Diagram};

use super::conditions::{away, Conditions, Given, ITSELF};
use xxmi_menu::{Clicks, Menu};
use xxmi_given::Inputs;
use xxmi_program::{shared_binding, shared_variable, Reach, Program};
use xxmi_framework_table::Framework;
use xxmi_host::{Host, Scene};

mod worked;
pub use worked::Worked;

// A value one ini computes from another's reaches the next a round later, so a chain of inis takes one each.
const ROUNDS: std::ops::RangeInclusive<usize> = 4..=16;

type Set<'a> = (&'a [&'a Program], &'a [&'a dyn Host], &'a [Reach]);

/// A load set worked out, holding what reading it again under [`Inputs::takes_written`] takes from this read.
pub struct Read<'a> {
    /// What each ini's lines run under.
    pub found: Vec<Conditions>,
    from: (&'a Framework, &'a [Program], &'a Inputs, &'a Worked),
    known: worked::Known,
    given: Vec<Given>,
    kept: Kept,
}

/// What each program of a load set was given by the others once their answers agreed.
#[derive(Clone)]
pub struct Settled(Vec<Given>);

impl Settled {
    /// Whether a value one of the programs was given depends on the variable `name`.
    pub fn follows(&self, name: &str) -> bool {
        self.0.iter().any(|given| given.variables.values().any(|value| value.support().contains(&name)) || given.held.values().any(|held| held.support().contains(&name)))
    }
}

#[derive(Default)]
struct Kept {
    met: bool,
    runs: FxMap<usize, Vec<(Given, Conditions)>>,
}

impl Kept {
    fn retire(&mut self, at: usize, given: Given, run: Conditions) {
        self.met |= run.met_written;
        if !run.met_written {
            self.runs.entry(at).or_default().push((given, run));
        }
    }
}

impl Read<'_> {
    /// What this read settled on, for another of the same programs to start from.
    pub fn settled(&self) -> Settled {
        Settled(self.given.clone())
    }

    /// The same load set under [`Inputs::takes_written`], `None` where no run of it met what that decides. A run that met
    /// nothing of it is taken from this read for what it was given, so a program another's answer moves is still run.
    pub fn taking_written(&self) -> Option<Vec<Conditions>> {
        let (framework, programs, inputs, worked) = self.from;
        self.kept.met.then(|| {
            let written = Inputs { takes_written: true, ..inputs.clone() };
            let kept = |at: usize, given: &Given| self.kept.runs.get(&at)?.iter().find(|(had, _)| had == given).map(|(_, run)| run.clone());
            settled(framework, programs, &written, &|set, at, given| kept(at, given).unwrap_or_else(|| worked.conditions(framework, set, (&self.known, at), &written, given)), (None, Some(&self.given))).0
        })
    }

    /// Each ini's menu, a click read from where this read came to rest: `tables`
    /// are what `xxmi_kinds::clicked` gives, one a program. An ini whose frame reaches no hit test has no button.
    pub fn clicks(&self, tables: &[Clicks]) -> Vec<Menu> {
        let (framework, programs, inputs, worked) = self.from;
        if tables.iter().all(Clicks::is_empty) {
            return vec![Menu::default(); programs.len()];
        }
        let all: Vec<&Program> = programs.iter().collect();
        let scenes: Vec<Scene> = programs.iter().map(|program| Scene::drawing(framework, program)).collect();
        let hosts: Vec<&dyn Host> = scenes.iter().map(|scene| scene as &dyn Host).collect();
        let reach = xxmi_program::reaching(&all);
        (0..programs.len())
            .map(|at| {
                let away = away(&reach, at);
                let reached = (0..programs.len()).any(|q| !tables[q].is_empty() && (q == at || away.get(q).copied().unwrap_or(false)));
                if reached { worked.clicks(framework, (&all, &hosts, &reach), (&self.known, at), (inputs, &self.given[at]), tables) } else { Menu::default() }
            })
            .collect()
    }

    /// [`Self::clicks`], and what `other` gives, both at once where an ini has a click to read.
    pub fn clicks_beside<T: Send>(&self, tables: &[Clicks], other: impl Fn() -> T + Sync) -> (Vec<Menu>, T) {
        match tables.iter().all(Clicks::is_empty) {
            true => (self.clicks(tables), other()),
            false => side_by_side::both(|| self.clicks(tables), other),
        }
    }
}

/// [`crate::conditions`] for each of a mod's inis run as one load set: a value one of them computes and another reads or
/// only declares is read as what it computes, one only declared starts where it is declared, a resource one of them
/// fills holds what it fills it with for the others, and a `run` of a list another of them holds runs that list. A
/// program's conditions `worked` holds are taken from it, and those worked out here kept in it.
pub fn read<'a>(framework: &'a Framework, programs: &'a [Program], inputs: &'a Inputs, worked: &'a Worked) -> Read<'a> {
    read_from(framework, programs, inputs, worked, None)
}

/// [`read`] starting from what a read of the same programs settled on, where given: a round fewer where it settles there
/// too.
pub fn read_from<'a>(framework: &'a Framework, programs: &'a [Program], inputs: &'a Inputs, worked: &'a Worked, from: Option<&Settled>) -> Read<'a> {
    let mut kept = Kept::default();
    let from = from.map(|from| &*from.0).filter(|from| from.len() == programs.len());
    let known = worked.known(&programs.iter().collect::<Vec<_>>());
    let (found, given) = settled(framework, programs, inputs, &|set, at, given| worked.conditions(framework, set, (&known, at), inputs, given), (Some(&mut kept), from));
    Read { found, from: (framework, programs, inputs, worked), known, given, kept }
}

fn settled(framework: &Framework, programs: &[Program], inputs: &Inputs, work: &(dyn Fn(Set<'_>, usize, &Given) -> Conditions + Sync), (mut keep, from): (Option<&mut Kept>, Option<&[Given]>)) -> (Vec<Conditions>, Vec<Given>) {
    let all: Vec<&Program> = programs.iter().collect();
    let scenes: Vec<Scene> = programs.iter().map(|program| Scene::drawing(framework, program)).collect();
    let hosts: Vec<&dyn Host> = scenes.iter().map(|scene| scene as &dyn Host).collect();
    let reach = xxmi_program::reaching(&all);
    let (bound, beside): (Vec<FxSet<String>>, Vec<FxSet<String>>) = (0..programs.len()).map(|at| bound(&all, &reach, at)).unzip();
    let set = (&all[..], &hosts[..], &reach[..]);
    let starts = xxmi_given::starts(&all, &beside);
    let fixed = xxmi_given::fixed(&all, inputs);
    let first = |at: usize| {
        let reads = |name: &&String| programs[at].index.slots.contains_key(*name) || beside[at].contains(*name);
        Given { variables: fixed.iter().filter(|(name, _)| reads(name)).map(|(name, value)| (name.clone(), value.clone())).collect(), starts: starts[at].clone(), ..Given::default() }
    };
    let mut read: Vec<Given> = from.map_or_else(|| (0..programs.len()).map(first).collect(), <[Given]>::to_vec);
    let mut found: Vec<Conditions> = side_by_side::side_by_side(&(0..programs.len()).collect::<Vec<_>>(), |&at| work(set, at, &read[at]));
    let rounds = programs.len().clamp(*ROUNDS.start(), *ROUNDS.end());
    for round in 0..=rounds {
        let given = xxmi_given::agreed(found.iter().map(|one| &one.rest).chain([&fixed]));
        let held = xxmi_given::agreed(found.iter().map(|one| &one.held));
        let mut asked: Vec<(usize, Given)> = Vec::new();
        for (at, program) in programs.iter().enumerate() {
            let reads = |name: &String| {
                let slot = *program.index.slots.get(name)?;
                (!program.written_past_constants[slot] && !inputs.values.contains_key(name) && !inputs.hosted.contains(name)).then_some(slot as u32)
            };
            let variables = given
                .iter()
                .filter_map(|(name, value)| {
                    let itself = value.leaves().any(|&leaf| leaf == ITSELF);
                    let Some(slot) = reads(name) else {
                        let theirs = beside[at].contains(name) && !itself && !inputs.values.contains_key(name) && !inputs.hosted.contains(name);
                        return theirs.then(|| (name.clone(), value.clone()));
                    };
                    let mine = if itself { value.bind(|&leaf| if leaf == ITSELF { input(slot) } else { Diagram::leaf(leaf) }) } else { value.clone() };
                    Some((name.clone(), mine))
                })
                .collect();
            let held = held.iter().filter(|(name, _)| bound[at].contains(*name) && !found[at].held.contains_key(*name)).map(|(name, holds)| (name.clone(), holds.clone())).collect();
            let mine = Given { variables, held, starts: starts[at].clone() };
            if mine != read[at] {
                asked.push((at, mine));
            }
        }
        if asked.is_empty() {
            break;
        }
        if round == rounds {
            for (at, mine) in &asked {
                let moving = mine.variables.iter().filter(|(name, value)| read[*at].variables.get(*name) != Some(value)).map(|(name, _)| name.clone());
                found[*at].give_up(moving);
            }
            break;
        }
        let runs: Vec<Conditions> = side_by_side::side_by_side(&asked, |(at, mine)| work(set, *at, mine));
        for ((at, mine), run) in asked.into_iter().zip(runs) {
            let (given, was) = (std::mem::replace(&mut read[at], mine), std::mem::replace(&mut found[at], run));
            if let Some(kept) = keep.as_deref_mut() {
                kept.retire(at, given, was);
            }
        }
    }
    if let Some(kept) = keep {
        kept.met |= found.iter().any(|one| one.met_written);
        if kept.met {
            found.iter().zip(&read).enumerate().filter(|(_, (one, _))| !one.met_written).for_each(|(at, (one, given))| kept.retire(at, given.clone(), one.clone()));
        }
    }
    let held = xxmi_given::agreed(found.iter().map(|one| &one.held));
    for one in &mut found {
        for (name, holds) in &held {
            one.holds.entry(name.clone()).or_insert_with(|| holds.clone());
        }
    }
    (found, read)
}

fn bound(programs: &[&Program], reach: &[Reach], at: usize) -> (FxSet<String>, FxSet<String>) {
    let away = away(reach, at);
    let ran = || programs.iter().enumerate().filter(|(q, _)| *q == at || away.get(*q).copied().unwrap_or(false));
    let bindings = ran().flat_map(|(_, program)| (0..program.index.bindings.len()).map(|b| shared_binding(program, b))).collect();
    let theirs = ran().filter(|(q, _)| *q != at).flat_map(|(_, program)| (0..program.index.names.len()).filter_map(|slot| shared_variable(program, slot).map(str::to_string))).collect();
    (bindings, theirs)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod copies_tests;
