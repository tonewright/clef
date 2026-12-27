// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::LoadSet;
use crate::{statement, Kind, SectionKind};

impl LoadSet<'_> {
    /// Whether the lists of the files `mine` keeps run each other more than `limit` deep, in whichever file each is
    /// declared: a list that runs itself counts once.
    pub fn nests_past(&self, limit: usize, mine: impl Fn(u32) -> bool) -> bool {
        let mut nesting = Nesting { set: self, limit, deep: vec![None; self.entries().len()], kept: &mine };
        (0..self.entries().len()).any(|at| nesting.under(at, 0) > limit)
    }
}

struct Nesting<'a, 's> {
    set: &'a LoadSet<'s>,
    limit: usize,
    deep: Vec<Option<usize>>,
    kept: &'a dyn Fn(u32) -> bool,
}

impl Nesting<'_, '_> {
    // A list is counted once whatever runs it, and none is entered past the limit, so neither the work nor the stack grows
    // with how the lists run each other.
    fn under(&mut self, at: usize, level: usize) -> usize {
        if let Some(known) = self.deep[at] {
            return known;
        }
        if level > self.limit {
            return 0;
        }
        self.deep[at] = Some(0);
        let below = self.runs(at).into_iter().map(|to| 1 + self.under(to, level + 1)).max().unwrap_or(0);
        self.deep[at] = Some(below);
        below
    }

    fn runs(&self, at: usize) -> Vec<usize> {
        let mut out = Vec::new();
        for &(file, section) in self.set.entries()[at].parts.iter().filter(|&&(file, _)| (self.kept)(file)) {
            let (document, names) = (&self.set.files()[file as usize].document, self.set.resolver(file));
            for (_, line) in document.body(section) {
                let Kind::Entry { key, value } = line.kind else { continue };
                if statement::run_phase(document.text(key)).is_none() {
                    continue;
                }
                let name = document.text(value);
                let entry = SectionKind::of(name).run().and_then(|referent| names.declaring(referent, name));
                out.extend(entry.and_then(|entry| self.set.index.get(&entry.key)).map(|&to| to as usize));
            }
        }
        out
    }
}
