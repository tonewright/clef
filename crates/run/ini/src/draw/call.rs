// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! One draw an ini makes, and what each way to it binds.

use serde::Serialize;
use ts_rs::TS;

use xxmi_eval::{Framework, PictureFilter};

use super::{Condition, DrawSource, Role, Shaded, Fade};

/// The sheets one way to a draw binds.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Bound {
    /// When the draw is reached this way.
    pub condition: Condition,
    /// By register, the `[Resource*]` it holds, lowercased; `None` where the reader cannot tell which.
    pub registers: Vec<(u32, Option<String>)>,
    /// By role, the `[Resource*]` a library's list set it from for this draw, lowercased; `None` where the reader
    /// cannot tell which.
    #[serde(default)]
    pub roles: Vec<(Role, Option<String>)>,
    /// By picture filter, the `[Resource*]` its first bind since the snapshot holds for this draw, lowercased; `None`
    /// where the reader cannot tell which.
    #[serde(skip)]
    #[ts(skip)]
    pub pictures: Vec<(PictureFilter, Option<String>)>,
    /// By register, the `[Resource*]` it holds for each game texture hash the mod's checked sections name, lowercased,
    /// where that differs from `registers`.
    #[serde(skip)]
    #[ts(skip)]
    pub swaps: Vec<(u32, Vec<(u32, String)>)>,
    /// By pixel constant buffer register (`ps-cb4`), the section of the pass of the mod's own whose output, or a copy
    /// of it, it holds, and the resource the pass wrote it into where a copy names one.
    #[serde(skip)]
    #[ts(skip)]
    pub stood: Vec<(String, String, Option<String>)>,
}

impl Bound {
    pub(crate) fn none(condition: Condition) -> Self {
        Bound { condition, registers: Vec::new(), roles: Vec::new(), pictures: Vec::new(), swaps: Vec::new(), stood: Vec::new() }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.registers.is_empty() && self.roles.is_empty() && self.pictures.is_empty() && self.swaps.is_empty() && self.stood.is_empty()
    }

    pub(crate) fn binds_as(&self, other: &Bound) -> bool {
        (&self.registers, &self.roles, &self.pictures, &self.swaps, &self.stood) == (&other.registers, &other.roles, &other.pictures, &other.swaps, &other.stood)
    }
}

/// One `drawindexed`, and what has to be true for it to run.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct DrawCall {
    /// From `[TextureOverrideComponentN]`.
    pub component: u32,
    pub first_index: u32,
    pub count: u32,
    /// The base vertex its line states, where a number.
    #[serde(skip)]
    #[ts(skip)]
    pub base_vertex: Option<i32>,
    /// Whether it draws the whole index buffer bound where it runs (`drawindexed = auto`): `count` is 0 until a reader
    /// of that buffer sets it.
    #[serde(skip)]
    #[ts(skip)]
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
    /// usable. `Lynae - Office Lady` has twelve draws in component 4 and
    /// exactly two of them see-through — the other ten are her legs, her shoes
    /// and a mirror. Marking the component fades all twelve.
    #[serde(default)]
    pub opacity: Option<f32>,
    /// What the section this draw was moved into asked for, whole.
    ///
    /// `None` is solid: the draw is an ordinary `drawindexed` in the
    /// component's own list. Anything else was reached through a `run`, and
    /// what it asks for is here rather than flattened into
    /// [`Self::opacity`] — a renderer has to tell a constant from a per-texel
    /// alpha, and a spelling neither of those from both.
    #[serde(default)]
    pub fade: Option<Fade>,
    /// Where a mask a framework's list cuts by is bound for this draw ([`Framework::cuts_by`]), within its condition;
    /// `None` where no way to it holds one.
    #[serde(default)]
    pub cut: Option<Condition>,
    /// The framework's lists run before it in its section, those that clear what lists set left out, as its `run` lines
    /// name them.
    #[serde(skip)]
    #[ts(skip)]
    pub listed: Vec<String>,
    /// The buffers it draws from. A line whose runs bind different buffers is one call per buffers, each under
    /// the condition it draws them under.
    #[serde(default)]
    pub source: DrawSource,
    /// What each way to it holds at its index and position slots, each way once; empty where the reader did not
    /// follow one.
    #[serde(skip)]
    #[ts(skip)]
    pub slots: Vec<Slots>,
    #[serde(skip)]
    #[ts(skip)]
    pub(super) beside: Option<Vec<(DrawSource, Condition)>>,
    #[serde(skip)]
    #[ts(skip)]
    pub(super) lent: Option<Vec<(DrawSource, Condition)>>,
    /// What each way to it binds at its `ps-tN` registers; empty where no way binds one, `None` where the reader did
    /// not follow its ways.
    #[serde(default)]
    pub bound: Option<Vec<Bound>>,
    /// The bones it reads where the framework's merger has a draw read them.
    #[serde(skip)]
    #[ts(skip)]
    pub skeleton: Skeleton,
    /// The mod's palette it reads at each other register the framework names the game's palettes at; ways to one line
    /// reading different ones there are calls of their own.
    #[serde(skip)]
    #[ts(skip)]
    pub palettes: Vec<(String, Skeleton)>,
    /// The pass of the mod's own that last wrote, before it, the palette it reads in [`Self::skeleton`], by its section;
    /// ways to one line reading another writer's are calls of their own.
    #[serde(skip)]
    #[ts(skip)]
    pub written_by: Option<String>,
    /// Whether that palette is one a forward remap built for the slots a blend pass rewrote its bone ids to; `None` where
    /// its section binds no palette, so it keeps what an earlier section of the same draw bound.
    #[serde(skip)]
    #[ts(skip)]
    pub remapped: Option<bool>,
    /// What the custom shaders it is reached under draw it with, where one of them sets anything.
    #[serde(skip)]
    #[ts(skip)]
    pub shaded: Option<Shaded>,
    /// What of its part it draws again over, under another custom shader.
    #[serde(skip)]
    #[ts(skip)]
    pub layer: Option<Over>,

    /// Which `drawindexed` line this was read from, as an index into [`super::draw_line_numbers`]; two calls that one line
    /// draws share it. `None` where no line declares the draw.
    #[serde(default)]
    #[ts(type = "number | null")]
    pub ordinal: Option<usize>,
    /// The other draw lines this call stands for, as [`Self::ordinal`] numbers them: another branch's alike call joined into it, or a shader's draw of the range the part draws already.
    #[serde(default)]
    #[ts(type = "number[]")]
    pub ordinals: Vec<usize>,
    /// The target of the mod's own a pass draws it into in place of the game's.
    #[serde(skip)]
    #[ts(skip)]
    pub into: Option<xxmi_program::Target>,
    /// The pixel registers its ways hold what they leave to its part at, so nothing there is untold.
    #[serde(skip)]
    #[ts(skip)]
    pub left: Vec<u32>,
    #[serde(skip)]
    #[ts(skip)]
    pub(crate) reached: usize,
    #[serde(skip)]
    #[ts(skip)]
    pub(crate) composited: bool,
    #[serde(skip)]
    #[ts(skip)]
    pub(crate) handed: Option<usize>,
}

impl DrawCall {
    pub(super) fn held(calls: &[DrawCall], framework: Option<&Framework>, resource: &str, component: u32, register: u32) -> Option<Role> {
        let leaves = |role: &Role| framework.is_some_and(|framework| framework.leaves_at(*role, register));
        let ways = calls.iter().filter(|call| call.component == component).flat_map(|call| call.bound.iter().flatten());
        let ways = ways.filter(|way| way.registers.iter().any(|(at, bound)| *at == register && bound.as_deref() == Some(resource)));
        let mut held = ways.map(|way| way.roles.iter().find(|(role, at)| at.as_deref() == Some(resource) && leaves(role)).map(|(role, _)| *role));
        let first = held.next()??;
        held.all(|role| role == Some(first)).then_some(first)
    }

    pub(super) fn draws(&self) -> bool {
        !self.condition.is_never() || self.beside.iter().flatten().any(|(_, when)| !when.is_never())
    }

    pub(super) fn drawn(component: u32, first_index: u32, count: u32, label: Option<String>) -> DrawCall {
        let (bound, skeleton, shaded, layer, ordinal) = (None, Skeleton::Unknown, None, None, None);
        DrawCall { component, first_index, count, base_vertex: None, whole: false, label, condition: Condition::always(), opacity: None, fade: None, cut: None, listed: Vec::new(), slots: Vec::new(), beside: None, lent: None, source: DrawSource::default(), bound, skeleton, palettes: Vec::new(), written_by: None, remapped: None, shaded, layer, ordinal, ordinals: Vec::new(), into: None, left: Vec::new(), reached: 0, composited: false, handed: None }
    }
}

/// What a draw's index or position slot holds.
#[derive(Debug, Clone, PartialEq, Eq)]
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slots {
    pub index: Slot,
    pub position: Slot,
}

impl Slots {
    pub(super) fn add_to(self, ways: &mut Vec<Self>) {
        if !ways.contains(&self) {
            ways.push(self);
        }
    }
}

/// The bones a draw reads where the framework's merger has a draw read them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    Placed(xxmi_shaded::Drawn),
    /// Its own range of an index buffer of its own over its part's vertices, drawn as one draw, as a reader of the
    /// buffers decides.
    Own,
    /// None of its part's triangles: a draw into a picture of the mod's own, which no reader draws unless it takes it as
    /// a run.
    Apart,
}
