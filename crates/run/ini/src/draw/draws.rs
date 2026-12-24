// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the draw walk reads of one ini.

use std::collections::BTreeMap;

use serde::Serialize;
use ts_rs::TS;

use super::{declared, texture, BoundApart, BufferSet, ComponentInfo, Constant, DrawCall, Remaps, Removal, TextureBinding, VertexSet};

/// Everything the preview needs from one ini.
#[derive(Debug, Default, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Draws {
    pub buffers: BufferSet,
    pub calls: Vec<DrawCall>,
    /// The draws made again over a call of their part or placed beside it, each a layer of it and no call.
    #[serde(skip)]
    #[ts(skip)]
    pub layers: Vec<DrawCall>,
    pub constants: Vec<Constant>,
    /// Every texture the mod supplies, in declaration order. Group them with
    /// [`texture::slots`] to get one entry per shader slot.
    pub textures: Vec<TextureBinding>,
    /// What the mod says its slots *are*, and where they go.
    ///
    /// Apart from [`Self::textures`] because they answer different questions
    /// and a mod conditions them separately: a `this =` picks the file, a role
    /// or a `ps-tN` says what the slot is for. [`texture::placements`] joins
    /// the two against a set of variable values.
    #[serde(default)]
    pub statements: Vec<texture::Statement>,
    /// One per `[TextureOverrideComponentN]`, ascending. What the mod claims
    /// about each component rather than what it draws — read by nothing in the
    /// preview and required by everything about a re-export.
    pub components: Vec<ComponentInfo>,
    /// Every `[TextureOverride*]` section that declares a hash, by lowercased
    /// section name.
    ///
    /// A re-export needs three of these by name — the bone constant buffer and
    /// the two shape-key dispatch sections — and naming them here would be
    /// three fields that mean "a hash from a section". 74% of inis have the
    /// first and 73.4% the other two.
    pub hashes: BTreeMap<String, String>,
    /// The vertex buffers each override binds for the draws of others, one set an object (ZZMI's layout).
    pub vertex_sets: Vec<VertexSet>,
    /// Every vertex buffer an override binds apart from the draws, which a reader holding the files picks a draw's from where its name pairs it wrong.
    #[serde(skip)]
    #[ts(skip)]
    pub apart: Vec<BoundApart>,
    /// Whether the ini has a merged skeleton the loader can find: it declares `[ResourceMergedSkeleton]`, merges into
    /// one, or names another namespace's by its full name (`Resource\<namespace>\MergedSkeleton`).
    pub merged_skeleton: bool,
    /// The skeleton of the mod's its parts' ranges are read in, by the resource its merges write, where a part merges.
    #[serde(default)]
    #[ts(skip)]
    pub skeleton: Option<String>,
    /// The skeleton its parts' merges write alike from the bones the game binds of the frame before.
    #[serde(skip)]
    #[ts(skip)]
    pub skeleton_before: Option<String>,
    /// Every `[TextureOverride*]` that takes one of the game's objects away and
    /// draws nothing in its place, in file order.
    #[serde(default)]
    pub removals: Vec<Removal>,
    /// Each part of a mesh whose section skips the game's draw where no draw of it is sure to stand in, a part it never
    /// draws among them, under the skip's condition less where it is drawn again by no range read here. A draw under a test no one can
    /// tell may stand in at any state, and counts as sure to.
    #[serde(default)]
    pub skipped: Vec<Removal>,
    /// Each part whose section neither skips the game's draw nor draws, binds an index buffer or reaches a draw: the
    /// game draws its own there.
    #[serde(skip)]
    #[ts(skip)]
    pub kept: Vec<u32>,
    /// The game's own parts its sections draw again, each trimmed by a pass of its own or left out.
    #[serde(skip)]
    #[ts(skip)]
    pub redrawn: Redrawn,
    /// The palettes its remappers compact its merged skeleton into.
    #[serde(skip)]
    #[ts(skip)]
    pub remaps: Remaps,
    /// What the lists its parts run capture of the game's bones.
    #[serde(skip)]
    #[ts(skip)]
    pub captured: xxmi_captured::Captured,
    /// Each pass of the mod's own that draws its files into a texture its draws wear, by its section as its ini spells
    /// it: read as a render, or why it is not one.
    #[serde(skip)]
    #[ts(skip)]
    pub renders: Vec<(String, Result<xxmi_shaded::Render, xxmi_shaded::Refused>)>,
    /// Each pass its parts reach that composes textures of the mod's own, by its section as its ini spells it and in its
    /// order, or why it is not run.
    #[serde(skip)]
    #[ts(skip)]
    pub composed: Vec<(String, Result<xxmi_shaded::Composed, xxmi_shaded::Refused>)>,
    /// Each kept `[Resource*]` section's file, as written, and the colour space its `color_space` reads it in, if it
    /// names one.
    #[serde(skip)]
    #[ts(skip)]
    pub spaces: Vec<(String, Option<dxgi_family::ColourSpace>)>,
    /// The files its own `[Resource*]` sections name: a buffer another ini declares is never its own, nor a set of
    /// its own.
    #[serde(skip)]
    #[ts(skip)]
    pub declared: declared::Declared,
    /// The file each `[Resource*]` it can bind names, by its section's name, lowercased, as written from its own
    /// folder: one another ini declares in a namespace included.
    #[serde(skip)]
    #[ts(skip)]
    pub resources: BTreeMap<String, String>,
    /// The variables and slots whose value grew past what the ini's run or its menu's reading follows, as the ini spells
    /// them, so a draw it decides may draw in any state.
    #[serde(skip)]
    #[ts(skip)]
    pub given_up: Vec<String>,
    /// Each section that draws a part, by its name as its ini spells it, and the part's number.
    #[serde(skip)]
    #[ts(skip)]
    pub parts: BTreeMap<String, u32>,
}

/// The game's own parts an ini draws again over its streams.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Redrawn {
    /// Each part drawn again on an index buffer a pass of its own wrote over the game's streams alone.
    pub trims: Vec<Trim>,
    /// Each range of the game's own index buffer a part is drawn again on, over the game's streams and state alone.
    pub game_ranges: Vec<GameRange>,
    /// Each component drawn again some other way, and how it is drawn, as a clause after "drawn again": left out, said.
    pub left: Vec<(u32, String)>,
}

impl Redrawn {
    /// Whether the component `id` is drawn again, trimmed, drawn on ranges of the game's or left out.
    pub fn covers(&self, id: u32) -> bool {
        self.left.iter().any(|(had, _)| *had == id) || self.trims.iter().any(|trim| trim.component == id) || self.game_ranges.iter().any(|range| range.component == id)
    }
}

/// Indices `first` on of the game's own index buffer, `count` of them, that a component's part draws again as the game
/// draws it, inside the range it claims.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameRange {
    pub component: u32,
    pub first: u32,
    pub count: u32,
}

/// A component drawn again on what a pass of the mod's own wrote at an unordered view: that pass's trim of the
/// game's part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trim {
    pub component: u32,
    /// The pass's section, lowercased.
    pub pass: String,
    /// The `u` register it writes the index buffer at.
    pub register: u32,
    /// How many of its indices the redraw draws.
    pub count: u32,
}

impl Draws {
    /// `layer` drawn as a run of its own, among the calls where its ini draws it.
    pub fn take_as_run(&mut self, mut layer: DrawCall) {
        let at = self.calls.iter().position(|c| c.reached > layer.reached).unwrap_or(self.calls.len());
        layer.layer = None;
        self.calls.insert(at, layer);
    }

    /// The file `resource`, a `[Resource*]` section's name lowercased, names in `resources`, as
    /// [`Draws::resources`] holds them, where that file is a picture.
    pub fn picture<'a>(resources: &'a BTreeMap<String, String>, resource: &str) -> Option<&'a String> {
        resources.get(resource).filter(|file| super::texture::is_image(file))
    }
}
