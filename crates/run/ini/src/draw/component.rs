// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a `[TextureOverrideComponentN]` claims about its component.
//!
//! Its own file because it is a different question from the rest of [`super`].
//! That one answers what to *draw* and out of which buffers; none of this is
//! about drawing at all. It is what the **game** matches on — a hash, a range,
//! and the block of the merged skeleton the component occupies — and it is read
//! by nothing in the preview and by everything about building the mod again.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use xxmi_syntax::Document;

/// What a `[TextureOverrideComponentN]` claims about its component.
///
/// None of it is about drawing, which is why it sits apart from `DrawCall`:
/// it is what the *game* matches on, and what a re-export has to reproduce.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ComponentInfo {
    pub id: u32,
    /// The name of the game's own part this section dresses, where it is no part of the mod's: it draws nothing, and
    /// the game draws the object. See [`super::dressed`].
    pub own: Option<String>,
    pub hash: Option<String>,
    pub match_first_index: u32,
    pub match_index_count: u32,
    /// Whether its section states `match_first_index` or `match_index_count`: one that states neither matches every
    /// draw of its hash.
    #[serde(default)]
    #[ts(skip)]
    pub ranged: bool,
    /// Its `match_priority`: the loader runs the sections claiming one draw in rising priority.
    #[serde(default)]
    pub priority: i32,
    /// The `vg_offset` and `vg_count` this component assigns into the WWMI
    /// namespace — where its bones sit in the merged skeleton the mod was
    /// built against.
    ///
    /// Declared by 683 of 930 inis, and all-or-nothing: a mod either states it
    /// for every component or for none. The other 247 have to have it read off
    /// their own mesh, and inheriting somebody else's layout instead is what
    /// produces noodle limbs. An ini stating none that ships its own bone tables
    /// takes it from them ([`mapped`]).
    pub vg_offset: Option<u32>,
    pub vg_count: Option<u32>,
    /// Why the ini's own bone tables (`[ResourceDrawBoneMapComponentN]`) give this component no range, where it ships them.
    #[serde(default)]
    #[ts(skip)]
    pub unread_bones: Option<String>,
    /// Why what the loader draws from this component's section is not all read: a draw it reaches that no call came from.
    #[serde(default)]
    #[ts(skip)]
    pub lost: Option<String>,
    /// The passes of the mod's own, by what they run, that change what this component's draws bind and that the host
    /// does not run: drawn as its files hold it.
    #[serde(default)]
    #[ts(skip)]
    pub computed: Vec<String>,
    /// Every pass of the mod's own its section runs, in the order its section runs them; not serialized, so a reading
    /// that has been through a file holds none.
    #[serde(skip)]
    #[ts(skip)]
    pub computes: Vec<Computes>,
    /// Every pass of the mod's own a list in another ini ran for its section; not serialized, read only by the rig reader.
    #[serde(skip)]
    #[ts(skip)]
    pub reached: Vec<Reached>,
    /// Each run of the framework's merger its section makes, in order; the one into the mesh's skeleton
    /// ([`Draws::skeleton`](super::Draws::skeleton)) is [`Self::vg_offset`] and [`Self::vg_count`].
    #[serde(default)]
    #[ts(skip)]
    pub merges: Vec<Merge>,
    /// The skeletons its section runs the merger into at a range it does not set: whatever range the last section
    /// left, which the loader's order decides.
    #[serde(default)]
    #[ts(skip)]
    pub unranged: Vec<String>,
    /// The part whose posed vertices its draws are drawn from, where that part's section saved them and this one's
    /// bound the copy: set by `xxmi_meshes::by_set`, which gives such draws a mesh of their own.
    #[serde(default)]
    #[ts(skip)]
    pub copied: Option<Copied>,
    /// Whether *any* draw of this component is drawn with alpha blending.
    ///
    /// Read from the mod rather than inferred, which makes it the one material
    /// property here that does not have to be guessed at. A component override
    /// that runs a section setting a `blend` is declaring that part
    /// see-through, and mod authors name those sections plainly —
    /// `CustomShaderTransparency`, `CustomShaderTransparencyCloth`,
    /// `CustomShaderTransparency_Glass`. Measured over a real library: 428
    /// `blend` declarations in 235 of 1,122 inis, and **272 component
    /// overrides across 99 inis run one**.
    ///
    /// Decided by following the `run`, not by the section's name. A name is a
    /// convention and this is a fact about the draw — and the two disagree
    /// often enough to matter, since 83 of the blending sections are called
    /// `CustomShaderDraw` and say nothing about transparency at all.
    ///
    /// A summary, and not the thing to render from — see
    /// [`crate::DrawCall::opacity`], which is per draw. `Lynae - Office Lady`
    /// has twelve draws in component 4 and two of them see-through, so a
    /// component-level answer fades her legs and her shoes along with the two
    /// that asked for it.
    pub translucent: bool,
    /// How opaque, where the mod says so with a `blend_factor`.
    ///
    /// `None` means see-through by the source alpha rather than by a constant —
    /// `blend = ADD SRC_ALPHA INV_SRC_ALPHA`, where the texture decides per
    /// texel. A value means the whole draw is at that fraction, which is the
    /// commoner form: the community's tooling writes
    /// `blend = ADD BLEND_FACTOR INV_BLEND_FACTOR` with the opacity in
    /// `blend_factor[0..2]`, and 281 of 428 blends in a real library are that
    /// spelling.
    pub opacity: Option<f32>,
    /// Each number the section sets a variable to under no condition, as `(name, value)`, the name lowercased and
    /// without its `$`: what the loader writes whenever the game draws this component, whatever the mod's state.
    #[serde(default)]
    #[ts(skip)]
    pub sets: Vec<(String, f64)>,
    /// Each resource the ini swaps by hash that its section, or a list it runs, binds at a pixel register only under a
    /// test of the shader: where its file draws, not its role; not serialized.
    #[serde(skip)]
    #[ts(skip)]
    pub armed: BTreeSet<String>,
    /// Each resource the ini swaps by hash that its section, or a list it runs, binds at a pixel register outside any
    /// shader arm; not serialized.
    #[serde(skip)]
    #[ts(skip)]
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

/// One line of a component section, as a claim about the component.
///
/// The vg pair is written as an assignment to a *namespaced global* — the name ends
/// in `vg_offset` and begins with a namespace this crate has no business
/// knowing — so it is matched on the tail rather than the whole.
pub(super) fn claim(key: &str, value: &str, info: &mut ComponentInfo, unconditioned: impl FnOnce() -> bool) {
    if assigns(key, "vg_offset") {
        info.vg_offset = value.parse().ok();
    } else if assigns(key, "vg_count") {
        info.vg_count = value.parse().ok();
    } else if let (Some(name), Ok(n)) = (key.trim().strip_prefix('$'), value.trim().parse::<f64>()) {
        if unconditioned() {
            info.sets.push((name.to_ascii_lowercase(), n));
        }
    }
}

pub(super) fn assigns(key: &str, suffix: &str) -> bool {
    key.len() >= suffix.len() && key.as_bytes()[key.len() - suffix.len()..].eq_ignore_ascii_case(suffix.as_bytes())
}

pub(super) fn mapped(source: &str, document: &Document, parts: &BTreeMap<String, u32>, mut components: Vec<ComponentInfo>) -> Vec<ComponentInfo> {
    if components.iter().any(|c| c.vg_offset.is_some() || c.vg_count.is_some()) {
        return components;
    }
    match xxmi_remaps::tabled(source, document, parts) {
        None => {}
        Some(Ok(ranges)) => {
            for c in &mut components {
                (c.vg_offset, c.vg_count) = ranges.get(&c.id).map_or((None, None), |&(offset, count)| (Some(offset), Some(count)));
            }
        }
        Some(Err(why)) => components.iter_mut().for_each(|c| c.unread_bones = Some(why.clone())),
    }
    components
}

/// A pass of the mod's own, run by a component's section: its section and the shader file its `cs`
/// names, as written, and the resource each register held for it, lowercased, with the buffer one declares.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Computes {
    /// Its section.
    pub pass: String,
    /// The file its `cs` names.
    pub shader: Option<String>,
    /// Its thread groups as its section states them; `None` where it states none it reads.
    pub dispatch: Option<[u32; 3]>,
    /// Each register, the resource it held and the buffer that resource declares.
    pub bound: Vec<(String, String, Option<super::Buffer>)>,
    /// Each way it ran: when, and the ini parameters it ran with.
    pub ways: Vec<(super::Condition, Params)>,
    /// What each register held on each of `ways` that is a resource of the mod's, where its ways bind otherwise; empty
    /// where every way binds all of `bound`.
    pub each: Vec<Vec<(String, String, Option<super::Buffer>)>>,
    /// What each register held on each of `ways` that is no resource of the mod's.
    pub others: Vec<Vec<(String, Held)>>,
    /// Each resource of `bound` whose section declares an array, with that array.
    pub sizes: Vec<(String, super::Array)>,
    /// Its parameters the replay finds the loader sets from what the body drew, left out of `ways`.
    pub lanes: Vec<(String, xxmi_settle::Lane)>,
    /// Each register holding a copy of what the game bound, with what the section of the resource it was copied into
    /// declares.
    pub copies: Vec<(String, super::Buffer)>,
    /// Each `cs-uN` bound to a texture of the mod's own, by its name as its `[Resource]` spells it with the kind cut,
    /// as that section declares it.
    pub textures: Vec<(String, String, xxmi_program::Texture)>,
    /// Each `cs-uN` bound to rows of the mod's own, by its name as [`Self::textures`] gives one.
    pub rows: Vec<(String, String, xxmi_program::Rows)>,
    /// Each slot of `bound` its dispatch writes ([`xxmi_eval::Computed::writes`]).
    pub writes: Vec<String>,
    /// Whether `[Present]` runs it, read where the part's draw binds what it wrote, rather than the part's sections.
    pub present: bool,
}

impl Computes {
    /// What its way `way` binds: that way's own where its ways bind otherwise, else every way's.
    pub fn bound_on(&self, way: usize) -> &[(String, String, Option<super::Buffer>)] {
        self.each.get(way).unwrap_or(&self.bound)
    }
}

/// What a register of a pass held on one way to it that is no resource of the mod's.
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// The ini parameters a pass ran with, by name, each by condition.
pub type Params = Vec<(String, xxmi_logic::Rows<xxmi_shaded::Param>)>;

/// A pass a list in another ini of the load set runs: its section there, its `cs` and groups as that ini
/// states them, its file relative to the part's ini, and each way to it with every register's resource and buffer.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Reached {
    pub pass: String,
    pub shader: Option<String>,
    pub dispatch: Option<[u32; 3]>,
    pub ways: Vec<Vec<(String, String, Option<super::Buffer>)>>,
    /// When each of `ways` ran, and the ini parameters it ran with.
    pub ran: Vec<(super::Condition, Params)>,
    /// What each register held on each of `ways` that is no resource of the mod's.
    pub others: Vec<Vec<(String, Held)>>,
    /// Each resource of `ways` whose section declares an array, with that array.
    pub sizes: Vec<(String, super::Array)>,
    /// Each `cs-uN` bound to rows of the mod's own, as [`Computes::rows`] gives them.
    pub rows: Vec<(String, String, xxmi_program::Rows)>,
    /// Each slot of `ways` its dispatch writes ([`xxmi_eval::Away::writes`]).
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
        let mut bound: Vec<(String, String, Option<super::Buffer>)> = Vec::new();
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

pub(super) fn held_of(others: &[(&str, xxmi_eval::Binding<'_>)], part: u32, part_of: &dyn Fn(usize) -> Option<u32>) -> Vec<(String, Held)> {
    let game = |register: &str, row: Option<usize>, before: bool| match row {
        Some(row) => part_of(row).map_or(Held::Unknown, |part| Held::Game { register: register.to_string(), part, before }),
        None => Held::Game { register: register.to_string(), part, before },
    };
    let held = |at: &str, binding: &xxmi_eval::Binding<'_>| match *binding {
        xxmi_eval::Binding::Saved(register, row) => game(register, row, false),
        xxmi_eval::Binding::Kept(register, row) => game(register, row, true),
        xxmi_eval::Binding::Game => Held::Game { register: at.to_string(), part, before: false },
        xxmi_eval::Binding::Merged { before } => Held::Merged { before },
        xxmi_eval::Binding::Null => Held::Nothing,
        xxmi_eval::Binding::Resource(_) | xxmi_eval::Binding::Unknown => Held::Unknown,
    };
    others.iter().map(|(at, binding)| (at.to_string(), held(at, binding))).collect()
}

pub(super) fn params_of(params: &[(&str, xxmi_logic::Rows<xxmi_eval::Param<'_>>)]) -> Params {
    params.iter().map(|(name, held)| (name.to_string(), held.map(xxmi_shaded::param))).collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Passed {
    pub(super) pass: String,
    pub(super) shader: Option<String>,
    pub(super) dispatch: Option<[u32; 3]>,
}

impl Passed {
    pub(super) fn of(document: &xxmi_syntax::Document, pass: &str) -> Self {
        let at = document.section_named(pass.as_bytes());
        let value = |key: &str| at.and_then(|at| document.value(at, key));
        let spelled = at.map_or_else(|| pass.to_string(), |at| String::from_utf8_lossy(document.text(document.sections()[at as usize].name)).into_owned());
        Passed { pass: spelled, shader: value("cs").map(|cs| cs.trim().to_string()), dispatch: value("dispatch").and_then(xxmi_syntax::value::dispatch) }
    }
}

#[cfg(test)]
mod tests {
    fn mapped(second: &str, first_body: &str) -> Vec<(Option<u32>, Option<u32>, Option<String>)> {
        tabled(&format!("format = R32G32_UINT\ndata = {second}"), first_body)
    }

    fn tabled(second: &str, first_body: &str) -> Vec<(Option<u32>, Option<u32>, Option<String>)> {
        let component = |n: u32, body: &str| format!("[TextureOverrideComponent{n}]\nhash = 0a0b0c0d\nmatch_first_index = {}\nmatch_index_count = 3\n{body}drawindexed = 3, {}, 0\n\n", n * 3, n * 3);
        let text = format!("[ResourceMergedSkeleton]\n\n{}{}[ResourceDrawBoneMapComponent0]\nformat = DXGI_FORMAT_R32G32_UINT\ndata = 0 0 1 1 2 2\n\n[ResourceDrawBoneMapComponent1]\n{second}\n", component(0, first_body), component(1, ""));
        crate::fixture::draws(&text).components.into_iter().map(|c| (c.vg_offset, c.vg_count, c.unread_bones)).collect()
    }

    fn unread(second: &str) -> String {
        tabled(second, "").remove(1).2.unwrap_or_default()
    }

    #[test]
    fn a_components_range_is_its_bone_tables_place_after_the_tables_before_it_where_it_states_none() {
        assert_eq!(mapped("0 3 1 0", ""), [(Some(0), Some(3), None), (Some(3), Some(2), None)]);
        assert_eq!(mapped("0 3 1 0", "vg_offset = 0\nvg_count = 7\n"), [(Some(0), Some(7), None), (None, None, None)]);
    }

    #[test]
    fn bone_tables_that_place_a_bone_past_its_own_slot_give_no_component_a_range() {
        let why = Some(String::from("[ResourceDrawBoneMapComponent1] places bone 1 at 5, neither its own slot 4 nor an earlier component's"));
        assert_eq!(mapped("0 3 1 5", ""), [(None, None, why.clone()), (None, None, why)]);
        assert!(unread("format = r32g32_uint\ndata = 0 3 0 4").ends_with("does not place each of its bones once"));
        assert!(unread("format = R32G32_UINT\ndata = 0 3 1").ends_with("holds no whole pairs of numbers"));
        assert!(unread("format = R32G32_UINT").ends_with("holds no whole pairs of numbers"));
        assert!(unread("format = R16_UINT\ndata = 0 3 1 0").ends_with("is not a table of R32G32_UINT pairs"));
        assert!(unread("format = R32G32_UINT\ndata = 0 3 1 0\n\n[ResourceDrawBoneMapComponent2]\nformat = R32G32_UINT\ndata = 0 5").ends_with("names a component no section draws"));
    }
}
