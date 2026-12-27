// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The skeleton a draw reads where its own section binds nothing at the palette register: the loader runs the
//! sections claiming one draw in rising `match_priority` and keeps what an earlier one bound there.

use std::collections::BTreeMap;

use super::super::Skeleton;
use super::Walked;
use xxmi_eval::{Conditions, Run};

pub(super) fn left((walked, earlier): (&[Walked], &BTreeMap<usize, Vec<usize>>), conditions: &Conditions, read: &dyn Fn(&Run, &Skeleton) -> Skeleton) -> BTreeMap<usize, Skeleton> {
    let mut asked: Vec<usize> = earlier.values().flatten().copied().collect();
    asked.sort_by_key(|at| (earlier.get(at).map_or(0, Vec::len), *at));
    asked.dedup();
    let mut drawn: BTreeMap<usize, Skeleton> = BTreeMap::new();
    for at in asked {
        let before = of(at, earlier, &drawn);
        let mut here: Vec<Skeleton> = walked.iter().map(|one| one.entered).filter(|e| e.entry == Some(at)).flat_map(|e| conditions.runs_beside(e.entry, e.line, e.beside)).map(|run| read(&run, &before)).collect();
        if !here.is_empty() {
            super::agree(&mut here);
            drawn.insert(at, super::alike(here.into_iter()));
        }
    }
    earlier.keys().map(|&at| (at, of(at, earlier, &drawn))).collect()
}

fn of(at: usize, earlier: &BTreeMap<usize, Vec<usize>>, drawn: &BTreeMap<usize, Skeleton>) -> Skeleton {
    match earlier.get(&at).and_then(|before| before.first()) {
        None => Skeleton::Game,
        Some(nearest) => drawn.get(nearest).cloned().unwrap_or(Skeleton::Unknown),
    }
}
