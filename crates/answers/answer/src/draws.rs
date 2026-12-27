// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an ini draws, and out of which buffers.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use xxmi_logic::Condition;

use crate::asked::Buffer;
use crate::bones::Captured;
use crate::call::DrawCall;
use crate::component::ComponentInfo;
use crate::remaps::Remaps;
use crate::resource::Resource;
use crate::shaded::{Composed, Refused, Render};
use crate::texture::{is_image, Statement, TextureBinding};

/// How many vertex buffers a draw is read with, `vb0` to `vb4`: the streams every XXMI exporter writes.
pub const STREAMS: usize = 5;

/// Everything the preview needs from one ini.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Draws {
    pub buffers: BufferSet,
    pub calls: Vec<DrawCall>,
    /// The draws made again over a call of their part or placed beside it, each a layer of it and no call.
    pub layers: Vec<DrawCall>,
    pub constants: Vec<Constant>,
    /// Every texture the mod supplies, in declaration order. Group them with
    /// `xxmi_ini::texture::slots` to get one entry per shader slot.
    pub textures: Vec<TextureBinding>,
    /// What the mod says its slots *are*, and where they go.
    ///
    /// Apart from [`Self::textures`] because they answer different questions
    /// and a mod conditions them separately: a `this =` picks the file, a role
    /// or a `ps-tN` says what the slot is for. `xxmi_ini::texture::placements` joins
    /// the two against a set of variable values.
    pub statements: Vec<Statement>,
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
    pub apart: Vec<BoundApart>,
    /// Whether the ini has a merged skeleton the loader can find: it declares `[ResourceMergedSkeleton]`, merges into
    /// one, or names another namespace's by its full name (`Resource\<namespace>\MergedSkeleton`).
    pub merged_skeleton: bool,
    /// The skeleton of the mod's its parts' ranges are read in, by the resource its merges write, where a part merges.
    pub skeleton: Option<String>,
    /// The skeleton its parts' merges write alike from the bones the game binds of the frame before.
    pub skeleton_before: Option<String>,
    /// Every `[TextureOverride*]` that takes one of the game's objects away and
    /// draws nothing in its place, in file order.
    pub removals: Vec<Removal>,
    /// Each part of a mesh whose section skips the game's draw where no draw of it is sure to stand in, a part it never
    /// draws among them, under the skip's condition less where it is drawn again by no range read here. A draw under a test no one can
    /// tell may stand in at any state, and counts as sure to.
    pub skipped: Vec<Removal>,
    /// Each part whose section neither skips the game's draw nor draws, binds an index buffer or reaches a draw: the
    /// game draws its own there.
    pub kept: Vec<u32>,
    /// The game's own parts its sections draw again, each trimmed by a pass of its own or left out.
    pub redrawn: Redrawn,
    /// The palettes its remappers compact its merged skeleton into.
    pub remaps: Remaps,
    /// What the lists its parts run capture of the game's bones.
    pub captured: Captured,
    /// Each pass of the mod's own that draws its files into a texture its draws wear, by its section as its ini spells
    /// it: read as a render, or why it is not one.
    pub renders: Vec<(String, Result<Render, Refused>)>,
    /// Each pass its parts reach that composes textures of the mod's own, by its section as its ini spells it and in its
    /// order, or why it is not run.
    pub composed: Vec<(String, Result<Composed, Refused>)>,
    /// Each kept `[Resource*]` section's file, as written, and the colour space its `color_space` reads it in, if it
    /// names one.
    pub spaces: Vec<(String, Option<dxgi_family::ColourSpace>)>,
    /// The files its own `[Resource*]` sections name: a buffer another ini declares is never its own, nor a set of
    /// its own.
    pub declared: Declared,
    /// The file each `[Resource*]` it can bind names, by its section's name, lowercased, as written from its own
    /// folder: one another ini declares in a namespace included.
    pub resources: BTreeMap<String, String>,
    /// The variables and slots whose value grew past what the ini's run or its menu's reading follows, or never came to
    /// rest, as the ini spells them, so a draw it decides may draw in any state.
    pub given_up: Vec<String>,
    /// Each section that draws a part, by its name as its ini spells it, and the part's number.
    pub parts: BTreeMap<String, u32>,
}

/// The game's own parts an ini draws again over its streams.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameRange {
    pub component: u32,
    pub first: u32,
    pub count: u32,
}

/// A component drawn again on what a pass of the mod's own wrote at an unordered view: that pass's trim of the
/// game's part.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
        resources.get(resource).filter(|file| is_image(file))
    }
}

/// The buffers an ini declares: the vertex buffers by the slot its draws bind them to, the index buffer, and the
/// importer's tables by the register of the pass that reads them.
///
/// What a slot holds is the game's vertex format's to say, and nothing here opens any of them — a section name and a
/// filename is all an ini has to give, and reading them is the caller's half of the job.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct BufferSet {
    pub index: Option<Buffer>,
    /// `vb0`, `vb1` and so on: each slot a draw binds a file to.
    pub vertex: BTreeMap<u32, Buffer>,
    /// The full bone ids, for a skeleton with more than 255 bones.
    ///
    /// The blend stream stores an id in one byte, so bone 261 is written as 5. A mod
    /// whose merged skeleton overflows that ships this alongside — sixteen bits
    /// per influence — and the game reconstructs the real buffer at draw time.
    /// 278 of 924 meshes in a real library have one, and reading their blend
    /// buffer without it puts every high-numbered bone on the wrong joint.
    pub blend_remap: Option<Buffer>,
    /// Which bone each slot of a remapped component's skeleton is drawn from.
    ///
    /// A component whose bones do not fit one byte is drawn against a
    /// *rebuilt* skeleton rather than the merged one, and this table is how it
    /// is rebuilt: one map per remapped component, each entry naming the merged
    /// skeleton's bone that slot takes. Which makes it the second place a
    /// vertex group is numbered, and the reason a renumbering has to reach it —
    /// see [`BufferSet::blend_remap`].
    pub blend_forward: Option<Buffer>,
    /// The other way through the same table: which slot of a rebuilt palette a merged bone sits in, which is what
    /// the pass rewriting a blend buffer looks each influence up in.
    pub blend_reverse: Option<Buffer>,
    /// Each blend file a remap pass rewrites through a table of full ids of its own, by its file as written,
    /// lowercased, with that table: a run's own blend stream is read through its table, not [`Self::blend_remap`].
    pub blend_remaps: BTreeMap<String, Buffer>,
    /// Each blend file a remap pass rewrites, keyed as [`Self::blend_remaps`], with the table of slots it reads it through.
    pub blend_reverses: BTreeMap<String, Option<Buffer>>,
    /// The three the morphs live in, declared by 685 of 927 inis.
    ///
    /// Read together or not at all: the offsets say where a key's entries
    /// begin, the ids say which vertex each moves, and the third says how far.
    /// Any one alone describes nothing.
    pub shape_offset: Option<Buffer>,
    pub shape_vertex_id: Option<Buffer>,
    pub shape_vertex_offset: Option<Buffer>,
}

impl BufferSet {
    /// What [`Self::blend_remaps`] and [`Self::blend_reverses`] hold the table of `blend` under.
    pub fn key(blend: &Buffer) -> String {
        blend.file.to_ascii_lowercase()
    }

    /// The table of full bone ids a remap pass rewrites `blend` through, where one does.
    pub fn blend_remap_of(&self, blend: &Buffer) -> Option<&Buffer> {
        self.blend_remaps.get(&Self::key(blend))
    }

    /// The table of slots a remap pass rewrites `blend` through, where one does and none through another.
    pub fn blend_reverse_of(&self, blend: &Buffer) -> Option<&Buffer> {
        self.blend_reverses.get(&Self::key(blend))?.as_ref()
    }

    /// The table the mesh's own blend stream is rewritten through: the one a pass rewrites its own buffer through,
    /// else the first any remap pass binds.
    pub fn own_blend_remap(&self) -> Option<&Buffer> {
        self.vertex.values().find_map(|own| self.blend_remap_of(own)).or(self.blend_remap.as_ref())
    }
}

/// The buffers one draw reads, as the command lists that ran before it bound them.
///
/// `None` in a slot is a buffer no line bound to a file there: the game's own, or one a compute pass fills.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct DrawSource {
    /// `ib`.
    pub index: Option<Buffer>,
    /// `vb0` to `vb4`, by slot.
    pub vertex: [Option<Buffer>; STREAMS],
}

/// The vertex buffers an object's draws were paired with, which an exporter binds in overrides of their own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VertexSet {
    /// The override that binds the first of them, lowercased.
    pub section: String,
    /// The hash that override matches, lowercased, where it states one.
    pub hash: Option<String>,
    /// By slot.
    pub buffers: BTreeMap<u32, Buffer>,
    /// The `[Resource*]` each slot was bound to, lowercased.
    pub resources: BTreeMap<u32, String>,
    /// The hash of the override that binds each slot, where it states one.
    pub hashes: BTreeMap<u32, String>,
}

/// A vertex buffer an override binds apart from the draws, which a draw of its object reads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoundApart {
    pub slot: u32,
    /// The `[Resource*]` bound, lowercased.
    pub resource: String,
    pub buffer: Buffer,
    /// The override that binds it, lowercased, and the hash it matches, where it states one.
    pub section: String,
    pub hash: Option<String>,
}

/// One `[Constants]` global.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Constant {
    /// Without the `$`.
    pub name: String,
    pub value: i32,
    /// `global persist` rather than plain `global`.
    ///
    /// The distinction is the whole filter: only persistent variables survive a
    /// game restart, which is what makes them user-facing. Every draw in a real
    /// library also references non-persistent bookkeeping — `merge_status_id_0`
    /// appears in 205 inis — and offering those as variants would invent
    /// toggles nobody can press.
    pub persistent: bool,
}

/// A section that removes one of the game's objects, or the one part of it whose range it states: a hash,
/// `handling = skip` or `ib = null`, and no draw or `run` of a list the file declares or the loader holds beside it.
///
/// The same keyword beside a draw is a component somebody replaces, and in a
/// `[ShaderOverride*]` it removes draws by shader rather than an object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Removal {
    /// The section's name as the file spells it, without its brackets.
    pub section: String,
    /// The last `hash =` in it, lowercased: the one the loader matches on.
    pub hash: String,
    /// The OR of every branch a `handling = skip` in it sits under.
    pub condition: Condition,
    /// The range it states, `(first, count)`: the one part it removes; the whole object where it states none. A count
    /// of 0 is a `match_first_index` stated alone: the part starting there, as long as the object's shape says.
    pub part: Option<(u32, u32)>,
}

/// The files an ini's own `[Resource*]` sections name, by which a buffer is the ini's own or another's.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Declared(BTreeSet<String>);

impl Declared {
    /// The files of the buffers `declared`.
    pub fn of<'b>(declared: impl Iterator<Item = &'b Buffer>) -> Self {
        Self(declared.map(|buffer| buffer.file.to_ascii_lowercase()).collect())
    }

    /// Whether `buffer` is a file of the ini's own.
    pub fn name(&self, buffer: &Buffer) -> bool {
        self.0.contains(&buffer.file.to_ascii_lowercase())
    }
}

/// An array a `[Resource*]` section declares: how many elements, of the format it states.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Array {
    /// Its `array`.
    pub elements: u32,
    /// Its `format`, verbatim; empty where it states none.
    pub format: String,
}

impl Array {
    /// The array `resource` declares, where it declares one.
    pub fn of(resource: &Resource) -> Option<Self> {
        Some(Array { elements: resource.array()?, format: resource.format.clone().unwrap_or_default() })
    }
}
