// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The palettes a mod compacts its merged skeleton into, read off the runs of the framework's remappers, and the block of
//! that skeleton each part takes by a mod's bone tables.

use std::collections::{BTreeMap, BTreeSet};

use xxmi_eval::{whole, Conditions, Remapped};
use xxmi_framework_table::{Importer, Remapper};
use xxmi_syntax::{ascii::strip_prefix_ci as after_ci, Kind};

pub use bone_tables::{tabled, Placed};
pub use forwards::{ids_at, Forwards, Reading, Rewriting};
use forwards::Rewritten;
pub use xxmi_answer::remaps::{Remaps, Length, Gather};

mod bone_tables;
mod forwards;

fn names(source: &str, word: &str) -> bool {
    source.as_bytes().windows(word.len()).any(|at| at.eq_ignore_ascii_case(word.as_bytes()))
}

/// The palettes an ini builds by the framework's `remapper`, `lines` its text with what no line reaches emptied, and which run wrote each.
pub fn read(source: &str, document: &xxmi_syntax::Document, lines: &[&str], (conditions, remapper): (&Conditions, Option<&Remapper>)) -> (Remaps, Forwards) {
    let all = conditions.remaps();
    let rewrites: Vec<Option<u32>> = all.iter().filter(|run| run.pass == Importer::BlendReverse).map(|run| one(&run.map)).collect();
    let ids_rewritten = |map: u32| rewrites.iter().any(|at| at.is_none_or(|at| at == map));
    let tables = |run: &Remapped| run.palettes.iter().all(|way| way.table.is_some());
    let map = |run: &Remapped| match (run.written, one(&run.map), one(&run.length)) {
        (false, ..) => Some(Laid::Whole),
        (true, Some(map), Some(length)) if !ids_rewritten(map) && tables(run) => Some(Laid::Map(map, length)),
        (true, ..) if rewrites.is_empty() && tables(run) => Some(Laid::Unknown),
        _ => None,
    };
    let rewritten = |run: &Remapped| match (one(&run.map), one(&run.length)) {
        (Some(map), Some(length)) if tables(run) => Some(Laid::Map(map, length)),
        _ => None,
    };
    let maps = maps_by_table(&all);
    let blend_maps = rewrites.iter().flatten().max().map_or(0, |&map| map.saturating_add(1));
    let (mut gathered, mut runs): (Vec<(Remapped, Laid)>, Vec<Remapped>) = (Vec::new(), Vec::new());
    let mut drawn_either_way: Vec<(Remapped, Laid)> = Vec::new();
    for run in all {
        match (run.pass == Importer::BlendForward && !run.palettes.is_empty()).then(|| map(&run)) {
            Some(Some(at)) => gathered.push((run, at)),
            Some(None) => {
                drawn_either_way.extend(rewritten(&run).map(|at| (run.clone(), at)));
                runs.push(run);
            }
            None => runs.push(run),
        }
    }
    let ids = ids_rewritten_in(&runs, conditions);
    let mut ran = Forwards { ids, rewritten: drawn_either_way.iter().map(|(run, _)| (run.run, Rewritten::of(run, document))).collect(), ..Forwards::default() };
    let gathered_at: BTreeSet<usize> = gathered.iter().map(|(run, _)| run.line).collect();
    gathered.extend(drawn_either_way);
    let (gathers, mut unread) = gathers(document, &gathered, (&maps, blend_maps, &ran), conditions);
    unread.retain(|g| !ran.rewritten.contains_key(&g.run));
    ran.names = unread.iter().chain(&gathers).map(|g| (g.run, g.name.clone())).collect();
    let mut unread_gathers: Vec<String> = Vec::new();
    for key in unread.iter().map(|g| g.name.as_str()) {
        if !unread_gathers.iter().any(|had| had == key) {
            unread_gathers.push(key.to_string());
        }
    }
    let mut out = Remaps { gathers, unread_gathers, ..Remaps::default() };
    let Some(named) = remapper.map(|remapper| remapper.exports).filter(|named| names(source, named.palette) || names(source, named.blend)) else {
        return (out, ran);
    };
    out.maps = runs.iter().flat_map(|run| &run.palettes).filter_map(|way| maps.get(way.table.as_ref()?)).max().map_or(0, |&maps| maps as usize);
    out.rewritten = blend_maps as usize;
    for (map, file) in runs.iter().filter(|run| run.pass == Importer::BlendForward).filter_map(|run| one(&run.map).zip(table_of(document, run))) {
        let maps = out.maps_of.entry(file).or_default();
        *maps = (*maps).max(map.saturating_add(1));
    }
    let runs: BTreeMap<usize, Remapped> = runs.into_iter().map(|run| (run.line, run)).collect();
    let text = |span: xxmi_syntax::Span| std::str::from_utf8(document.text(span)).unwrap_or_default();
    let mut palette: Option<(u32, u32, Vec<u32>, Option<String>)> = None;
    let mut component: Option<u32> = None;
    let mut drawn_under: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    let mut rewriting: Option<u32> = None;
    let mut rewritten: BTreeMap<u32, u32> = BTreeMap::new();
    let mut blend_under: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    for (no, line) in document.lines().iter().enumerate() {
        let (key, value) = match line.kind {
            Kind::Header { name } => {
                component = xxmi_syntax::numbered_part(text(name));
                rewriting = None;
                continue;
            }
            Kind::Entry { key, value } if !lines.get(no).is_some_and(|kept| kept.is_empty()) => (text(key), text(value)),
            _ => continue,
        };
        if gathered_at.contains(&no) {
            palette = None;
        }
        if let Some(run) = runs.get(&no) {
            let [map, count, weights] = [&run.map, &run.count, &run.weights].map(|values| one(values));
            let length: Vec<u32> = run.length.iter().filter_map(|&n| whole(Some(n))).collect();
            out.unread |= map.is_none() || (run.pass == Importer::BlendForward && count.is_none());
            out.maps = out.maps.max(map.map_or(0, |map| map as usize + 1));
            match (run.pass, run.framework, map) {
                (Importer::BlendReverse, false, _) => out.own = true,
                (Importer::BlendReverse, true, Some(map)) if !length.is_empty() => add(out.blends.entry(map).or_default(), &length),
                (Importer::BlendForward, _, _) => palette = map.zip(count).map(|(map, count)| (map, count, length, table_of(document, run))),
                _ => {}
            }
            if run.pass == Importer::BlendReverse {
                rewriting = map.filter(|_| run.framework);
                if out.weights == 0 {
                    out.weights = weights.unwrap_or(0);
                }
            }
            continue;
        }
        let key = xxmi_syntax::statement::unphased(key);
        if let Some(at) = component.filter(|_| key.eq_ignore_ascii_case(named.blend_worn)) {
            if let Some(Ok(of)) = after_ci(xxmi_syntax::value::copy_source(value).unwrap_or_default(), named.blend).map(str::parse::<u32>) {
                blend_under.entry(at).or_default().insert(of);
            }
        } else if let Some(rest) = after_ci(key, named.blend) {
            if let (Ok(copied), Some(map)) = (rest.parse::<u32>(), rewriting.take()) {
                rewritten.insert(copied, map);
            }
        } else if let Some(at) = component.filter(|_| key.eq_ignore_ascii_case(named.palette_worn)) {
            if let Some(Ok(of)) = after_ci(xxmi_syntax::value::copy_source(value).unwrap_or_default(), named.palette).map(str::parse::<u32>) {
                drawn_under.entry(at).or_default().insert(of);
            }
        } else if let (Some(rest), Some((map, count, length, table))) = (after_ci(key, named.palette), &palette) {
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            if let Ok(copied) = digits.parse::<u32>() {
                build(&mut out, copied, (*map, *count), table.clone());
                add(out.lengths.entry(*map).or_default(), length);
            }
        }
    }
    for (component, under) in blend_under {
        if let [one] = under.into_iter().collect::<Vec<_>>()[..] {
            if let Some(&map) = rewritten.get(&one) {
                out.blended.insert(component, map);
            }
        }
    }
    for (component, under) in drawn_under {
        if let [one] = under.into_iter().collect::<Vec<_>>()[..] {
            if let Some(&group) = out.groups.get(&one) {
                let table = out.tables.get(&one).cloned();
                build(&mut out, component, group, table);
            }
        }
    }
    (out, ran)
}

#[derive(Clone, Copy, PartialEq)]
enum Laid {
    Whole,
    Map(u32, u32),
    Unknown,
}

impl Laid {
    fn map(self) -> Option<(u32, u32)> {
        match self {
            Self::Map(map, length) => Some((map, length)),
            Self::Whole | Self::Unknown => None,
        }
    }
}

fn one(values: &[f64]) -> Option<u32> {
    match values[..] {
        [one] => whole(Some(one)),
        _ => None,
    }
}

fn table_of(document: &xxmi_syntax::Document, run: &Remapped) -> Option<String> {
    let files: BTreeSet<Option<String>> = run.palettes.iter().map(|way| xxmi_syntax::resource_named(document, way.table.as_deref()?)?.file).collect();
    match files.into_iter().collect::<Vec<_>>()[..] {
        [ref one] => one.clone(),
        _ => None,
    }
}

fn ids_rewritten_in(runs: &[Remapped], conditions: &Conditions) -> BTreeMap<usize, Vec<String>> {
    runs.iter().filter(|run| run.pass == Importer::BlendReverse).map(|run| (run.run, conditions.wrote_by(run.run).map(str::to_string).collect())).collect()
}

fn maps_by_table(all: &[Remapped]) -> BTreeMap<String, u32> {
    let mut out: BTreeMap<String, u32> = BTreeMap::new();
    for run in all.iter().filter(|run| run.pass == Importer::BlendForward && run.written) {
        let Some(map) = one(&run.map) else { continue };
        for table in run.palettes.iter().filter_map(|way| way.table.as_ref()) {
            let maps = out.entry(table.clone()).or_default();
            *maps = (*maps).max(map.saturating_add(1));
        }
    }
    out
}

fn gathers(document: &xxmi_syntax::Document, runs: &[(Remapped, Laid)], (maps, blend_maps, ran): (&BTreeMap<String, u32>, u32, &Forwards), conditions: &Conditions) -> (Vec<Gather>, Vec<Gather>) {
    let declared = |name: &str| xxmi_syntax::resource_named(document, name).filter(|resource| resource.file.is_some());
    let register = conditions.forward().map(|forward| forward.palette);
    let mut all: Vec<(Gather, bool)> = Vec::new();
    for (run, laid) in runs {
        let held: Vec<String> = conditions.copies_of(run.run).map(str::to_string).collect();
        let shader = conditions.pass_run_by(run.run).filter(|_| !run.framework).and_then(|pass| Some(document.value(document.section_named(pass.as_bytes())?, "cs")?.trim().to_string()));
        let wrote = register.and_then(|register| conditions.wrote_at(run.run, register));
        for bound in &run.palettes {
            let Some(palette) = wrote.map(str::to_string).or_else(|| bound.palette.clone()) else { continue };
            let (skeleton, table) = (bound.skeleton.clone(), bound.table.as_deref().and_then(declared));
            let read = skeleton.as_ref().is_some_and(|skeleton| *skeleton != palette) && table.is_some() && *laid != Laid::Unknown;
            let over = bound.table.as_ref().filter(|_| !run.framework).and_then(|table| maps.get(table)).copied();
            let map = laid.map().map(|(map, length)| (map, over.map_or(Length::Stated(length), |maps| Length::Over(maps, blend_maps))));
            let gather = Gather { line: run.line, run: run.run, palette, skeleton: skeleton.unwrap_or_default(), table: table.unwrap_or_default(), map, shader: shader.clone(), slots: one(&run.count), refines: None, held: held.clone(), name: String::new() };
            if !all.contains(&(gather.clone(), read)) {
                all.push((gather, read));
            }
        }
    }
    for at in 0..all.len() {
        let name = all[at].0.held.first().unwrap_or(&all[at].0.palette).clone();
        let taken = ran.rewritten.contains_key(&all[at].0.run) || all[..at].iter().any(|(g, _)| g.run != all[at].0.run && g.name == name);
        all[at].0.name = if taken { format!("{name} at line {}", xxmi_syntax::repeats::counted(document, all[at].0.line as u32)) } else { name };
    }
    let (read, unread): (Vec<_>, Vec<_>) = all.into_iter().partition(|(_, read)| *read);
    (read.into_iter().map(|(g, _)| g).collect(), unread.into_iter().map(|(g, _)| g).collect())
}

fn add(into: &mut Vec<u32>, more: &[u32]) {
    for &n in more {
        if !into.contains(&n) {
            into.push(n);
        }
    }
}

pub(crate) fn build(remaps: &mut Remaps, component: u32, group: (u32, u32), table: Option<String>) {
    remaps.groups.insert(component, group);
    match table {
        Some(table) => _ = remaps.tables.insert(component, table),
        None => _ = remaps.tables.remove(&component),
    }
}
