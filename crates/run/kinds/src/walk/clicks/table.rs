// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use fx_hash::FxSet;
use xxmi_menu::Clicks;

use super::super::super::Facts;
use super::{Graph, Measured, HIT};

type Reads = (u32, u32);

#[derive(Default)]
pub(super) struct Found {
    pub(super) tests: Vec<(u32, Reads, bool, usize)>,
    pub(super) reads: Vec<(Reads, bool, usize)>,
    pub(super) writes: Vec<(u32, usize, usize, u32, Measured)>,
    pub(super) said: Vec<(u32, u32, u64)>,
    pub(super) steps: Vec<(usize, usize)>,
    pub(super) runs: Vec<(usize, (usize, usize))>,
    pub(super) keys: Vec<Key>,
}

pub(super) struct Told {
    clicks: Clicks,
    holds: Vec<bool>,
    pub(super) waited: FxSet<u32>,
    pub(super) dragged: FxSet<u32>,
}

pub(super) fn through(found: &[Option<Found>], told: &mut [Option<Told>]) {
    let held = |told: &[Option<Told>], q: usize, section: usize| told[q].as_ref().is_some_and(|told| told.holds[section]);
    let mut grew = true;
    while std::mem::take(&mut grew) {
        for (at, found) in found.iter().enumerate() {
            for &(from, (q, to)) in found.iter().flat_map(|found| &found.runs) {
                if held(told, q, to) && !held(told, at, from) {
                    told[at].as_mut().expect("an ini with runs is told").holds[from] = true;
                    grew = true;
                }
            }
        }
    }
}

pub(super) struct Key {
    pub(super) pressed: u32,
    pub(super) runs: Vec<(usize, usize)>,
    pub(super) sets: Vec<(u32, u64)>,
}

impl Found {
    pub(super) fn told(&self, graph: &Graph, facts: &[Facts], sections: usize) -> Told {
        let hit = |node: u32| graph.state[node as usize] & HIT != 0;
        let pool = |&(from, to): &Reads| &graph.pool[from as usize..to as usize];
        let reads_hit = |reads: &Reads, direct: bool| direct || pool(reads).iter().any(|&node| hit(node));
        let mut out = Clicks::default();
        let mut holds = vec![false; sections];
        let mut waited: FxSet<u32> = FxSet::default();
        for (expr, reads, direct, section) in &self.tests {
            if reads_hit(reads, *direct) {
                out.hits.insert(*expr);
                if let Some(holds) = holds.get_mut(*section) {
                    *holds = true;
                }
                waited.extend(pool(reads));
            }
        }
        for (reads, direct, section) in &self.reads {
            if reads_hit(reads, *direct) {
                holds[*section] = true;
            }
        }
        let dragged: FxSet<u32> = self.writes.iter().filter(|&&(under, .., measured)| hit(under) && graph.numbered(measured)).map(|&(.., id, _)| id).collect();
        let drag_writes: FxSet<usize> = self.writes.iter().filter(|&&(.., id, measured)| dragged.contains(&id) || graph.numbered(measured)).map(|&(_, statement, ..)| statement).collect();
        for &(under, statement, section, ..) in &self.writes {
            if hit(under) && !drag_writes.contains(&statement) {
                out.writes.insert(statement);
                holds[section] = true;
            }
        }
        for &(step, statement) in &self.steps {
            if !drag_writes.contains(&statement) && graph.steps[step].1 .1.iter().all(|&read| facts[read as usize].clicked) {
                out.writes.insert(statement);
            }
        }
        Told { clicks: out, holds, waited, dragged }
    }

    pub(super) fn clicks(&self, graph: &Graph, told: &[Option<Told>], at: usize) -> Clicks {
        let hit = |node: u32| graph.state[node as usize] & HIT != 0;
        let Some(Told { clicks, waited, .. }) = &told[at] else { return Clicks::default() };
        let mut out = clicks.clone();
        let holds = |&(q, to): &(usize, usize)| told[q].as_ref().is_some_and(|told| told.holds[to]);
        let keys = self.keys.iter().enumerate();
        out.keys = keys.clone().filter(|(_, key)| hit(key.pressed) || key.runs.iter().any(holds)).map(|(at, _)| at).collect();
        let buttons: FxSet<(u32, u64)> = self.said.iter().filter(|(under, ..)| hit(*under)).map(|&(_, id, bits)| (id, bits)).collect();
        let latch = |key: &Key| {
            let mut sets = key.sets.iter().filter(|(id, _)| waited.contains(id)).peekable();
            sets.peek().is_some() && !sets.all(|set| buttons.contains(set))
        };
        out.latches = keys.filter(|(at, key)| !out.keys.contains(at) && latch(key)).map(|(at, _)| at).collect();
        out
    }
}
