// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a constant buffer a list binds from a pool the framework's merger writes holds, this frame's merge or the frame
//! before's.

use fx_hash::FxMap;
use xxmi_framework_table::Merger;
use xxmi_host::pools::{pool, Pools};
use xxmi_syntax::{Register, Stage};

use super::{Binding, Conditions, Host};

impl Conditions {
    pub(crate) fn merged(mut self, host: &dyn Host, pools: &Pools) -> Self {
        let Some(merger) = host.framework().merger.as_ref().filter(|_| !pools.is_empty()) else { return self };
        if self.slot(merger.reads).is_none() || self.slot(merger.writes).is_none() {
            return self;
        }
        let mut read: FxMap<&str, (usize, bool)> = FxMap::default();
        for (written, before) in self.skeletons(merger, (0..=self.index.rows).map(Some)) {
            let Some(named) = self.slot(written) else { continue };
            read.entry(pool(written).unwrap_or(written)).or_insert((named as usize, true)).1 &= before;
        }
        let skeleton = |at: usize, named: &str| {
            let root = pools.written(named);
            let filled: Vec<&str> = pools.filled(root).collect();
            let merged = std::iter::once(root).chain(filled.iter().copied()).filter_map(|from| read.get(from).copied()).reduce(|(of, before), (_, also)| (of, before && also));
            merged.or(filled.is_empty().then_some((at, false)))
        };
        let merged = self.bindings().enumerate().filter(|(_, name)| pools.holds(name)).filter_map(|(at, name)| Some((at, skeleton(at, pool(name)?)))).collect();
        self.merged = merged;
        self
    }

    /// Each skeleton the merger's runs of `entries` write, and whether every run writing it reads the bones the game binds
    /// at the frame before's register.
    pub fn skeletons(&self, merger: &Merger, entries: impl Iterator<Item = Option<usize>>) -> Vec<(&str, bool)> {
        let (Some(reads), Some(writes)) = (self.slot(merger.reads), self.slot(merger.writes)) else { return Vec::new() };
        let mut out: Vec<(&str, bool)> = Vec::new();
        for run in entries.flat_map(|entry| self.merges(entry)) {
            let Some(skeleton) = run.skeleton(writes) else { continue };
            let before = merger.previous().is_some_and(|previous| run.reads(reads, previous));
            match out.iter_mut().find(|(had, _)| *had == skeleton) {
                Some((_, all)) => *all &= before,
                None => out.push((skeleton, before)),
            }
        }
        out
    }

    pub(super) fn merged_at(&self, at: u32, held: usize) -> Option<Binding<'_>> {
        let skeleton = *self.merged.get(&held)?;
        let read = self.bindings().nth(at as usize).and_then(|name| xxmi_syntax::slot(name)).is_some_and(|(register, _)| matches!(register, Register::Constants(_) | Register::Texture(Stage::Compute)));
        read.then(|| skeleton.map_or(Binding::Game, |(_, before)| Binding::Merged { before }))
    }

    /// Whether the merger writes `skeleton`, as [`Merged::skeleton`](super::Merged::skeleton) names it, into a pool the
    /// ini's lists bind from.
    pub fn pools(&self, skeleton: &str) -> bool {
        self.merged.values().flatten().any(|&(of, _)| self.named(of as u32) == Some(skeleton))
    }
}
