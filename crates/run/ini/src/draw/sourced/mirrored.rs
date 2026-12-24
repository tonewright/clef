// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A layer's register holding, in every way to it, what other texture registers of that way hold.

use std::collections::BTreeSet;

use xxmi_eval::{Binding, Conditions, Run};

pub(super) fn mirrored<'a>(runs: &[Run<'a>], sheets: &[Option<u32>], agreed: &[(u32, Binding<'_>)], conditions: &Conditions) -> Vec<(u32, Vec<String>)> {
    let sheet = |slot: u32| sheets.get(slot as usize).is_some_and(Option::is_some);
    let at = |run: &Run<'a>, slot: u32| run.bound.iter().find(|(had, _)| *had == slot).map_or(Binding::Game, |(_, held)| *held);
    let bound: BTreeSet<u32> = runs.iter().flat_map(|run| run.bound.iter().map(|(slot, _)| *slot)).filter(|slot| sheet(*slot)).collect();
    let saved = runs.iter().flat_map(|run| run.bound.iter()).filter_map(|(_, held)| match held {
        Binding::Saved(from, _) | Binding::Kept(from, _) => conditions.slot(from).filter(|slot| sheet(*slot)),
        _ => None,
    });
    let candidates: BTreeSet<u32> = bound.iter().copied().chain(saved).collect();
    let mut out = Vec::new();
    for &slot in bound.iter().filter(|slot| !agreed.iter().any(|(had, _)| had == *slot)) {
        let alike_in_every = |other: &u32| *other != slot && conditions.named(*other).is_some_and(|named| runs.iter().all(|run| alike(&at(run, slot), &at(run, *other), named)));
        let found: Vec<String> = candidates.iter().filter(|other| alike_in_every(other)).filter_map(|other| conditions.named(*other)).map(str::to_string).collect();
        if !found.is_empty() {
            out.push((slot, found));
        }
    }
    out
}

fn alike(held: &Binding<'_>, there: &Binding<'_>, named: &str) -> bool {
    match (held, there) {
        (Binding::Resource(a), Binding::Resource(b)) => a == b,
        (Binding::Saved(a, _), Binding::Saved(b, _)) => a == b,
        (Binding::Saved(from, _), Binding::Game) => *from == named,
        _ => false,
    }
}
