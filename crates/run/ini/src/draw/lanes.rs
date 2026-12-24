// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The parameters of a pass of the mod's own that move from frame to frame with what the body drew, read as the
//! replay finds them: a body lane, a lane weighing the mod's own keys,
//! or unread; each part's runs apart where its parts read a parameter as other
//! numbers, one the replay cannot tell there kept as the loader model reads it.

use std::collections::{BTreeMap, BTreeSet};

use xxmi_eval::{Framework, Program, Weighs};
use xxmi_settle::Replayed;
use xxmi_shaded::Param;

use super::Draws;

/// What a pass's output holds at rest, where a row proves it: asked by the path of the ini naming the pass, the shader
/// as that ini names it and the output's register.
pub type AtRest = std::sync::Arc<dyn Fn(&str, &str, &str) -> Option<xxmi_rest::Holds> + Send + Sync>;

/// A stream passes lay from their tables, asked for one draw.
pub struct Laying<'a> {
    pub stream: &'a xxmi_rest::Stream<super::Buffer>,
    /// The format and stride the draw binds it as.
    pub shape: &'a super::Buffer,
    /// The ini's own buffers of that shape, which the draw reads instead where its vertices are theirs.
    pub whole: &'a [&'a super::Buffer],
    pub index: &'a super::Buffer,
    /// The first index, how many at most and the base vertex the draw draws.
    pub drawn: (u32, u32, i32),
}

/// The buffer a draw reads a laid stream from, its file as the ini at the path given would name it; `None` where it
/// cannot be laid.
pub type Lays = std::sync::Arc<dyn Fn(&str, &Laying<'_>) -> Option<super::Buffer> + Send + Sync>;

/// The ini params a pass's keys are weighed by, where a row proves its shader of a kind weighing keys: asked by the path
/// of the ini naming the shader and the shader as it names it.
pub type Lanes = std::sync::Arc<dyn Fn(&str, &str) -> Option<Weighs> + Send + Sync>;

/// What is lost by reading what a remapper of the mod's own builds at a map as the skeleton's own bones in order, where a
/// row proves it builds nothing else there: asked by the path of the ini naming the shader, the shader as it names it and
/// the map.
pub type Refines = std::sync::Arc<dyn Fn(&str, &str, u32) -> Option<String> + Send + Sync>;

/// What the game's table of proven passes answers of a mod's passes.
#[derive(Clone, Default)]
pub struct Proven {
    pub at_rest: Option<AtRest>,
    pub lays: Option<Lays>,
    pub lanes: Option<Lanes>,
    pub refines: Option<Refines>,
}

pub(super) fn clicked(framework: &Framework, programs: &[&Program], (documents, paths): (&[&xxmi_syntax::Document], &[&str]), (proven, theirs): (Option<&Proven>, &BTreeSet<String>)) -> (Vec<xxmi_kinds::Variable>, Vec<xxmi_eval::Clicks>) {
    let Some(lane) = proven.and_then(|p| p.lanes.as_ref()) else { return xxmi_kinds::clicked_laned(framework, programs, &[], theirs) };
    let mut lanes: Vec<(String, Weighs)> = Vec::new();
    let mut stated: BTreeMap<u32, (usize, &str)> = BTreeMap::new();
    let mut apart = true;
    for (k, (document, path)) in documents.iter().zip(paths).enumerate() {
        for at in 0..document.sections().len() as u32 {
            let Some(found) = document.value(at, "cs").and_then(|shader| lane(path, shader.trim())) else { continue };
            let section = String::from_utf8_lossy(document.text(document.sections()[at as usize].name)).to_ascii_lowercase();
            let params = document.entries().filter(|(section, ..)| found.within && *section == at).filter_map(|(_, param, value)| Some((found.key(param.trim())?, value.trim())));
            for (key, value) in params {
                let &mut (had, said) = stated.entry(key).or_insert((k, value));
                // A variable named without its namespace is its own ini's.
                apart &= said.eq_ignore_ascii_case(value) && (had == k || !value.contains('$') || value.contains("$\\"));
            }
            lanes.push((section, found));
        }
    }
    // Keys are told apart by number alone, so passes giving one number two weights leave each unread.
    if !apart || lanes.iter().any(|(_, weighs)| !weighs.within) {
        lanes.retain(|(_, weighs)| !weighs.within);
    }
    xxmi_kinds::clicked_laned(framework, programs, &lanes, theirs)
}

pub(super) fn read(replays: &xxmi_settle::Replays<'_>, home: usize, mut out: Draws) -> Draws {
    let mut named: BTreeMap<String, Named> = BTreeMap::new();
    for component in &out.components {
        for pass in component.computes.iter().filter(|pass| !pass.present) {
            let had = named.entry(pass.pass.to_ascii_lowercase()).or_insert_with(|| (pass.pass.clone(), BTreeMap::new(), Vec::new(), BTreeMap::new()));
            for (name, param) in pass.ways.iter().flat_map(|(_, params)| params).flat_map(|(name, rows)| rows.rows().iter().map(move |(_, param)| (name, param))) {
                let read_as = match param {
                    Param::Variable(variable) => Some(variable.clone()),
                    Param::Number(n) => {
                        had.3.entry(name.clone()).or_default().insert((component.id, n.to_bits()));
                        None
                    }
                    _ => continue,
                };
                had.1.entry(name.clone()).and_modify(|had| *had = had.take().filter(|had| Some(had) == read_as.as_ref())).or_insert(read_as);
            }
            if !had.2.contains(&component.id) {
                had.2.push(component.id);
            }
        }
    }
    let asked: Vec<(String, Named)> = named.into_iter().filter(|(_, (_, names, ..))| !names.is_empty()).collect();
    let parts = &out.parts;
    let told = side_by_side::side_by_side(&asked, |(_, (pass, names, on, numbers))| {
        let asked: Vec<(&str, Option<&str>)> = names.iter().map(|(name, read_as)| (name.as_str(), read_as.as_deref())).collect();
        match apart(numbers) {
            false => {
                let told = replays.lanes(home, pass, (parts, on), &asked);
                on.iter().map(|&part| (part, told.clone())).collect::<Vec<_>>()
            }
            true => on.iter().map(|&part| (part, replays.part_lanes(home, pass, (parts, part), &asked))).collect(),
        }
    });
    let mut found: BTreeMap<(String, u32), Vec<(String, Replayed)>> = BTreeMap::new();
    for ((key, (_, names, ..)), told) in asked.into_iter().zip(told) {
        for (part, told) in told {
            found.insert((key.clone(), part), names.keys().cloned().zip(told).collect());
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

fn apart(numbers: &BTreeMap<String, BTreeSet<(u32, u64)>>) -> bool {
    numbers.values().any(|read| read.iter().any(|&(part, n)| read.iter().any(|&(other, m)| other != part && m != n)))
}

type ReadAs = BTreeMap<String, Option<String>>;

type Named = (String, ReadAs, Vec<u32>, BTreeMap<String, BTreeSet<(u32, u64)>>);

fn said<'a>(told: &'a [(String, Replayed)], name: &str) -> Option<&'a Replayed> {
    told.iter().find(|(had, _)| had == name).map(|(_, told)| told)
}
