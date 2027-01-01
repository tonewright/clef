// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The shaders a mod draws with, and what each reads.

use crate::moving::Moving;
use serde::{Deserialize, Serialize};
use xxmi_blend::{Blend, TARGETS};
use xxmi_expr::Stage;
use xxmi_logic::{Condition, Rows};

/// What the custom shaders a draw is reached under draw it with, each setting the innermost's that states it; only a
/// draw under one naming a file of a stage, or one turning culling off, has one.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Shaded {
    /// The innermost custom shader it is reached under, as its own ini spells it.
    pub section: String,
    /// The vertex shader's file, from the ini's folder; `None` where the draw keeps its own.
    pub vertex: Option<String>,
    /// The pixel shader's file, as [`Self::vertex`].
    pub pixel: Option<String>,
    /// The geometry shader's file, `None` where none runs.
    pub geometry: Option<String>,
    /// Whether its draw is a list of triangles with their neighbours, six indices a triangle: `topology =
    /// triangle_list_adj`.
    pub adjacent: bool,
    /// How its colour lands on what each render target holds already, as the loader reads `blend` and `blend[n]`;
    /// `None` where it replaces it.
    pub blend: [Option<Blend>; TARGETS],
    pub depth_write: Option<bool>,
    /// Its depth test, `depth_func`'s word (`equal`), or `off` where `depth_enable` is false.
    pub depth: Option<String>,
    /// The channels it writes of each render target, red the low bit, as the loader reads `mask` and `mask[n]`, every
    /// channel where neither says, none of a target it unbinds (`o1 = null`); `None` where no line says either.
    pub write: Option<[u8; TARGETS]>,
    pub two_sided: bool,
    /// Whether a section naming a file blends or leaves depth unwritten itself: it draws over what is drawn, never
    /// as the draw it reaches in another pass.
    pub overlays: bool,
    /// Whether every way to the draw lies under a test of the game's shader: it is drawn by this shader or not at all.
    pub only: bool,
    /// Whether it draws into a picture of the mod's own in place of the game's targets (`apart`).
    pub apart: bool,
    /// Each line of its state a material cannot state, as the ini spells it.
    pub unstated: Vec<String>,
    /// Each register of a stage it names a file for, by the name the ini gives it, and what the draw holds there; a
    /// file at a pixel texture register the draw's own reading follows is there, and not here.
    pub inputs: Vec<(String, Input)>,
    /// Each pixel texture register a layer's ways bind otherwise, as rows over its ways.
    pub rows: Vec<(String, Rows<Input>)>,
    /// Each register a layer's ways bind otherwise in a form no row states, or by rows that would meet at one state.
    pub differs: Vec<String>,
    /// The ini parameters set when it draws, by name, each by condition as the loader model read it.
    pub params: Vec<(String, Rows<Param>)>,
    /// Each file it names for a stage the host does not run, a hull or domain shader, by stage.
    pub unrun: Vec<(Stage, String)>,
}

impl Shaded {
    /// Whether it names a file of a stage: a shader of the mod's own reads what the ini binds at the draw.
    pub fn ships(&self) -> bool {
        self.vertex.is_some() || self.pixel.is_some() || self.geometry.is_some()
    }

    /// What of it the game's shader still draws with: that it draws both sides, or nothing.
    pub fn sides(self) -> Option<Shaded> {
        self.two_sided.then(|| Shaded { section: self.section, two_sided: true, ..Shaded::default() })
    }

    /// Whether all it does is cut the draw's depth: a pixel shader alone, writing depth and no colour.
    pub fn cuts_depth(&self) -> bool {
        self.pixel.is_some() && self.vertex.is_none() && self.geometry.is_none() && self.write == Some([0; TARGETS]) && self.depth_write == Some(true) && self.depth.as_deref() != Some("off")
    }

    /// Whether it draws as `other` does, under whichever section.
    pub fn draws_as(&self, other: &Shaded) -> bool {
        (&self.vertex, &self.pixel, &self.geometry, self.adjacent, &self.blend, self.depth_write, &self.depth, &self.write, self.overlays) == (&other.vertex, &other.pixel, &other.geometry, other.adjacent, &other.blend, other.depth_write, &other.depth, &other.write, other.overlays)
            && (self.two_sided, self.only, self.apart, &self.unstated, &self.inputs, &self.params, &self.unrun) == (other.two_sided, other.only, other.apart, &other.unstated, &other.inputs, &other.params, &other.unrun)
            && (&self.rows, &self.differs) == (&other.rows, &other.differs)
    }

    /// The first stage the host does not run that its shaders are written around, and its file: what they draw
    /// without it is a draw nobody authored.
    pub fn around(&self) -> Option<&(Stage, String)> {
        self.unrun.first().filter(|_| self.ships())
    }
}

/// What a register holds at a draw.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Input {
    /// A file of the mod, from the ini's folder.
    File(String),
    /// A file of the mod its `[Resource*]` declares a buffer, and what buffer, at a texture register.
    Buffer(String, ShaderBuffer),
    /// What the game bound at another register, saved and bound back, and the part whose override saved it, where
    /// one did.
    Game(String, Option<u32>),
    /// What the draw holds at other texture registers in every way to it, by those registers.
    Worn(Vec<String>),
    /// Nothing: `null`, or another tool's resource.
    Off,
    /// What a compute pass of the mod writes, by the resource.
    Computed(String),
    /// A target a draw pass of the mod draws into, by the name its reader gives it.
    Picture(String),
    /// The frame's own scene, at a draw after it is lit: a copy of its colour, or the camera's depth.
    Scene(Scene),
    /// Something the reader cannot tell.
    Unknown,
}

/// What of the lit scene a register holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scene {
    /// Its colour as it stood before the draw.
    Colour,
    /// The camera's depth.
    Depth,
}

/// What a `[Resource*]` declaring a buffer holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ShaderBuffer {
    /// A typed buffer of elements of a format.
    Typed(dxgi_family::Element),
    /// A structured buffer, by its bytes an element.
    Structured(u32),
    /// A buffer the host binds none of at a texture register, by its `type` and `format` as written.
    Other { kind: String, format: String },
}

impl ShaderBuffer {
    /// What a resource of `type = kind`, `format` and `stride` holds, where its type is a buffer's: structured where `stride` is one
    /// Direct3D takes, whole words up to 2,048 bytes.
    pub fn of(kind: &str, format: &str, stride: u32) -> Option<ShaderBuffer> {
        let kind = kind.trim();
        kind.to_ascii_lowercase().ends_with("buffer").then_some(())?;
        Some(match dxgi_family::Element::parse(format) {
            Some(typed) if kind.eq_ignore_ascii_case("buffer") => ShaderBuffer::Typed(typed),
            None if kind.eq_ignore_ascii_case("structuredbuffer") && format.trim().is_empty() && (4..=2048).contains(&stride) && stride.is_multiple_of(4) => ShaderBuffer::Structured(stride),
            _ => ShaderBuffer::Other { kind: kind.to_string(), format: format.trim().to_string() },
        })
    }
}

/// What an ini parameter holds at a draw.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Param {
    Number(f64),
    /// The value of a variable of the mod, by its name.
    Variable(String),
    /// Seconds of the game's clock, scaled.
    Time(f64),
    /// A side of the picture the draw renders into, in pixels.
    Screen(xxmi_logic::symbolic::Side),
    /// What the mod's `[Present]` moves from frame to frame, but a rate from 0, which is [`Param::Time`].
    Moving(Moving),
    Unknown,
}

impl From<Moving> for Param {
    fn from(moving: Moving) -> Param {
        match moving {
            Moving::Clock { scale, plus: 0.0 } => Param::Time(scale),
            moving => Param::Moving(moving),
        }
    }
}

/// A pass of the mod's own that composes textures its draws and its other passes read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Composed {
    /// Its section, as its ini spells it.
    pub section: String,
    /// The file of its vertex stage, from the ini's folder.
    pub vertex: String,
    /// The file of its pixel stage, from the ini's folder.
    pub pixel: String,
    /// Each texture it draws into, by its render target's number, from 0 and with no gap.
    pub into: Vec<(u32, Made)>,
    /// What its one draw draws.
    pub drawn: Drawn,
    /// Where some run of it was the last to draw.
    pub when: Condition,
    /// Each register of its two stages the ini binds when it last drew, by the name the ini gives it, and what it holds.
    pub inputs: Vec<(String, Rows<Input>)>,
    /// Each ini parameter set when it last drew, and what it holds.
    pub params: Vec<(String, Rows<Param>)>,
    /// Each register and parameter the ini sets when it draws that a description cannot state, and why.
    pub left: Vec<(String, Left)>,
}

/// A texture a pass composes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Made {
    /// Its name, its section's as its ini spells it, with `-` where that would read as a file's.
    pub name: String,
    /// `[width, height]`, as its section states them.
    pub size: [u32; 2],
    /// Its DXGI format.
    pub format: u32,
}

/// A pass of the mod's own that draws its files into a texture, read as a render.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Render {
    /// Its section, as its ini spells it.
    pub section: String,
    /// The file of its vertex stage, from the ini's folder.
    pub vertex: String,
    /// The file of its pixel stage, from the ini's folder.
    pub pixel: String,
    /// The texture it draws into, a resource lowercased.
    pub target: String,
    /// `[width, height]` of the target, as its section states them.
    pub size: [u32; 2],
    /// Whether the target stores sRGB.
    pub srgb: bool,
    /// What its one draw draws.
    pub drawn: Drawn,
    /// The file of the mod it is drawn in place of.
    pub replaces: String,
    /// Where the ini runs it.
    pub when: Condition,
    /// Each register of its two stages the ini binds when it draws, by the name the ini gives it, and what it holds.
    pub inputs: Vec<(String, Rows<Input>)>,
    /// Each ini parameter set when it draws, and what it holds.
    pub params: Vec<(String, Rows<Param>)>,
    /// Each register and parameter the ini sets when it draws that a description cannot state, and why.
    pub left: Vec<(String, Left)>,
}

/// Why a pass of the mod's own is not read as a render.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Refused {
    /// Another section of the mod writes its target too.
    Shared(String),
    /// Its target is no section of its ini.
    Undeclared(String),
    /// Its target's format is none the loader names, as its section spells it; empty where it states none.
    Format(String),
    /// Its target's width or height is no number from 1 to 16384, as its section spells it.
    Size(String),
    /// It binds a vertex buffer.
    VertexBuffer,
    /// It writes beside its target, by this line.
    Writes(String),
    /// It binds no target of this number below one it binds.
    Gap(u32),
    /// It draws this many times rather than once.
    Draws(usize),
    /// Its one draw is this line rather than a `draw` of a vertex count.
    DrawnBy(String),
    /// It draws in this topology rather than a triangle list or strip.
    Topology(String),
    /// It draws this many instances rather than one.
    Instances(u32),
    /// No way of the mod reaches it.
    Unreached,
    /// It runs this stage beside its vertex and pixel ones.
    Stage(String),
    /// It names no vertex or no pixel shader of its own.
    Stages,
    /// It blends over what its target held, by this line.
    Blends(String),
    /// It writes only these colour channels of its target, red the low bit.
    Masked(u8),
    /// It states this line, which a material cannot state.
    States(String),
    /// The registers its target is bound to hold no one file of the mod at the draws wearing it.
    Replaces,
    /// A draw wears its target where it does not run, drawing what it drew before.
    Stale,
    /// A draw of the mod not reaching it wears the file it replaces where it runs.
    Worn(String),
}

/// A draw of the mod's own with no buffer of its own: what `draw = N, S` or `drawinstanced = N, I, S, T` and `topology`
/// say. Where it starts is left out, as no buffer is read from there and D3D counts a shader's vertices and instances from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drawn {
    /// The vertices its shader places each instance.
    pub vertices: u32,
    pub instances: u32,
    /// Whether it draws them as a strip rather than a list.
    pub strip: bool,
}

/// Why a register or a parameter the ini sets is left out of a render's statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Left {
    /// The loader model cannot read what it holds at some way to the pass.
    Unread,
    /// It holds what the game bound, which a render made off the game never has.
    Game,
    /// It holds what a compute pass of the mod writes.
    Computed,
    /// It holds a texture another pass of the mod draws into.
    Picture,
    /// It holds a buffer, which a render binds none of.
    Buffer,
    /// Two ways to the pass meet at a state with different values.
    Differs,
    /// It holds a resource of the framework the mod is written for.
    Library,
    /// It is an ini parameter the mod sets, but not on every way to the pass, where it holds its last value.
    Unset,
}

/// A target of the mod's own a pass draws into in place of the game's, cleared at each use: the name a description
/// reads it by, its section's as the ini spells it, past its kind's prefix; whether a depth of the mod's own is bound beside it at `od`; its
/// colour's clear and that depth's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Target {
    pub name: String,
    pub depth: bool,
    pub colour: [f32; 4],
    pub cleared: f32,
}
