// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which runs are the framework's own passes, by name or by what they bind, and every way its merger ran for an entry:
//! in the ini itself, or in a list another ini of its load set holds.

use std::borrow::Cow;

use fx_hash::{FxMap, FxSet};

use xxmi_syntax::{Register, Stage};

use super::{Binding, Conditions, Host, Run, Shot, When, HOME, WATCHED};
use xxmi_framework_table::Known;

/// One way the framework's merger ran: when, what each slot held, and the numbers its offset and count held, where
/// the section entered set them; a run another ini makes holds only the slots the merger reads and writes.
#[derive(Debug, Clone, PartialEq)]
pub struct Merged<'a> {
    pub when: Cow<'a, When>,
    pub bound: Vec<(u32, Binding<'a>)>,
    pub offset: Option<f64>,
    pub count: Option<f64>,
}

impl Conditions {
    pub(crate) fn classified(mut self, host: &dyn Host) -> Self {
        let framework = host.framework();
        let statements = self.index.statements.max(1);
        let mut known = FxMap::default();
        let mut by_binding = Vec::new();
        for (id, target, _) in &self.passes.runs {
            if let Some(pass) = framework.known(target, &|_| false) {
                known.insert(*id, pass);
                continue;
            }
            if framework.importer_pass(target).is_some() {
                continue;
            }
            let shots = || (0..=self.index.rows).filter_map(|row| self.shots.get(&(row * statements + id, HOME, HOME)));
            let mut bound = FxSet::default();
            shots().for_each(|shots| self.bound_names(shots, &mut bound));
            let ranged = |at: usize| shots().any(|shots| self.ever_ranged(shots, at));
            match framework.known(target, &|register| bound.contains(register)) {
                Some((Known::Merger, _)) if !self.passes.merger_at.is_some_and(ranged) => {}
                Some(pass) => {
                    if pass.0 == Known::Merger {
                        by_binding.push(*id);
                    }
                    known.insert(*id, pass);
                }
                None => {}
            }
        }
        let writes = host.framework().merger.as_ref().and_then(|merger| self.slot(merger.writes));
        if let (false, Some(writes)) = (by_binding.is_empty(), writes) {
            let skeletons = self.merged_into(&known, writes);
            for id in by_binding {
                if self.reads_merged(id, &skeletons, writes) {
                    known.remove(&id);
                }
            }
        }
        let copies = {
            let mut bound: FxMap<(u32, u32), FxSet<&str>> = FxMap::default();
            for (&(_, q, line), shots) in self.merged_away.iter().filter(|(&(_, q, line), _)| self.passes.copies_away.contains_key(&(q, line))) {
                self.bound_names(shots, bound.entry((q, line)).or_default());
            }
            let merger = |at: &(u32, u32), target: &str| matches!(framework.known(target, &|register| bound.get(at).is_some_and(|names| names.contains(register))), Some((Known::Merger, _)));
            self.passes.copies_away.iter().filter(|(at, target)| merger(at, target)).map(|(at, _)| *at).collect()
        };
        self.passes.known = known;
        self.passes.merged_copies = copies;
        self
    }

    fn bound_names<'s>(&'s self, shots: &'s [Shot], out: &mut FxSet<&'s str>) {
        self.any_way(shots, &|_| true, &mut |name, held| {
            if held != Binding::Null {
                out.insert(name);
            }
        });
    }

    fn ever_ranged(&self, shots: &[Shot], at: usize) -> bool {
        let numbers: Vec<Shot> = shots.iter().map(|(path, bound)| (path.clone(), bound.iter().filter(|(slot, _)| *slot >= WATCHED).cloned().collect())).collect();
        let mut ways = Vec::new();
        self.ways(&numbers, &mut ways);
        ways.iter().any(|run| ranged(run, at))
    }

    /// Every way the framework's merger, or a pass of the mod's binding what it binds, ran when the loader entered
    /// `entry`: in this ini, then in the lists of the load set's other inis it reached, the merger by name and a copy
    /// with a range set.
    pub fn merges(&self, entry: Option<usize>) -> Vec<Merged<'_>> {
        let (Some(row), Some(at)) = (entry, self.passes.merger_at) else { return Vec::new() };
        let mut out: Vec<Run<'_>> = Vec::new();
        for (id, ..) in self.known_as(|known| known == Known::Merger) {
            if let Some(shots) = self.shots.get(&(row * self.index.statements + id, HOME, HOME)) {
                self.ways(shots, &mut out);
            }
        }
        let copy = |q: u32, line: u32| self.passes.copies_away.contains_key(&(q, line));
        let mut away: Vec<_> = self.merged_away.iter().filter(|(&(entered, q, line), _)| entered == row && (!copy(q, line) || self.passes.merged_copies.contains(&(q, line)))).collect();
        away.sort_unstable_by_key(|(key, _)| **key);
        for (&(_, q, line), shots) in away {
            let from = out.len();
            self.ways(shots, &mut out);
            if copy(q, line) {
                let ways = out.split_off(from);
                out.extend(ways.into_iter().filter(|run| ranged(run, at)));
            }
        }
        out.into_iter().map(|run| Merged { offset: run.values.get(at).copied().flatten(), count: run.values.get(at + 1).copied().flatten(), when: run.when, bound: run.bound }).collect()
    }

    fn shots_of(&self, id: usize) -> impl Iterator<Item = &[Shot]> {
        let statements = self.index.statements.max(1);
        (0..=self.index.rows).filter_map(move |row| self.shots.get(&(row * statements + id, HOME, HOME))).map(Vec::as_slice)
    }

    fn merged_into(&self, known: &FxMap<usize, (Known, bool)>, writes: u32) -> FxSet<&str> {
        let here = self.passes.runs.iter().filter(|(id, ..)| matches!(known.get(id), Some((Known::Merger, _)))).flat_map(|&(id, ..)| self.shots_of(id));
        let away = self.merged_away.iter().filter(|(&(_, q, line), _)| !self.passes.copies_away.contains_key(&(q, line))).map(|(_, shots)| shots.as_slice());
        let mut out = FxSet::default();
        for shots in here.chain(away) {
            let mut ways = Vec::new();
            self.ways(shots, &mut ways);
            out.extend(ways.iter().filter_map(|run| written(&run.bound, writes)));
        }
        out
    }

    fn reads_merged(&self, id: usize, skeletons: &FxSet<&str>, writes: u32) -> bool {
        let input = |slot: u32| self.named(slot).and_then(xxmi_syntax::slot).is_some_and(|(register, _)| register == Register::Texture(Stage::Compute));
        self.shots_of(id).any(|shots| {
            let mut ways = Vec::new();
            self.ways(shots, &mut ways);
            ways.iter().any(|run| {
                let own = written(&run.bound, writes);
                run.bound.iter().any(|&(slot, held)| matches!(held, Binding::Resource(read) if input(slot) && Some(read) != own && skeletons.contains(read)))
            })
        })
    }
}

impl<'a> Merged<'a> {
    /// The skeleton this way of the merger wrote: the resource or pool slot bound at the merger's output, slot `writes`.
    pub fn skeleton(&self, writes: u32) -> Option<&'a str> {
        written(&self.bound, writes)
    }

    pub(super) fn reads(&self, reads: u32, register: &str) -> bool {
        self.bound.iter().any(|(slot, held)| *slot == reads && matches!(held, Binding::Saved(at, _) | Binding::Kept(at, _) if at.eq_ignore_ascii_case(register)))
    }
}

fn written<'a>(bound: &[(u32, Binding<'a>)], writes: u32) -> Option<&'a str> {
    match bound.iter().find(|(slot, _)| *slot == writes) {
        Some(&(_, Binding::Resource(skeleton))) => Some(skeleton),
        Some(&(_, Binding::Saved(slot, _))) if xxmi_syntax::pool_slot(slot).is_some() => Some(slot),
        _ => None,
    }
}

fn ranged(run: &Run, at: usize) -> bool {
    run.values.get(at).copied().flatten().is_some() && run.values.get(at + 1).copied().flatten().is_some()
}
