// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! How a mod renumbers its bones.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::resource::Resource;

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

    /// The part `component` drawn by the bones `group`, renumbered through `table` where it is.
    pub fn build(&mut self, component: u32, group: (u32, u32), table: Option<String>) {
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
