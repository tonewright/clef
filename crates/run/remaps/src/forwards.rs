// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The forward remap a draw's palette came from, by the run that wrote it: a gather where the draw's bone ids are its
//! own, its part's blend remap where a blend pass rewrote them.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use xxmi_eval::{whole, Binding, Conditions, Remapped, Run};
use xxmi_host::Host;

use super::{add, one, table_of, Remaps};

/// The forward runs whose palettes a part draws by rewritten bone ids, by component.
pub type Rewriting = BTreeMap<u32, BTreeSet<usize>>;

/// The runs of the forward remappers, by the statement that ran each.
#[derive(Debug, Default)]
pub struct Forwards {
    pub(super) names: BTreeMap<usize, String>,
    pub(super) ids: BTreeMap<usize, Vec<String>>,
    pub(super) rewritten: BTreeMap<usize, Rewritten>,
}

#[derive(Debug)]
pub(super) struct Rewritten {
    group: Option<(u32, u32)>,
    lengths: Vec<u32>,
    table: Option<String>,
}

impl Rewritten {
    pub(super) fn of(run: &Remapped, document: &xxmi_syntax::Document) -> Self {
        Self { group: one(&run.map).zip(one(&run.count)), lengths: run.length.iter().filter_map(|&n| whole(Some(n))).collect(), table: table_of(document, run) }
    }
}

/// What tells which forward run a draw's palette came from.
#[derive(Clone, Copy)]
pub struct Reading<'a> {
    /// The file a resource holds, through whatever fills it.
    pub file: &'a (dyn Fn(&str) -> Option<&'a str> + Sync),
    pub ran: &'a Forwards,
    /// The slot a draw reads its bone ids at ([`ids_at`]).
    pub ids: Option<u32>,
}

impl Reading<'_> {
    /// The gather whose run wrote what `run` binds at `at`, where its bone ids are its own.
    pub fn gather(&self, run: &Run, at: Option<u32>) -> Option<&str> {
        let by = writer(run, at)?;
        self.ran.names.get(&by).filter(|_| !self.ran.rewritten.contains_key(&by) || self.own_ids(run)).map(String::as_str)
    }

    /// The forward run that wrote what `run` binds at `at`, where a blend pass rewrote its bone ids.
    pub fn remap(&self, run: &Run, at: Option<u32>) -> Option<usize> {
        writer(run, at).filter(|by| self.ran.rewritten.contains_key(by) && !self.own_ids(run))
    }

    /// Tells `of`, the draws read against one palette, whether `run` reads it as a remap built it for the slots its blend
    /// ids were rewritten to: one that does speaks for all, and one binding no palette leaves the rest untold.
    pub fn through<K: Ord>(&self, run: &Run, at: Option<u32>, of: Entry<'_, K, Option<bool>>) {
        let binds = run.bound.iter().any(|(slot, held)| Some(*slot) == at && matches!(held, Binding::Resource(_)));
        let one = self.remap(run, at).map(|_| true).or(binds.then_some(false));
        of.and_modify(|had| *had = if *had == Some(true) { *had } else { one.filter(|&through| through || had.is_some()) }).or_insert(one);
    }

    fn own_ids(&self, run: &Run) -> bool {
        let bound = run.bound.iter().find(|(slot, _)| Some(*slot) == self.ids);
        let Some((_, Binding::Resource(name))) = bound.filter(|_| writer(run, self.ids).is_none_or(|by| !self.ran.ids.contains_key(&by))) else { return false };
        let Some(own) = (self.file)(name) else { return false };
        self.ran.ids.values().all(|pass| {
            let mut wrote = pass.iter().filter_map(|name| (self.file)(name)).peekable();
            wrote.peek().is_some() && wrote.all(|file| !file.eq_ignore_ascii_case(own))
        })
    }
}

fn writer(run: &Run, at: Option<u32>) -> Option<usize> {
    run.wrote.iter().find(|(slot, _)| Some(*slot) == at).map(|(_, by)| *by)
}

/// The slot a draw reads its bone ids at, where the framework states one.
pub fn ids_at(conditions: &Conditions, host: &dyn Host) -> Option<u32> {
    conditions.slot(host.framework().remapper.as_ref()?.ids)
}

impl Forwards {
    /// `remaps` as the draws read them, each draw its component and palette: each part on the map its rewritten draws'
    /// runs built, as `by` lists them, and on none where it draws a gather and no such run's palette.
    pub fn drawn(&self, mut remaps: Remaps, by: &Rewriting, draws: &[(u32, Option<&str>)]) -> Remaps {
        remaps.gathers.retain(|g| !self.rewritten.contains_key(&g.run) || draws.iter().any(|(_, palette)| *palette == Some(&g.name)));
        if remaps.maps == 0 {
            return remaps;
        }
        let mut parts: BTreeMap<u32, bool> = BTreeMap::new();
        for (part, palette) in draws {
            *parts.entry(*part).or_default() |= remaps.gathers.iter().any(|g| *palette == Some(&g.name));
        }
        for (part, gathers) in parts {
            let runs: Vec<&Rewritten> = by.get(&part).into_iter().flatten().filter_map(|run| self.rewritten.get(run)).collect();
            let groups: BTreeSet<(u32, u32)> = runs.iter().filter_map(|run| run.group).collect();
            if let [group] = groups.into_iter().collect::<Vec<_>>()[..] {
                let tables: BTreeSet<&Option<String>> = runs.iter().map(|run| &run.table).collect();
                let table = tables.first().filter(|_| tables.len() == 1).and_then(|table| (*table).clone());
                crate::build(&mut remaps, part, group, table);
                runs.iter().for_each(|run| add(remaps.lengths.entry(group.0).or_default(), &run.lengths));
            } else if gathers && runs.is_empty() {
                remaps.groups.remove(&part);
                remaps.tables.remove(&part);
            }
        }
        remaps
    }
}
