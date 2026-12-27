// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use fx_hash::{Fx, FxMap, FxSet};

use xxmi_logic::symbolic::Joins;
use super::super::conditions::{away, clicks_given, conditions_given, Conditions, Given};
use xxmi_menu::{Clicks, Menu};
use xxmi_given::Inputs;
use super::Set;
use xxmi_program::{Reach, Program};
use xxmi_framework_table::Framework;
use xxmi_host::{Host, Asked};

/// What a mod's load sets have worked out, for its other load sets: a program's conditions are a function of the
/// programs it reaches, the inputs they name, what it is given and what the game answers their tests, so a set holding
/// all of these again takes them, one another thread is still working out among them. The default keeps nothing.
#[derive(Default)]
pub struct Worked(Option<Mutex<Kept>>);

#[derive(Default)]
struct Kept {
    programs: Vec<Program>,
    alike: FxMap<u64, Vec<usize>>,
    reached: FxMap<u64, Vec<Reached>>,
}

struct Reached {
    framework: usize,
    programs: Vec<usize>,
    reach: Vec<Reach>,
    home: usize,
    worked: Vec<Arc<Run>>,
    joins: Arc<Joins>,
}

struct Run {
    asked: Arc<Asked>,
    inputs: Inputs,
    given: Given,
    found: OnceLock<Conditions>,
    menus: Mutex<Vec<(Vec<Clicks>, Menu)>>,
}

/// A load set's programs as [`Worked`] knows them, and what each asks of the game in it.
pub(super) struct Known(Vec<(usize, OnceLock<Arc<Asked>>)>);

impl std::fmt::Debug for Worked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Worked").field("keeping", &self.0.is_some()).finish_non_exhaustive()
    }
}

impl Worked {
    /// One that keeps what is worked out, for a mod read as several load sets or at several of the game's draws.
    pub fn keeping() -> Self {
        Self(Some(Mutex::default()))
    }

    /// How many runs it keeps: each one worked out once.
    pub fn runs(&self) -> usize {
        self.0.as_ref().map_or(0, |kept| held(kept).reached.values().flatten().map(|had| had.worked.len()).sum())
    }

    /// Lets go of everything kept. A read still running would file its work under another program's number, so none may be.
    pub fn forget(&mut self) {
        if let Some(kept) = &mut self.0 {
            *kept = Mutex::default();
        }
    }

    pub(super) fn known(&self, programs: &[&Program]) -> Known {
        let Some(kept) = &self.0 else { return Known(Vec::new()) };
        let mut kept = held(kept);
        let mut id = |program: &Program| {
            let mut hasher = Fx::default();
            (program.namespace(), program.nodes.len(), program.sections.len(), program.index.statements).hash(&mut hasher);
            let Kept { programs, alike, .. } = &mut *kept;
            let alike = alike.entry(hasher.finish()).or_default();
            alike.iter().copied().find(|&id| programs[id].says_as(program)).unwrap_or_else(|| {
                programs.push(program.clone());
                alike.push(programs.len() - 1);
                programs.len() - 1
            })
        };
        Known(programs.iter().map(|program| (id(program), OnceLock::new())).collect())
    }

    pub(super) fn conditions(&self, framework: &Framework, set: Set<'_>, known: (&Known, usize), inputs: &Inputs, given: &Given) -> Conditions {
        let ((programs, hosts, reach), at) = (set, known.1);
        let Some(kept) = &self.0 else { return conditions_given(programs, hosts, reach, at, (inputs, given), None) };
        let near = Near::of(set, at);
        run(kept, framework, &near, known, (&near.inputs(inputs, given), given)).0.found.get().expect("a run worked out").clone().renumbered(&near.at)
    }

    pub(super) fn clicks(&self, framework: &Framework, set: Set<'_>, known: (&Known, usize), (inputs, given): (&Inputs, &Given), tables: &[Clicks]) -> Menu {
        let ((programs, hosts, reach), at) = (set, known.1);
        let Some(kept) = &self.0 else { return clicks_given((programs, hosts, reach), at, (inputs, given), tables, None) };
        let near = Near::of(set, at);
        let (inputs, tables) = (near.inputs(inputs, given), near.at.iter().map(|&q| tables[q].clone()).collect::<Vec<_>>());
        let (run, joins) = run(kept, framework, &near, known, (&inputs, given));
        let had = |run: &Run| held(&run.menus).iter().find(|(had, _)| *had == tables).map(|(_, menu)| menu.clone());
        had(&run).unwrap_or_else(|| {
            let menu = clicks_given((&near.programs, &near.hosts, &near.reach), near.home, (&inputs, given), &tables, Some(&joins));
            held(&run.menus).push((tables, menu.clone()));
            menu
        })
    }
}

/// A program and those it reaches, all its run can read.
struct Near<'a> {
    at: Vec<usize>,
    home: usize,
    programs: Vec<&'a Program>,
    hosts: Vec<&'a dyn Host>,
    reach: Vec<Reach>,
}

impl<'a> Near<'a> {
    fn of((programs, hosts, reach): Set<'a>, home: usize) -> Self {
        let away = away(reach, home);
        let at: Vec<usize> = (0..programs.len()).filter(|&q| q == home || away[q]).collect();
        let local = |q: usize| at.binary_search(&q).expect("what a program reaches is near it");
        Self { home: local(home), programs: at.iter().map(|&q| programs[q]).collect(), hosts: at.iter().map(|&q| hosts[q]).collect(), reach: at.iter().map(|&q| reach[q].within(local)).collect(), at }
    }

    // What the run is given may turn on a switch none of its own programs names.
    fn inputs(&self, inputs: &Inputs, given: &Given) -> Inputs {
        let turns = given.variables.values().flat_map(|value| value.support()).chain(given.held.values().flat_map(|held| held.support()));
        let names: FxSet<&str> = self.programs.iter().flat_map(|program| program.index.names.iter().map(String::as_str)).chain([""]).chain(turns).collect();
        inputs.only(&names)
    }
}

fn run(kept: &Mutex<Kept>, framework: &Framework, near: &Near<'_>, (known, at): (&Known, usize), (inputs, given): (&Inputs, &Given)) -> (Arc<Run>, Arc<Joins>) {
    let Near { home, programs, hosts, reach, .. } = near;
    let asked = known.0[at].1.get_or_init(|| Arc::new(Asked::of(programs, hosts, *home)));
    let framework = std::ptr::from_ref(framework) as usize;
    let ids: Vec<usize> = near.at.iter().map(|&q| known.0[q].0).collect();
    let mut hasher = Fx::default();
    (framework, home, &ids).hash(&mut hasher);
    let digest = hasher.finish();
    let mut past = 0;
    loop {
        let (run, joins) = {
            let mut kept = held(kept);
            let all = kept.reached.entry(digest).or_default();
            let of = all.iter().position(|had| (had.framework, had.home, &had.programs, &had.reach) == (framework, *home, &ids, reach)).unwrap_or_else(|| {
                all.push(Reached { framework, programs: ids.clone(), reach: reach.clone(), home: *home, worked: Vec::new(), joins: Arc::default() });
                all.len() - 1
            });
            let Reached { worked, joins, .. } = &mut all[of];
            let same = |run: &Run| (Arc::ptr_eq(&run.asked, asked) || run.asked == *asked) && run.inputs == *inputs && run.given == *given;
            let at = (past..worked.len()).find(|&at| same(&worked[at])).unwrap_or(worked.len());
            if at == worked.len() {
                worked.push(Arc::new(Run { asked: Arc::clone(asked), inputs: inputs.clone(), given: given.clone(), found: OnceLock::new(), menus: Mutex::default() }));
            }
            past = at + 1;
            (Arc::clone(&worked[at]), Arc::clone(joins))
        };
        let found = run.found.get().unwrap_or_else(|| {
            // A thread waiting on another's run gives its hand back, or the run has none to share its work with.
            let mut resting = Some(side_by_side::resting());
            run.found.get_or_init(|| {
                resting.take();
                conditions_given(programs, hosts, reach, *home, (inputs, given), Some(&joins))
            })
        });
        if found.binds.iter().all(|&(range, register, binds)| programs[*home].game_binds(range, register) == binds) {
            return (run, joins);
        }
    }
}

fn held<T>(kept: &Mutex<T>) -> MutexGuard<'_, T> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests;
