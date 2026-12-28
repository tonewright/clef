// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What fills a resource that holds no file of its own (LOADER §6.5): a copy or a `ref` of another, a compute slot
//! read back once its pass has run, and the compute pass an output is written by, from what it reads at the same
//! register.

use std::collections::{BTreeMap, BTreeSet};

use xxmi_syntax::value::Hands;
use xxmi_syntax::{Register, Stage};

use super::importer::Pass;
use super::overrides::own_spelled;

#[derive(Default)]
pub(super) struct Fills {
    filled: BTreeMap<String, String>,
    torn: BTreeMap<String, BTreeSet<String>>,
    held: BTreeMap<String, Option<String>>,
    reads: BTreeMap<u32, String>,
    copied: BTreeMap<String, String>,
}

impl Fills {
    pub(super) fn line(&mut self, (conditions, no): (&xxmi_eval::Conditions, usize), key: &str, value: &str, namespace: Option<&str>) -> Option<Pass> {
        let own = |name: &str| own_spelled(namespace, name.to_ascii_lowercase());
        let bare = xxmi_syntax::statement::unphased(key).trim();
        let mut pass = None;
        let slot = xxmi_syntax::slot(bare).filter(|_| bare.len() >= 3 && bare.starts_with(['c', 'C']));
        match slot {
            Some((Register::Texture(Stage::Compute), Some(at))) => _ = self.reads.insert(at, own(xxmi_syntax::value::copy_source(value).unwrap_or_default())),
            Some((register, Some(at))) => _ = self.held.insert(register.name(at), xxmi_syntax::value::copy_source(value).filter(|source| !source.eq_ignore_ascii_case("null")).map(own)),
            _ if self.held.values().any(Option::is_some) || !self.reads.is_empty() => {
                let written: Vec<(&String, &String)> = self.held.iter().filter_map(|(slot, held)| Some((slot, held.as_ref()?))).filter(|(slot, _)| conditions.writes_bound(no, slot)).collect();
                let paired: Vec<(String, String)> = written.iter().filter_map(|&(slot, to)| Some((to.clone(), self.reads.get(&xxmi_syntax::slot(slot)?.1?)?.clone()))).collect();
                if !self.reads.is_empty() && xxmi_syntax::statement::run_phase(key.as_bytes()).is_some() {
                    pass = Some((value.to_ascii_lowercase(), self.reads.iter().map(|(at, to)| (*at, to.clone())).collect(), written.iter().map(|&(_, to)| self.copied.get(to).unwrap_or(to).clone()).collect()));
                }
                paired.into_iter().for_each(|(to, from)| self.fill(to, from));
            }
            _ => {}
        }
        if bare.get(..8).is_some_and(|head| head.eq_ignore_ascii_case("resource")) {
            let copied = xxmi_syntax::value::copied(value).filter(|copied| copied.hands != Hands::Description && !copied.source.eq_ignore_ascii_case("null"));
            let source = copied.and_then(|from| match xxmi_syntax::slot(from.source) {
                Some((register, Some(at))) if from.source.starts_with(['c', 'C']) && register != Register::Texture(Stage::Compute) => self.held.get(&register.name(at)).cloned().flatten(),
                _ => Some(own(from.source)),
            });
            if let Some(source) = source {
                self.copied.insert(own(bare), source.clone());
                self.fill(own(bare), source);
            }
        }
        pass
    }

    pub(super) fn section(&mut self) {
        self.held.clear();
        self.reads.clear();
        self.copied.clear();
    }

    pub(super) fn filled(mut self) -> BTreeMap<String, String> {
        loop {
            let met = self.torn.iter().find_map(|(to, sources)| Some((to.clone(), met(sources, to, &self.filled)?)));
            let Some((to, end)) = met else { return self.filled };
            self.torn.remove(&to);
            self.filled.insert(to, end);
        }
    }

    fn fill(&mut self, to: String, from: String) {
        if filling(&from, &self.filled).any(|link| link == to) {
            return;
        }
        if let Some(sources) = self.torn.get_mut(&to) {
            sources.insert(from);
            return;
        }
        match self.filled.remove(&to) {
            Some(had) if had != from => _ = self.torn.insert(to, BTreeSet::from([had, from])),
            _ => _ = self.filled.insert(to, from),
        }
    }

}

fn met(sources: &BTreeSet<String>, to: &str, filled: &BTreeMap<String, String>) -> Option<String> {
    let chains: Vec<Vec<&str>> = sources.iter().map(|source| filling(source, filled).collect()).collect();
    let (first, rest) = chains.split_first()?;
    let end = first.iter().find(|link| rest.iter().all(|chain| chain.contains(link)))?;
    (!filling(end, filled).any(|link| link == to)).then(|| end.to_string())
}

// A bound, as a mod may write `A = copy B` and `B = copy A`: real mods copy through four at most.
const COPIES: usize = 9;

pub(super) fn filling<'a>(name: &'a str, filled: &'a BTreeMap<String, String>) -> impl Iterator<Item = &'a str> {
    std::iter::successors(Some(name), |at| filled.get(*at).map(String::as_str)).take(COPIES)
}

#[cfg(test)]
mod tests;
