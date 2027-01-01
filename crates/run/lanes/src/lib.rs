// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The parameters of a mod's own passes and draws that move from frame to frame, read as the replay finds them: a body
//! lane, a lane weighing the mod's own keys, or unread, where nothing it watches for is on screen a rate, a count of
//! frames or a frame's length; each part's runs apart where its parts read a parameter as other numbers, one the replay
//! cannot tell there kept as the loader model reads it. A parameter of a draw in the mod's own shader that the loader
//! model leaves unread is asked the same.

use std::collections::{BTreeMap, BTreeSet};

use xxmi_answer::bones::Lane;
use xxmi_answer::call::{DrawCall, Over};
use xxmi_answer::component::RunBy;
use xxmi_answer::draws::Draws;
use xxmi_answer::shaded::Param;
use xxmi_settle::{Asked, Replayed, Replays, Timed};

/// `out`, the draws of the ini at `home`, with each parameter `replays` finds moving said as the lane it follows.
pub fn read(replays: &Replays<'_>, home: usize, mut out: Draws) -> Draws {
    let mut unread = unread(&out);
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
        for (at, pass) in component.computes.iter_mut().enumerate() {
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
                        unread.entry((component.id, at)).or_default().entry(name.clone()).or_insert(true);
                        *rows = xxmi_logic::Rows::always(Param::Unknown);
                    }
                }
            }
        }
    }
    timed(replays, home, &unread, &mut out);
    out
}

// Each parameter with whether the replay found what the body drew to move it: then a number it holds while every part
// is drawn is no number.
type Unread = BTreeMap<(u32, usize), BTreeMap<String, bool>>;

fn unknown(rows: &xxmi_logic::Rows<Param>) -> bool {
    rows.rows().iter().any(|(_, param)| *param == Param::Unknown)
}

fn unread(out: &Draws) -> Unread {
    let passes = out.components.iter().flat_map(|component| component.computes.iter().enumerate().filter(|(_, pass)| pass.by != RunBy::Present).map(|(at, pass)| ((component.id, at), pass)));
    let named = passes.map(|(at, pass)| (at, pass.ways.iter().flat_map(|(_, params)| params).filter(|(_, rows)| unknown(rows)).map(|(name, _)| (name.clone(), false)).collect::<BTreeMap<_, _>>()));
    named.filter(|(_, names)| !names.is_empty()).collect()
}

type Sections = BTreeMap<(String, Option<u32>), BTreeSet<String>>;

fn part_of(call: &DrawCall) -> Option<u32> {
    (!matches!(call.layer, Some(Over::AfterScene(_)))).then_some(call.component)
}

fn untold(out: &Draws) -> Sections {
    let mut asked = Sections::new();
    for call in out.calls.iter().chain(&out.layers) {
        let Some(shaded) = call.shaded.as_ref().filter(|shaded| shaded.ships()) else { continue };
        let names: Vec<&String> = shaded.params.iter().filter(|(_, rows)| unknown(rows)).map(|(name, _)| name).collect();
        if !names.is_empty() {
            asked.entry((shaded.section.clone(), part_of(call))).or_default().extend(names.into_iter().cloned());
        }
    }
    asked
}

fn timed(replays: &Replays<'_>, home: usize, unread: &Unread, out: &mut Draws) {
    let untold = untold(out);
    if unread.is_empty() && untold.is_empty() {
        return;
    }
    let passes = unread.iter().filter_map(|(&(id, at), names)| {
        let component = out.components.iter().find(|component| component.id == id)?;
        let pass = &component.computes[at];
        Some(Asked { shader: &pass.pass, drawn: false, part: (pass.by == RunBy::Part).then_some(id), params: names.keys().map(String::as_str).collect() })
    });
    let draws = untold.iter().map(|((section, part), names)| Asked { shader: section, drawn: true, part: *part, params: names.iter().map(String::as_str).collect() });
    let asked: Vec<Asked<'_>> = passes.chain(draws).collect();
    let mut told = replays.timed(home, &out.parts, &asked);
    let drawn = told.split_off(unread.len());
    for ((&(id, at), names), told) in unread.iter().zip(told) {
        let Some(component) = out.components.iter_mut().find(|component| component.id == id) else { continue };
        let pass = &mut component.computes[at];
        for ((name, drawn), told) in names.iter().zip(told) {
            let Some(told) = told.filter(|told| !drawn || matches!(told, Timed::Moving(_))) else { continue };
            let mut read = pass.ways.iter_mut().flat_map(|(_, params)| params).filter(|(had, _)| had == name);
            match told {
                Timed::Number(n) => read.for_each(|(_, rows)| fill(rows, &Param::Number(n))),
                // A lane is every way's.
                Timed::Moving(moving) => {
                    if read.all(|(_, rows)| rows.rows().iter().all(|(_, param)| *param == Param::Unknown)) {
                        pass.ways.iter_mut().for_each(|(_, params)| params.retain(|(had, _)| had != name));
                        pass.lanes.push((name.clone(), Lane::Moving(moving)));
                    }
                }
            }
        }
    }
    let moving = |told: Timed| match told {
        Timed::Number(n) => Param::Number(n),
        Timed::Moving(moving) => moving.into(),
    };
    let found: BTreeMap<(String, Option<u32>), BTreeMap<String, Param>> = untold.into_iter().zip(drawn).map(|((at, names), told)| (at, names.into_iter().zip(told).filter_map(|(name, told)| Some((name, moving(told?)))).collect())).collect();
    for call in out.calls.iter_mut().chain(&mut out.layers) {
        let part = part_of(call);
        let Some(shaded) = call.shaded.as_mut() else { continue };
        let Some(told) = found.get(&(shaded.section.clone(), part)) else { continue };
        for (name, rows) in shaded.params.iter_mut().filter(|(_, rows)| unknown(rows)) {
            if let Some(param) = told.get(name) {
                fill(rows, param);
            }
        }
    }
}

// `rows` with what no one could tell there as `param`.
fn fill(rows: &mut xxmi_logic::Rows<Param>, param: &Param) {
    *rows = rows.map(|had| if *had == Param::Unknown { param.clone() } else { had.clone() });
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

#[cfg(test)]
mod tests;
