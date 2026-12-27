// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::LoadSet;
use crate::{statement, Kind, SectionKind};

impl LoadSet<'_> {
    /// Whether the lists of the files `mine` keeps run each other more than `limit` deep, in whichever file each is
    /// declared: lists that run each other in a ring count once each.
    pub fn nests_past(&self, limit: usize, mine: impl Fn(u32) -> bool) -> bool {
        let runs: Vec<Vec<usize>> = (0..self.entries().len()).map(|at| self.runs(at, &mine)).collect();
        let group = tangled::tangled(&runs);
        let mut members: Vec<Vec<usize>> = vec![Vec::new(); group.iter().max().map_or(0, |last| last + 1)];
        group.iter().enumerate().for_each(|(at, &group)| members[group].push(at));
        let mut deep = vec![0; members.len()];
        for (at, lists) in members.iter().enumerate().rev() {
            let below = lists.iter().flat_map(|&list| &runs[list]).map(|&to| group[to]).filter(|&to| to != at).map(|to| 1 + deep[to]).max();
            deep[at] = lists.len() - 1 + below.unwrap_or(0);
        }
        deep.into_iter().any(|deep| deep > limit)
    }

    fn runs(&self, at: usize, mine: &dyn Fn(u32) -> bool) -> Vec<usize> {
        let mut out = Vec::new();
        for &(file, section) in self.entries()[at].parts.iter().filter(|&&(file, _)| mine(file)) {
            let (document, names) = (&self.files()[file as usize].document, self.resolver(file));
            for (_, line) in document.body(section) {
                let Kind::Entry { key, value } = line.kind else { continue };
                if statement::run_phase(document.text(key)).is_none() {
                    continue;
                }
                let name = document.text(value);
                let entry = SectionKind::of(name).run().and_then(|referent| names.declaring(referent, name));
                out.extend(entry.and_then(|entry| self.index.get(&entry.key)).map(|&to| to as usize));
            }
        }
        out
    }
}
