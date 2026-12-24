// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::hash::BuildHasher;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use fx_hash::{FxBuild, FxMap};
use xxmi_logic::{Condition, Diagram, Rows};

use super::super::symbolic::{Leaf, Sym};
use super::{Binding, Conditions, Param, Run, Shot, When, HOME, PARAMS, SHADED};

impl Run<'_> {
    /// The count and first index a `drawindexed` reading a variable drew on this way, where each held a whole number.
    pub fn drew(&self) -> Option<(u32, u32)> {
        let at = |at: usize| whole(self.values.get(at).copied().flatten());
        at(0).zip(at(1))
    }

    /// Whether it drew under a shader of the mod's in a file of its own.
    pub fn filed(&self) -> bool {
        self.shaders.iter().any(|shader| shader.files())
    }
}

/// The whole number a variable's value is, where it is one a count or an index can be.
pub fn whole(n: Option<f64>) -> Option<u32> {
    n.filter(|n| *n >= 0.0 && n.fract() == 0.0 && *n < f64::from(u32::MAX)).map(|n| n as u32)
}

type Cased = (When, Vec<(u32, Sym)>);

type Cases = Option<Arc<(Vec<Diagram<bool>>, Vec<Vec<Leaf>>)>>;

#[derive(Debug, Default, Clone)]
pub(super) struct Expanded(Arc<Mutex<FxMap<Cased, Cases>>>);

impl Expanded {
    fn held(&self) -> MutexGuard<'_, FxMap<Cased, Cases>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub(super) struct Distinct(FxMap<u64, Vec<usize>>);

impl Distinct {
    pub(super) fn of(out: &[Run<'_>]) -> Self {
        let mut distinct = Distinct(FxMap::default());
        out.iter().enumerate().for_each(|(at, run)| distinct.0.entry(key(run)).or_default().push(at));
        distinct
    }

    pub(super) fn push<'a>(&mut self, out: &mut Vec<Run<'a>>, run: Run<'a>) {
        let alike = self.0.entry(key(&run)).or_default();
        if !alike.iter().any(|&at| out[at] == run) {
            alike.push(out.len());
            out.push(run);
        }
    }
}

fn key(run: &Run<'_>) -> u64 {
    FxBuild::default().hash_one((&*run.when, &run.bound))
}

pub(super) const CALLED: u32 = u32::MAX - 3;

impl Conditions {
    /// What [`Self::runs_beside`] is asked by of a `drawindexed` reading a variable, on the line `at` of this program.
    pub fn handed(&self, at: usize) -> Option<(usize, usize)> {
        Some((HOME as usize, self.id(at)?))
    }

    /// What the draw on `line` ran under where the `run` on `run` reached it, from that run alone; never where another
    /// run reached it and this one did not, `None` where the draw is not told apart by the run reaching it.
    pub fn reached_by(&self, entry: Option<usize>, run: usize, line: usize) -> Option<Condition> {
        let (row, id) = (entry?, self.id(line)?);
        self.shots.get(&(row * self.index.statements + id, HOME, CALLED))?;
        Some(self.within_beside(entry, run, (HOME as usize, id)).unwrap_or_else(Condition::never))
    }

    pub(super) fn ways<'a>(&'a self, shots: &'a [Shot], out: &mut Vec<Run<'a>>) {
        let mut distinct = Distinct::of(out);
        for (path, bound) in shots {
            let plain = self.plain(path, bound);
            let expanded = if plain.is_none() { self.expand(path, bound) } else { Vec::new() };
            plain.into_iter().chain(expanded).for_each(|run| distinct.push(out, run));
        }
    }

    // Read a slot at a time: the ways are the product of what the slots hold apart, which doubles with each slot a
    // switch of its own sets, so a reader of what any way holds never lists them.
    pub(super) fn any_way<'a>(&'a self, shots: &'a [Shot], wanted: &dyn Fn(&str) -> bool, keep: &mut dyn FnMut(&'a str, Binding<'a>)) {
        for (path, bound) in shots {
            for (slot, value) in bound.iter() {
                let Some(name) = self.bindings().nth(*slot as usize).filter(|name| wanted(name)) else { continue };
                let mut held = |leaf: Leaf| keep(name, self.held_at(*slot, self.swaps.otherwise(leaf)));
                match value.constant() {
                    Some(&leaf) => held(leaf),
                    None => path.apply(value, |on, leaf| on.then_some(*leaf)).leaves().flatten().for_each(|&leaf| held(leaf)),
                }
            }
        }
    }

    pub(super) fn ever_held<'a>(&'a self, shots: &'a [Shot], wanted: &dyn Fn(&str) -> bool, out: &mut BTreeSet<&'a str>) {
        self.any_way(shots, wanted, &mut |_, held| {
            if let Binding::Resource(name) = held {
                out.insert(name);
            }
        });
    }

    fn plain<'a>(&'a self, path: &'a When, bound: &[(u32, Sym)]) -> Option<Run<'a>> {
        let leaves: Vec<Leaf> = bound.iter().filter(|(slot, _)| cased(*slot)).map(|(_, value)| value.constant().copied()).collect::<Option<_>>()?;
        Some(self.run(Cow::Borrowed(path), self.params_of(path, bound), bound, &leaves))
    }

    pub(super) fn expand<'a>(&'a self, path: &When, bound: &[(u32, Sym)]) -> Vec<Run<'a>> {
        let key = (path.clone(), bound.iter().filter(|(slot, _)| cased(*slot)).cloned().collect::<Vec<_>>());
        let had = self.expanded.held().get(&key).cloned();
        let cases = match had {
            Some(Some(made)) => made,
            seen => {
                let parts: Vec<&Sym> = key.1.iter().map(|(_, value)| value).collect();
                let (which, tuples) = path.cases(&parts);
                let mut whens = vec![Diagram::never(); tuples.len()];
                which.regions().into_iter().for_each(|(way, when)| way.iter().for_each(|&id| whens[id as usize] = when.clone()));
                let made = Arc::new((whens, tuples));
                self.expanded.held().insert(key, seen.map(|_| Arc::clone(&made)));
                made
            }
        };
        let (whens, tuples) = &*cases;
        let params = self.params_of(path, bound);
        let mut runs: Vec<Run<'a>> = whens.iter().zip(tuples).map(|(when, tuple)| self.run(Cow::Owned(when.clone()), params.clone(), bound, tuple)).collect();
        runs.sort_by_key(|run| run.bound.iter().filter(|(_, held)| !matches!(held, Binding::Resource(_))).count());
        runs
    }

    fn params_of<'a>(&'a self, path: &When, bound: &[(u32, Sym)]) -> Vec<(&'a str, Rows<Param<'a>>)> {
        let named = bound.iter().filter(|(slot, _)| !cased(*slot)).filter_map(|(slot, value)| Some((self.params.get(&(slot - PARAMS))?.as_str(), value)));
        let mut params: Vec<_> = named.map(|(name, value)| (name, self.rows(path, value))).collect();
        params.sort_by(|a, b| a.0.cmp(b.0));
        params
    }

    pub(super) fn rows(&self, path: &When, value: &Sym) -> Rows<Param<'_>> {
        if let Some(&leaf) = value.constant() {
            return Rows::always(self.param(leaf));
        }
        let mut held: Vec<(Param<'_>, When)> = Vec::new();
        for (leaf, holds) in value.regions() {
            let param = self.param(*leaf);
            if param == Param::Unknown {
                match holds.and(path).is_never() {
                    true => continue,
                    false => return Rows::always(Param::Unknown),
                }
            }
            match held.iter_mut().find(|(had, _)| *had == param) {
                Some((_, at)) => *at = at.or(&holds),
                None => held.push((param, holds)),
            }
        }
        if held.len() < 2 {
            return Rows::always(held.pop().map_or(Param::Unknown, |(param, _)| param));
        }
        Rows::of(held.into_iter().map(|(param, holds)| (Condition::of(&holds), param)).collect()).unwrap_or_else(|| Rows::always(Param::Unknown))
    }

    fn param(&self, leaf: Leaf) -> Param<'_> {
        match leaf {
            Leaf::Num(n) => Param::Number(n),
            Leaf::Input(slot) => self.inputs.get(slot as usize).filter(|name| !name.is_empty()).map_or(Param::Unknown, |name| Param::Variable(name)),
            Leaf::Clock(scale) => Param::Time(scale),
            Leaf::Screen(side, _) => Param::Screen(side),
            Leaf::Unknown | Leaf::Sighted(_) | Leaf::Either(_) => Param::Unknown,
        }
    }
}

pub(super) fn cased(slot: u32) -> bool {
    !(PARAMS..SHADED).contains(&slot)
}
