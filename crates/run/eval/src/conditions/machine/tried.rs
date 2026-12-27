// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What each part does under each shader the ini tells apart, of the runs that came to rest under each.

use fx_hash::FxMap;
use xxmi_swapped::Swaps;
use xxmi_tried::{Trial, Tried};

use super::super::HOME;
use super::laps::{Laps, Took};
use super::shots::apart;
use super::Machine;

impl Machine<'_> {
    pub(super) fn tried(&self, Laps { lanes, mut took, .. }: Laps<'_>, parts: &[usize]) -> (Tried, Swaps) {
        let mut of = lanes.did(parts.len(), parts.iter().copied().max().unwrap_or(0));
        let mut part_of = vec![None; self.program.index.rows + 1];
        for (at, row) in self.program.index.entries.iter().enumerate() {
            row.iter().for_each(|&row| part_of[row] = Some(xxmi_program::set_of(self.program, at, parts.len())));
        }
        for (runs, went) in lanes.alike() {
            let taken: Vec<_> = went.flat_map(|(frame, trial)| took[trial].taken.iter().map(move |one| (frame, one.clone()))).collect();
            if !taken.is_empty() {
                let mut ran = FxMap::default();
                self.composed(taken.into_iter(), &mut ran);
                let mut drew: Vec<Took> = parts.iter().map(|_| Took::default()).collect();
                for (at, when) in ran {
                    part_of[at / self.program.index.statements].iter().for_each(|&part: &usize| _ = drew[part].ran.insert(at, when.clone()));
                }
                for (part, drew) in drew.into_iter().enumerate() {
                    runs.iter().for_each(|&run| of[part][run].push(took.len()));
                    took.push(drew);
                }
            }
        }
        took.iter_mut().for_each(|one| xxmi_swapped::unnamed(self.program, &mut one.ran));
        let swaps = Swaps::of(self.program, took.iter_mut().flat_map(|one| one.shots.values_mut().flatten()));
        let trial = |Took { ran, shots, .. }| {
            let mut shots = apart(shots).0;
            shots.retain(|key, _| key.1 != HOME || key.2 == HOME);
            Trial { shots, ran }
        };
        (Tried { trials: took.into_iter().map(trial).collect(), of }, swaps)
    }
}
