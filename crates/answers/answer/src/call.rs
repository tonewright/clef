// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! One draw of an ini's, and what has to be true for it to run.

use serde::{Deserialize, Serialize};
use xxmi_blend::Fade;
use xxmi_logic::Condition;

use crate::draws::DrawSource;
use crate::role::Role;
use crate::shaded::{Drawn, Shaded, Target};
use crate::texture::PictureFilter;

/// The sheets one way to a draw binds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bound {
    /// When the draw is reached this way.
    pub condition: Condition,
    /// By register, the `[Resource*]` it holds, lowercased; `None` where the reader cannot tell which.
    pub registers: Vec<(u32, Option<String>)>,
    /// By role, the `[Resource*]` a library's list set it from for this draw, lowercased; `None` where the reader
    /// cannot tell which.
    pub roles: Vec<(Role, Option<String>)>,
    /// By picture filter, the `[Resource*]` its first bind since the snapshot holds for this draw, lowercased; `None`
    /// where the reader cannot tell which.
    pub pictures: Vec<(PictureFilter, Option<String>)>,
    /// By register, the `[Resource*]` it holds for each game texture hash the mod's checked sections name, lowercased,
    /// where that differs from `registers`.
    pub swaps: Vec<(u32, Vec<(u32, String)>)>,
    /// What each pixel constant buffer register holds that a pass of the mod's own wrote.
    pub stood: Vec<Stood>,
}

/// What a pass of the mod's own wrote, or a copy of it, standing in at a pixel constant buffer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stood {
    /// The register, as `ps-cb4`.
    pub at: String,
    /// The pass's section.
    pub pass: String,
    /// Which run of that section wrote it, as [`Computes::run`](crate::component::Computes::run) names one; `None` where another ini ran it.
    pub run: Option<usize>,
    /// The resource the pass wrote it into, where a copy names one.
    pub rows: Option<String>,
}

impl Bound {
    /// Nothing bound, where `condition` holds.
    pub fn none(condition: Condition) -> Self {
        Bound { condition, registers: Vec::new(), roles: Vec::new(), pictures: Vec::new(), swaps: Vec::new(), stood: Vec::new() }
    }

    /// Whether it binds nothing.
    pub fn is_empty(&self) -> bool {
        self.registers.is_empty() && self.roles.is_empty() && self.pictures.is_empty() && self.swaps.is_empty() && self.stood.is_empty()
    }

    /// Whether it binds what `other` does, wherever each holds.
    pub fn binds_as(&self, other: &Bound) -> bool {
        (&self.registers, &self.roles, &self.pictures, &self.swaps, &self.stood) == (&other.registers, &other.roles, &other.pictures, &other.swaps, &other.stood)
    }
}

/// One `drawindexed`, and what has to be true for it to run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DrawCall {
    /// From `[TextureOverrideComponentN]`.
    pub component: u32,
    pub first_index: u32,
    pub count: u32,
    /// The base vertex its line states, where a number.
    pub base_vertex: Option<i32>,
    /// Whether it draws the whole index buffer bound where it runs (`drawindexed = auto`): `count` is 0 until a reader
    /// of that buffer sets it.
    pub whole: bool,
    /// From the `; Draw Component 1.002` comment above it — the closest thing
    /// to a part name anybody wrote down.
    pub label: Option<String>,
    pub condition: Condition,
    /// How opaque this *draw* is, where the mod says so with a constant.
    ///
    /// `None` where there is no constant to have — the draw is solid, or its
    /// opacity is per texel; [`Self::fade`] separates those two and this
    /// cannot.
    ///
    /// Per draw and not per component, which is the whole of what makes it
    /// usable. A component may have twelve draws and two of them see-through,
    /// the other ten the legs, the shoes and a mirror. Marking the component
    /// fades all twelve.
    pub opacity: Option<f32>,
    /// What the section this draw was moved into asked for, whole.
    ///
    /// `None` is solid: the draw is an ordinary `drawindexed` in the
    /// component's own list. Anything else was reached through a `run`, and
    /// what it asks for is here rather than flattened into
    /// [`Self::opacity`] — a renderer has to tell a constant from a per-texel
    /// alpha, and a spelling neither of those from both.
    pub fade: Option<Fade>,
    /// Where a mask a framework's list cuts by (`cuts_by` of its table) is bound for this
    /// draw, within its condition; `None` where no way to it holds one.
    pub cut: Option<Condition>,
    /// The framework's lists run before it in its section, those that clear what lists set left out, as its `run` lines
    /// name them.
    pub listed: Vec<String>,
    /// The buffers it draws from. A line whose runs bind different buffers is one call per buffers, each under
    /// the condition it draws them under.
    pub source: DrawSource,
    /// What each way to it holds at its index and position slots, each way once; empty where the reader did not
    /// follow one.
    pub slots: Vec<Slots>,
    /// What each way to it binds at its `ps-tN` registers; empty where no way binds one, `None` where the reader did
    /// not follow its ways.
    pub bound: Option<Vec<Bound>>,
    /// The bones it reads where the framework's merger has a draw read them.
    pub skeleton: Skeleton,
    /// The mod's palette it reads at each other register the framework names the game's palettes at; ways to one line
    /// reading different ones there are calls of their own.
    pub palettes: Vec<(String, Skeleton)>,
    /// The pass of the mod's own that last wrote, before it, the palette it reads in [`Self::skeleton`], by its section;
    /// ways to one line reading another writer's are calls of their own.
    pub written_by: Option<String>,
    /// Whether that palette is one a forward remap built for the slots a blend pass rewrote its bone ids to; `None` where
    /// its section binds no palette, so it keeps what an earlier section of the same draw bound.
    pub remapped: Option<bool>,
    /// What the custom shaders it is reached under draw it with, where one of them sets anything.
    pub shaded: Option<Shaded>,
    /// What of its part it draws again over, under another custom shader.
    pub layer: Option<Over>,

    /// Which `drawindexed` line this was read from, as an index into `xxmi_syntax::draw_line_numbers`; two calls that one line
    /// draws share it. `None` where no line declares the draw.
    pub ordinal: Option<usize>,
    /// The other draw lines this call stands for, as [`Self::ordinal`] numbers them: another branch's alike call joined into it, or a shader's draw of the range the part draws already.
    pub ordinals: Vec<usize>,
    /// The target of the mod's own a pass draws it into in place of the game's.
    pub into: Option<Target>,
    /// The pixel registers its ways hold what they leave to its part at, so nothing there is untold.
    pub left: Vec<u32>,
    /// Where among its ini's draws the loader reaches it.
    pub reached: usize,
}

impl DrawCall {
    /// A draw of `count` indices of `component` from `first_index`, always drawn, nothing read of what it wears yet.
    pub fn drawn(component: u32, first_index: u32, count: u32, label: Option<String>) -> DrawCall {
        let (bound, skeleton, shaded, layer, ordinal) = (None, Skeleton::Unknown, None, None, None);
        DrawCall { component, first_index, count, base_vertex: None, whole: false, label, condition: Condition::always(), opacity: None, fade: None, cut: None, listed: Vec::new(), slots: Vec::new(), source: DrawSource::default(), bound, skeleton, palettes: Vec::new(), written_by: None, remapped: None, shaded, layer, ordinal, ordinals: Vec::new(), into: None, left: Vec::new(), reached: 0 }
    }

    /// A layer of no range, drawn as `shaded` with the part this draw is of, in the bones and the buffers it is drawn with.
    pub fn beside(&self, condition: Condition, shaded: Shaded, layer: Over) -> DrawCall {
        DrawCall { condition, shaded: Some(shaded), layer: Some(layer), source: self.source.clone(), skeleton: self.skeleton.clone(), palettes: self.palettes.clone(), ..DrawCall::drawn(self.component, 0, 0, None) }
    }
}

/// What a draw's index or position slot holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Slot {
    /// A file the draw's own ini declares.
    File,
    /// A file another ini of the mod declares, by the resource as the draw spells it.
    Beside(String),
    /// What the game bound, which no line replaced.
    Game,
    /// What the game bound at the draw of another component, by its id, whose section saved it.
    Copied(u32),
    /// No file, and a `cs-uN` line of the mod binds the resource, as the draw spells it.
    Computed(String),
    /// Bound to nothing, or to a resource nothing fills.
    Nothing,
    /// Something the reading cannot tell.
    Unread,
}

/// What one way to a draw holds at its index and position slots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slots {
    pub index: Slot,
    pub position: Slot,
}

impl Slots {
    /// Adds these to `ways` where they are not among them.
    pub fn add_to(self, ways: &mut Vec<Self>) {
        if !ways.contains(&self) {
            ways.push(self);
        }
    }
}

/// The bones a draw reads where the framework's merger has a draw read them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Skeleton {
    /// Not known, or the ways to it bind different ones.
    #[default]
    Unknown,
    /// The game's own, which every way to it leaves bound or binds back.
    Game,
    /// A skeleton of the mod's, by the resource its merges write (`Merge::skeleton`).
    Mod(String),
}

impl Skeleton {
    /// The skeleton of the mod's it names, if any.
    pub fn as_deref(&self) -> Option<&str> {
        match self {
            Skeleton::Mod(name) => Some(name),
            Skeleton::Unknown | Skeleton::Game => None,
        }
    }
}

/// What a draw made again over its part lies over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Over {
    /// The last earlier call drawing from its vertex streams and skeleton wherever it draws, over its range where both
    /// read one index buffer, until a reader of the buffers finds the calls holding its triangles where it reads one of
    /// its own: by its first index, count and [`DrawCall::ordinal`].
    Run(u32, u32, Option<usize>),
    /// Earlier calls drawing from its vertex streams and skeleton whose ranges of its index buffer hold its own between
    /// them, drawn wherever it is or, where its shader only draws over what is drawn, at all; or, for such a shader
    /// reading an index buffer of its own, every call of its part drawing from them, its triangles still to be found
    /// among theirs.
    Part,
    /// None of its part's triangles: a draw of no buffer whose shader places its vertices, drawn beside the part.
    Placed(Drawn),
    /// None of its part's triangles: a draw of no buffer over the frame's scene once it is lit, from a
    /// `[ShaderOverride*]` of a shader the framework names, on the first part its ini draws.
    AfterScene(Drawn),
    /// Its own range of an index buffer of its own over its part's vertices, drawn as one draw, as a reader of the
    /// buffers decides.
    Own,
    /// None of its part's triangles: a draw into a picture of the mod's own, which no reader draws unless it takes it as
    /// a run.
    Apart,
}
