// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};

use fx_hash::{Fx, FxMap, FxSet};

use super::super::symbolic::Joins;
use super::super::conditions::{away, conditions_given, Conditions, Given, Inputs};
use crate::Reach;
use super::super::{Framework, Host, Program};
use xxmi_host::Asked;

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
    joins: Weak<Joins>,
}

struct Run {
    asked: Arc<Asked>,
    inputs: Inputs,
    given: Given,
    found: OnceLock<Conditions>,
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

    pub(super) fn conditions(&self, framework: &Framework, (programs, hosts, reach): (&[&Program], &[&dyn Host], &[Reach]), (known, at): (&Known, usize), inputs: &Inputs, given: &Given) -> Conditions {
        let Some(kept) = &self.0 else { return conditions_given(programs, hosts, reach, at, (inputs, given), None) };
        let away = away(reach, at);
        let near: Vec<usize> = (0..programs.len()).filter(|&q| q == at || away[q]).collect();
        let local = |q: usize| near.binary_search(&q).expect("what a program reaches is near it");
        let mine: Vec<&Program> = near.iter().map(|&q| programs[q]).collect();
        let hosts: Vec<&dyn Host> = near.iter().map(|&q| hosts[q]).collect();
        let reach: Vec<Reach> = near.iter().map(|&q| reach[q].within(local)).collect();
        let names: FxSet<&str> = mine.iter().flat_map(|program| program.index.names.iter().map(String::as_str)).chain([""]).collect();
        let (home, inputs) = (local(at), inputs.only(&names));
        let asked = known.0[at].1.get_or_init(|| Arc::new(Asked::of(&mine, &hosts, home)));
        let framework = std::ptr::from_ref(framework) as usize;
        let ids: Vec<usize> = near.iter().map(|&q| known.0[q].0).collect();
        let mut hasher = Fx::default();
        (framework, home, &ids).hash(&mut hasher);
        let digest = hasher.finish();
        let mut past = 0;
        loop {
            let (run, joins) = {
                let mut kept = held(kept);
                let all = kept.reached.entry(digest).or_default();
                let of = all.iter().position(|had| (had.framework, had.home, &had.programs, &had.reach) == (framework, home, &ids, &reach)).unwrap_or_else(|| {
                    all.push(Reached { framework, programs: ids.clone(), reach: reach.clone(), home, worked: Vec::new(), joins: Weak::new() });
                    all.len() - 1
                });
                let Reached { worked, joins, .. } = &mut all[of];
                let same = |run: &Run| (Arc::ptr_eq(&run.asked, asked) || run.asked == *asked) && run.inputs == inputs && run.given == *given;
                let at = (past..worked.len()).find(|&at| same(&worked[at])).unwrap_or(worked.len());
                if at == worked.len() {
                    worked.push(Arc::new(Run { asked: Arc::clone(asked), inputs: inputs.clone(), given: given.clone(), found: OnceLock::new() }));
                }
                past = at + 1;
                let shared = joins.upgrade().unwrap_or_default();
                *joins = Arc::downgrade(&shared);
                (Arc::clone(&worked[at]), shared)
            };
            let found = run.found.get().unwrap_or_else(|| {
                // A thread waiting on another's run gives its hand back, or the run has none to share its work with.
                let mut resting = Some(side_by_side::resting());
                run.found.get_or_init(|| {
                    resting.take();
                    conditions_given(&mine, &hosts, &reach, home, (&inputs, given), Some(&joins))
                })
            });
            if found.binds.iter().all(|&(range, register, binds)| programs[at].game_binds(range, register) == binds) {
                return found.clone().renumbered(&near);
            }
        }
    }
}

fn held(kept: &Mutex<Kept>) -> MutexGuard<'_, Kept> {
    kept.lock().expect("a mod's worked conditions")
}

#[cfg(test)]
mod tests;
