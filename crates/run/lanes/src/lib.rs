// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The parameters of a mod's own passes that move from frame to frame with what the body drew, read as the replay finds
//! them: a body lane, a lane weighing the mod's own keys, or unread; each part's runs apart where its parts read a
//! parameter as other numbers, one the replay cannot tell there kept as the loader model reads it.

use std::collections::{BTreeMap, BTreeSet};

use xxmi_answer::component::RunBy;
use xxmi_answer::draws::Draws;
use xxmi_answer::shaded::Param;
use xxmi_settle::{Replayed, Replays};

/// `out`, the draws of the ini at `home`, with each parameter `replays` finds moving said as the lane it follows.
pub fn read(replays: &Replays<'_>, home: usize, mut out: Draws) -> Draws {
    let asked: Vec<(String, Pass)> = passes(&out).into_iter().filter(|(_, pass)| !pass.reads.is_empty()).collect();
    let parts = &out.parts;
    let told = side_by_side::side_by_side(&asked, |(_, pass)| {
        let asked: Vec<(&str, Option<&str>)> = pass.reads.iter().map(|(name, variable)| (name.as_str(), variable.as_deref())).collect();
        match pass.parts_differ() {
            false => {
                let told = replays.lanes(home, &pass.section, (parts, &pass.on), &asked);
                pass.on.iter().map(|&part| (part, told.clone())).collect::<Vec<_>>()
            }
            true => pass.on.iter().map(|&part| (part, replays.part_lanes(home, &pass.section, (parts, part), &asked))).collect(),
        }
    });
    let mut found: BTreeMap<(String, u32), Vec<(String, Replayed)>> = BTreeMap::new();
    for ((key, pass), told) in asked.into_iter().zip(told) {
        for (part, told) in told {
            found.insert((key.clone(), part), pass.reads.keys().cloned().zip(told).collect());
        }
    }
    for component in &mut out.components {
        for pass in &mut component.computes {
            let Some(told) = found.get(&(pass.pass.to_ascii_lowercase(), component.id)) else { continue };
            pass.lanes = told
                .iter()
                .filter_map(|(name, told)| match told {
                    Replayed::Lane(lane) => Some((name.clone(), lane.clone())),
                    Replayed::Steady | Replayed::Moving | Replayed::Untold => None,
                })
                .collect();
            for (_, params) in &mut pass.ways {
                params.retain(|(name, _)| !matches!(said(told, name), Some(Replayed::Lane(_))));
                for (name, rows) in params.iter_mut() {
                    if said(told, name) == Some(&Replayed::Moving) {
                        *rows = xxmi_logic::Rows::always(Param::Unknown);
                    }
                }
            }
        }
    }
    out
}

// A pass parts run, as the loader model reads its parameters.
#[derive(Default)]
struct Pass {
    section: String,
    on: Vec<u32>,
    // Each parameter that is asked about, and the variable it is read from where every part reads it from that one.
    reads: BTreeMap<String, Option<String>>,
    // Each number a part reads a parameter as, by its bits.
    numbers: BTreeMap<String, BTreeSet<(u32, u64)>>,
}

impl Pass {
    fn parts_differ(&self) -> bool {
        self.numbers.values().any(|read| read.iter().any(|&(part, n)| read.iter().any(|&(other, m)| other != part && m != n)))
    }
}

fn passes(out: &Draws) -> BTreeMap<String, Pass> {
    let mut passes: BTreeMap<String, Pass> = BTreeMap::new();
    for component in &out.components {
        for pass in component.computes.iter().filter(|pass| pass.by == RunBy::Part) {
            let had = passes.entry(pass.pass.to_ascii_lowercase()).or_insert_with(|| Pass { section: pass.pass.clone(), ..Pass::default() });
            for (name, param) in pass.ways.iter().flat_map(|(_, params)| params).flat_map(|(name, rows)| rows.rows().iter().map(move |(_, param)| (name, param))) {
                let variable = match param {
                    Param::Variable(variable) => Some(variable.clone()),
                    Param::Number(n) => {
                        had.numbers.entry(name.clone()).or_default().insert((component.id, n.to_bits()));
                        None
                    }
                    _ => continue,
                };
                had.reads.entry(name.clone()).and_modify(|had| *had = had.take().filter(|had| Some(had) == variable.as_ref())).or_insert(variable);
            }
            if !had.on.contains(&component.id) {
                had.on.push(component.id);
            }
        }
    }
    passes
}

fn said<'a>(told: &'a [(String, Replayed)], name: &str) -> Option<&'a Replayed> {
    told.iter().find(|(had, _)| had == name).map(|(_, told)| told)
}
