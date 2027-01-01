// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a part of the mesh claims of the game, and the passes that work for it.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use xxmi_logic::{Condition, Rows as Told};

use crate::asked::Buffer;
use crate::bones::Lane;
use crate::draws::Array;
use crate::resource::{Rows, Texture};
use crate::shaded::Param;

/// The ini parameters a pass ran with, by name, each by condition.
pub type Params = Vec<(String, Told<Param>)>;

/// What a `[TextureOverrideComponentN]` claims about its component.
///
/// None of it is about drawing, which is why it sits apart from `DrawCall`:
/// it is what the *game* matches on.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComponentInfo {
    pub id: u32,
    /// The name of the game's own part this section dresses, where it is no part of the mod's: it draws nothing, and
    /// the game draws the object.
    pub own: Option<String>,
    pub hash: Option<String>,
    pub match_first_index: u32,
    pub match_index_count: u32,
    /// Whether its section states `match_first_index` or `match_index_count`: one that states neither matches every
    /// draw of its hash.
    pub ranged: bool,
    /// Its `match_priority`: the loader runs the sections claiming one draw in rising priority.
    pub priority: i32,
    /// The `vg_offset` and `vg_count` its section sets, where its bones sit in the merged skeleton; by the ini's own bone
    /// tables where it sets none. An ini sets them for every component or for none.
    pub vg_offset: Option<u32>,
    pub vg_count: Option<u32>,
    /// Why the ini's own bone tables (`[ResourceDrawBoneMapComponentN]`) give this component no range, where it ships them.
    pub unread_bones: Option<String>,
    /// Why what the loader draws from this component's section is not all read: a draw it reaches that no call came from.
    pub lost: Option<String>,
    /// The passes of the mod's own, by what they run, that change what this component's draws bind and that the host
    /// does not run: drawn as its files hold it.
    pub computed: Vec<String>,
    /// Every pass of the mod's own its section runs, in the order its section runs them.
    pub computes: Vec<Computes>,
    /// Every pass of the mod's own a list in another ini ran for its section.
    pub reached: Vec<Reached>,
    /// Each run of the framework's merger its section makes, in order; the one into the mesh's skeleton
    /// ([`Draws::skeleton`](crate::draws::Draws::skeleton)) is [`Self::vg_offset`] and [`Self::vg_count`].
    pub merges: Vec<Merge>,
    /// The skeletons its section runs the merger into at a range it does not set: whatever range the last section
    /// left, which the loader's order decides.
    pub unranged: Vec<String>,
    /// The part whose posed vertices its draws are drawn from, where that part's section saved them and this one's
    /// bound the copy: set by a caller that gives such draws a mesh of their own.
    pub copied: Option<Copied>,
    /// Whether any of its draws is drawn see-through, by the sections it runs and not their names. Of the whole component:
    /// each draw's own is [`DrawCall::opacity`](crate::call::DrawCall::opacity).
    pub translucent: bool,
    /// How opaque, where the mod says so with a `blend_factor`; none where the source's alpha decides per texel.
    pub opacity: Option<f32>,
    /// Each number the section sets a variable to under no condition, as `(name, value)`, the name lowercased and
    /// without its `$`: what the loader writes whenever the game draws this component, whatever the mod's state.
    pub sets: Vec<(String, f64)>,
    /// Each resource the ini swaps by hash that its section, or a list it runs, binds at a pixel register only under a
    /// test of the shader: where its file draws, not its role.
    pub armed: BTreeSet<String>,
    /// Each resource the ini swaps by hash that its section, or a list it runs, binds at a pixel register outside any
    /// shader arm.
    pub plain: BTreeSet<String>,
}

/// One run of the framework's merger: the skeleton it writes, by the resource bound where the merger writes, and the
/// slots it puts the bones the game binds for the part at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Merge {
    /// The resource the merger writes, lowercased.
    pub skeleton: String,
    /// The first slot written.
    pub offset: u32,
    /// How many bones.
    pub count: u32,
}

/// A pass of the mod's own, run by a component's section: its section and the shader file its `cs`
/// names, as written, and the resource each register held for it, lowercased, with the buffer one declares.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Computes {
    /// Its section.
    pub pass: String,
    /// The `run` statement that ran it, one section run by two of them being two passes; `None` where another ini's
    /// did.
    pub run: Option<usize>,
    /// The file its `cs` names.
    pub shader: Option<String>,
    /// Its thread groups as its section states them; `None` where it states none it reads.
    pub dispatch: Option<[u32; 3]>,
    /// Each register, the resource it held and the buffer that resource declares.
    pub bound: Vec<(String, String, Option<Buffer>)>,
    /// Each way it ran: when, and the ini parameters it ran with.
    pub ways: Vec<(Condition, Params)>,
    /// What each register held on each of `ways` that is a resource of the mod's, where its ways bind otherwise; empty
    /// where every way binds all of `bound`.
    pub each: Vec<Vec<(String, String, Option<Buffer>)>>,
    /// What each register held on each of `ways` that is no resource of the mod's.
    pub others: Vec<Vec<(String, Held)>>,
    /// Each resource of `bound` whose section declares an array, with that array.
    pub sizes: Vec<(String, Array)>,
    /// Its parameters the replay finds the loader sets from what the body drew, left out of `ways`.
    pub lanes: Vec<(String, Lane)>,
    /// Each register holding a copy of what the game bound, with what the section of the resource it was copied into
    /// declares.
    pub copies: Vec<(String, Buffer)>,
    /// Each `cs-uN` bound to a texture of the mod's own, by its name as its `[Resource]` spells it with the kind cut,
    /// as that section declares it.
    pub textures: Vec<(String, String, Texture)>,
    /// Each `cs-uN` bound to rows of the mod's own, by its name as [`Self::textures`] gives one.
    pub rows: Vec<(String, String, Rows)>,
    /// Each slot of `bound` its dispatch writes.
    pub writes: Vec<String>,
    /// Which sections run it.
    pub by: RunBy,
}

/// Which sections run a pass a component reads.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunBy {
    /// The component's own.
    #[default]
    Part,
    /// `[Present]`, where the component's draw binds what it wrote.
    Present,
    /// Those of a shader the framework names as drawing after the scene is lit, for a layer drawn there.
    Scene,
}

impl Computes {
    /// What its way `way` binds: that way's own where its ways bind otherwise, else every way's.
    pub fn bound_on(&self, way: usize) -> &[(String, String, Option<Buffer>)] {
        self.each.get(way).unwrap_or(&self.bound)
    }
}

/// What a register of a pass held on one way to it that is no resource of the mod's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Held {
    /// What the game bound at `register` for the part `part`'s draw, saved and bound here: in the frame before where
    /// `before`, a copy kept past `[Present]`.
    Game { register: String, part: u32, before: bool },
    /// The framework merger's skeleton: this frame's merge, or where `before` that of the frame before's bones.
    Merged { before: bool },
    /// Nothing.
    Nothing,
    /// What the loader model cannot tell.
    Unknown,
}

/// A pass a list in another ini of the load set runs: its section there, its `cs` and groups as that ini
/// states them, its file relative to the part's ini, and each way to it with every register's resource and buffer.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Reached {
    pub pass: String,
    pub shader: Option<String>,
    pub dispatch: Option<[u32; 3]>,
    pub ways: Vec<Vec<(String, String, Option<Buffer>)>>,
    /// When each of `ways` ran, and the ini parameters it ran with.
    pub ran: Vec<(Condition, Params)>,
    /// What each register held on each of `ways` that is no resource of the mod's.
    pub others: Vec<Vec<(String, Held)>>,
    /// Each resource of `ways` whose section declares an array, with that array.
    pub sizes: Vec<(String, Array)>,
    /// Each `cs-uN` bound to rows of the mod's own, as [`Computes::rows`] gives them.
    pub rows: Vec<(String, String, Rows)>,
    /// Each slot of `ways` its dispatch writes.
    pub writes: Vec<String>,
}

/// The draw of the game's whose posed vertices another part's section draws from.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Copied {
    pub hash: Option<String>,
    pub first: u32,
    pub count: u32,
}

impl Reached {
    /// This pass as one its part's own ini runs.
    pub fn computes(&self) -> Computes {
        let mut bound: Vec<(String, String, Option<Buffer>)> = Vec::new();
        for held in self.ways.iter().flatten() {
            if !bound.contains(held) {
                bound.push(held.clone());
            }
        }
        let whole = self.ways.iter().all(|way| bound.iter().all(|held| way.contains(held)));
        Computes {
            pass: self.pass.clone(),
            shader: self.shader.clone(),
            dispatch: self.dispatch,
            each: if whole { Vec::new() } else { self.ways.clone() },
            ways: self.ran.clone(),
            others: self.others.clone(),
            sizes: self.sizes.clone(),
            rows: self.rows.clone(),
            writes: self.writes.clone(),
            bound,
            ..Computes::default()
        }
    }
}
