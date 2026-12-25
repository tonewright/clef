// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The palettes a mod compacts its merged skeleton into, read off the runs of the framework's remappers, and the block of
//! that skeleton each part takes by a mod's bone tables.

use serde::{Deserialize, Serialize};

use std::collections::{BTreeMap, BTreeSet};

use xxmi_eval::{whole, Conditions, Importer, Remapped};
use xxmi_program::Resource;
use xxmi_syntax::ascii::strip_prefix_ci as after_ci;
use xxmi_syntax::Kind;

pub use bone_tables::{tabled, Placed};
pub use forwards::{ids_at, Forwards, Reading, Rewriting};
use forwards::Rewritten;

mod bone_tables;
mod forwards;

/// The palettes a mod compacts its merged skeleton into so a byte addresses each, as its runs of the framework's
/// remappers build them: a map a palette, numbered by the remapper's map variable.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Remaps {
    /// The draws on a palette in [`Self::built`] with a way left out, as the buffers it binds are not to be read.
    pub undrawn: usize,
    /// The shaders of the passes a way of a draw waits on that no row says what they write at rest.
    pub waiting: std::collections::BTreeSet<String>,
    /// Each component's map and how many bones its palette holds, by component.
    pub groups: BTreeMap<u32, (u32, u32)>,
    /// The lengths in the tables each map's palette may have been gathered at, by map: the candidates the tables
    /// decide between, in the order its runs state them, each run's ascending.
    pub lengths: BTreeMap<u32, Vec<u32>>,
    /// The lengths each map's blend ids may have been rewritten at, by map.
    pub blends: BTreeMap<u32, Vec<u32>>,
    /// The file of the table each component's palette is built through, by component, where its run binds one.
    pub tables: BTreeMap<u32, String>,
    /// One past the highest map a run names.
    pub maps: usize,
    /// One past the highest map a run names of each table file a palette is built through.
    pub maps_of: BTreeMap<String, u32>,
    /// One past the highest map a blend run names.
    pub rewritten: usize,
    /// Whether it runs a blend remapper of its own, a copy of the framework's.
    pub own: bool,
    /// The influences a vertex has, as its first blend run states them; 0 where none does.
    pub weights: u32,
    /// Whether a run reads a map or a count that is not one whole number.
    pub unread: bool,
    /// The palettes forward remaps build through whole tables, each way a run binds them, in line order.
    pub gathers: Vec<Gather>,
    /// The palettes forward remaps build through a table that is no file of the mod's, or from no skeleton, lowercased.
    pub unread_gathers: Vec<String>,
    /// The map each part's blend override names, by component: what the framework's blend pass rewrote its ids through,
    /// whether or not a draw still binds the result.
    pub blended: BTreeMap<u32, u32>,
    /// The palettes its draws read that a compute shader of the mod's own writes, lowercased: bones a reading cannot
    /// give.
    pub built: Vec<String>,
}

impl Remaps {
    /// A map's lengths where every map lies alike in tables of `entries`, as [`Length::Over`] gives them.
    pub fn laid(&self, entries: usize) -> impl Iterator<Item = u32> {
        let [maps, rewritten] = [self.maps, self.rewritten].map(|n| u32::try_from(n).unwrap_or(0));
        Length::Over(maps, rewritten).each(entries)
    }

    /// The length of each map of the table a component's palette is built through, over that table's own maps where the
    /// mod ships several.
    pub fn over(&self, component: u32) -> Option<Length> {
        let file = self.tables.get(&component).filter(|_| self.maps_of.len() > 1)?;
        let drawn = self.tables.iter().filter(|(_, at)| *at == file).filter_map(|(part, _)| self.groups.get(part)).map(|&(map, _)| map.saturating_add(1)).max();
        Some(Length::Over(*self.maps_of.get(file)?, drawn.unwrap_or(0)))
    }

    fn build(&mut self, component: u32, group: (u32, u32), table: Option<String>) {
        self.groups.insert(component, group);
        match table {
            Some(table) => _ = self.tables.insert(component, table),
            None => _ = self.tables.remove(&component),
        }
    }
}

/// How long each map of a remap's table is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Length {
    /// As its run states it.
    Stated(u32),
    /// The table's length over the maps its runs name, or, where they do not share it evenly, over those a blend run
    /// names: a remapper of the mod's own may take a number past its tables' maps for work of its own.
    Over(u32, u32),
}

impl Length {
    /// The length of a map in a table of `entries`, the first of [`Self::each`].
    pub fn of(self, entries: usize) -> Option<u32> {
        self.each(entries).next()
    }

    /// The lengths a map may take in a table of `entries`, the likeliest first.
    pub fn each(self, entries: usize) -> impl Iterator<Item = u32> {
        let entries = u32::try_from(entries).unwrap_or(0);
        let over = |maps: u32, even: bool| entries.checked_div(maps).filter(|_| !even || entries.is_multiple_of(maps));
        let [first, second, floor] = match self {
            Self::Stated(length) => [Some(length), None, None],
            Self::Over(maps, rewritten) => [over(maps, true), over(rewritten, true), over(maps, false)],
        };
        first.into_iter().chain(second).chain(floor)
    }
}

/// A palette a forward remap builds from a merged skeleton through a table among the mod's files, drawn by ids no blend
/// remap rewrote: what each slot of the palette is, read as a forward map is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gather {
    /// The line of its run.
    pub line: usize,
    /// The statement of its run, which a draw's binding names where it holds what the run wrote.
    pub run: usize,
    /// The resource it writes the palette to, lowercased.
    pub palette: String,
    /// The merged skeleton it reads, lowercased.
    pub skeleton: String,
    /// Slot to merged bone, as the mod declares the file.
    pub table: Resource,
    /// The map of the table it reads and how long the remapper lays each, over the table's maps where the remapper is
    /// the mod's own; none for a table read whole.
    pub map: Option<(u32, Length)>,
    /// The shader file of a remapper of the mod's own that ran it, as its ini names it.
    pub shader: Option<String>,
    /// How many slots its run builds, where that is one whole number.
    pub slots: Option<u32>,
    /// What is lost by reading it as the skeleton's own first bones in order, where a row proves its shader builds
    /// nothing else at this map.
    pub refines: Option<String>,
    /// The resources a copy of what it wrote was taken into before the palette was written again, lowercased.
    pub held: Vec<String>,
    /// The name a draw reading it gives its palette: the first copy taken of it, else the palette, with its line where
    /// another run's gather goes by that name too, or draws by rewritten ids bind the same palette.
    pub name: String,
}

const COPIED: &str = "ResourceRemappedSkeletonComponent";
const REWRITTEN: &str = "ResourceRemappedBlendBufferComponent";

/// The palettes an ini builds, `lines` its text with what no line reaches emptied, and which run wrote each.
pub fn read(source: &str, document: &xxmi_syntax::Document, lines: &[&str], conditions: &Conditions) -> (Remaps, Forwards) {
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
    if !source.contains(COPIED) && !source.contains(REWRITTEN) {
        return (out, ran);
    }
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
                component = after_ci(text(name), "TextureOverrideComponent").and_then(|n| n.parse().ok());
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
        if let Some(at) = component.filter(|_| key.eq_ignore_ascii_case("ResourceBlendBufferOverride")) {
            if let Some(Ok(of)) = after_ci(xxmi_syntax::value::copy_source(value).unwrap_or_default(), REWRITTEN).map(str::parse::<u32>) {
                blend_under.entry(at).or_default().insert(of);
            }
        } else if let Some(rest) = after_ci(key, REWRITTEN) {
            if let (Ok(copied), Some(map)) = (rest.parse::<u32>(), rewriting.take()) {
                rewritten.insert(copied, map);
            }
        } else if let Some(at) = component.filter(|_| key.eq_ignore_ascii_case("ResourceMergedSkeletonOverride")) {
            if let Some(Ok(of)) = after_ci(xxmi_syntax::value::copy_source(value).unwrap_or_default(), COPIED).map(str::parse::<u32>) {
                drawn_under.entry(at).or_default().insert(of);
            }
        } else if let (Some(rest), Some((map, count, length, table))) = (after_ci(key, COPIED), &palette) {
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            if let Ok(copied) = digits.parse::<u32>() {
                out.build(copied, (*map, *count), table.clone());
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
                out.build(component, group, table);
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
    let files: BTreeSet<Option<String>> = run.palettes.iter().map(|way| Resource::named(document, way.table.as_deref()?)?.file).collect();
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
    let declared = |name: &str| Resource::named(document, name).filter(|resource| resource.file.is_some());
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
        all[at].0.name = if taken { format!("{name} at line {}", all[at].0.line + 1) } else { name };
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
