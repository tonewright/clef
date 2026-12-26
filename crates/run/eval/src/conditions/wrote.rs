// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the compute passes a mod runs wrote, as the run follows it: a mark on what each written resource holds, and by
//! run the resources it wrote and those a copy of what it wrote was taken into.

use fx_hash::FxMap;

use xxmi_logic::symbolic::{Leaf, Sym};

use super::{writer, Conditions, When};

#[derive(Debug, Default, Clone)]
pub(crate) struct Wrote {
    pub(crate) into: FxMap<usize, Vec<(u32, u32)>>,
    pub(crate) over: FxMap<usize, Vec<(u32, Sym)>>,
    pub(crate) copies: FxMap<usize, Vec<u32>>,
    pub(crate) away: Vec<(usize, usize)>,
}

impl Wrote {
    // A pass is said to write once at its dispatch and once as its run returns, when it holds the run's own mark.
    pub(crate) fn wrote_over(&mut self, run: usize, binding: u32, held: &Sym) {
        let own = |leaf: &Leaf| matches!(leaf, Leaf::Num(n) if writer(*n) == Some(run));
        let over = self.over.entry(run).or_default();
        match over.iter_mut().find(|(had, _)| *had == binding) {
            Some((_, was)) => *was = held.apply(was, |now, was| if own(now) { *was } else { *now }),
            None => over.push((binding, held.clone())),
        }
    }

    pub(crate) fn run_away(&mut self, pass: (usize, usize)) -> usize {
        self.away.iter().position(|had| *had == pass).unwrap_or_else(|| {
            self.away.push(pass);
            self.away.len() - 1
        })
    }
}

impl Conditions {
    /// The resource the pass run by statement `run` wrote at the unordered register `register`, lowercased.
    pub fn wrote_at(&self, run: usize, register: &str) -> Option<&str> {
        let at = self.slot(register)?;
        let (_, resource) = self.passes_wrote.into.get(&run)?.iter().find(|(had, _)| *had == at)?;
        self.bindings().nth(*resource as usize).map(String::as_str)
    }

    /// Each resource the pass run by statement `run` wrote, lowercased.
    pub fn wrote_by(&self, run: usize) -> impl Iterator<Item = &str> {
        self.passes_wrote.into.get(&run).into_iter().flatten().filter_map(|&(_, resource)| self.bindings().nth(resource as usize).map(String::as_str))
    }

    /// Each run whose pass last wrote a resource before the pass run by statement `run` wrote it, with that resource,
    /// lowercased, and when it did.
    pub fn wrote_over(&self, run: usize) -> Vec<(&str, usize, When)> {
        let by = |leaf: &Leaf| if let Leaf::Num(n) = *leaf { writer(n) } else { None };
        let over = self.passes_wrote.over.get(&run).into_iter().flatten().filter_map(|(at, held)| Some((self.bindings().nth(*at as usize)?, held.map(by))));
        over.flat_map(|(resource, held)| held.regions().into_iter().filter_map(|(by, when)| Some((resource.as_str(), (*by)?, when))).collect::<Vec<_>>()).collect()
    }

    /// The section of the pass the `run` statement `run` runs, as a run's [`super::Run::wrote`] names it.
    pub fn pass_run_by(&self, run: usize) -> Option<&str> {
        let at = self.passes.runs.binary_search_by_key(&run, |(id, ..)| *id).ok()?;
        Some(self.passes.runs[at].1.as_str())
    }

    /// The ini and the section in it of the pass of another ini's that a run's [`super::Run::wrote`] names as `run`.
    pub fn pass_away(&self, run: usize) -> Option<(usize, usize)> {
        self.passes_wrote.away.get(run.checked_sub(self.index.statements)?).copied()
    }

    /// Whether a pass of another ini's, by its ini and its section in it, wrote rows a pixel constant buffer reads.
    pub fn wrote_away(&self, pass: (usize, usize)) -> bool {
        self.passes_wrote.away.contains(&pass)
    }

    /// The resources a copy of what the pass run by statement `run` wrote was taken into before anything wrote them
    /// again, lowercased, in the order taken.
    pub fn copies_of(&self, run: usize) -> impl Iterator<Item = &str> {
        self.passes_wrote.copies.get(&run).into_iter().flatten().filter_map(|&at| self.bindings().nth(at as usize).map(String::as_str))
    }
}
