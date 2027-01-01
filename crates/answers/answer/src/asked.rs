// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What reading a mod's inis asks of the world outside them, and what it is told: an answer rests on the inis and these alone.

use serde::{Deserialize, Serialize};

use crate::resource::Resource;

/// What the parts a range matches hold at a pixel texture register.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Texture {
    /// Whether the game binds one there in any of them.
    pub binds: bool,
    /// Whether one of them holds the frame's there or before, so the register may be numbered past the one an ini names.
    pub shifted: bool,
    /// The DXGI format of the view every one of them binds there, [`Texture::NONE`] where none binds any.
    pub format: Option<u32>,
}

impl Texture {
    /// The format of a register nothing is bound at.
    pub const NONE: u32 = u32::MAX;
}

/// A texture a look binds at a register.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Bound {
    /// One nothing is known of, in a look that may bind another than the usual one's.
    Any,
    /// Its view's DXGI format, sRGB or not, where its files name one, else the usual look's; and its largest level's
    /// size.
    Is { format: Option<u32>, width: u32, height: u32 },
}

impl Bound {
    /// Its view's format, where known.
    pub fn format(self) -> Option<u32> {
        self.read(Measured::Format)
    }

    /// Whether a test of its format may read otherwise than `format`.
    pub fn reads_apart(self, format: u32) -> bool {
        self == Bound::Any || self.format().is_some_and(|own| own != format)
    }

    /// What `measured` reads of it, where known.
    pub fn read(self, measured: Measured) -> Option<u32> {
        match (self, measured) {
            (Bound::Any, _) => None,
            (Bound::Is { format, .. }, Measured::Format) => format,
            (Bound::Is { width, .. }, Measured::Width) => Some(width),
            (Bound::Is { height, .. }, Measured::Height) => Some(height),
        }
    }
}

/// The first index and count of the part a section matches, each where it names one.
pub type Range = (Option<u32>, Option<u32>);

/// What a test of a look's texture reads of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measured {
    Format,
    Width,
    Height,
}

/// The ini params that weigh a pass's keys: key 0's by its lane of `t120`, as `index * 4 + lane`, the next key's `step`
/// lanes on; `within` where only the section naming the pass's shader states them, so another's are another pass's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Weighs {
    pub first: u32,
    pub step: u32,
    pub within: bool,
}

impl Weighs {
    /// The lane that weighs `key`.
    pub fn lane(self, key: u32) -> u32 {
        self.first.saturating_add(key.saturating_mul(self.step))
    }

    /// The key the ini param's lane `param` weighs, where it weighs one.
    pub fn key(self, param: u32) -> Option<u32> {
        let past = param.checked_sub(self.first)?;
        match self.step {
            0 => (past == 0).then_some(0),
            step => past.is_multiple_of(step).then(|| past / step),
        }
    }
}

/// What a row says an output holds at rest, by the registers an ini names.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Holds {
    /// The input at a register whole; at the output's own, what it held before the pass.
    Whole(String),
    /// The vertices each of these lays, in order, over what it held before the pass.
    Laid(Vec<Layer>),
}

/// The vertices a pass lays from the table at a register.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub table: String,
    pub places: Places,
}

/// Which vertices a pass lays from a table, and where the table holds each one's position.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Places {
    /// `rows` rows of `step` float4 texels from texel `first`, a row's position in its first texel. The texel's `w` is
    /// its vertex; where `ids` is given it is how many vertices the position is of, their numbers four a texel from the
    /// row's texel `ids` on.
    Rows { first: u32, rows: u32, step: u32, ids: Option<u32> },
    /// Ranges of vertices, `[first, count]` each, at the positions a table of one a vertex holds for them.
    Spans(Vec<[u32; 2]>),
}

/// A stream as its passes leave it: a file whole, `None` one no pass filled whole, and what each pass laid over it from a
/// table, in order.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Stream<B> {
    pub whole: Option<B>,
    pub laid: Vec<(Places, B)>,
}

/// One thing the inis cannot say. A part is the range of indices a section matches, open where it names no first index or
/// no count; an ini is named by its path as the loader names it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Question {
    /// What a part holds at a pixel texture register: a [`Reply::Texture`].
    Texture { part: Range, register: u32 },
    /// Whether a part binds a texture of the game's at a register: a [`Reply::Is`].
    Binds { part: Range, register: u32 },
    /// The bytes of the buffer a part's colour pass is bound at a pixel constant buffer register: a [`Reply::Number`].
    Bytes { part: Range, register: u32 },
    /// The DXGI format a part's colour pass draws into a render target, 0 for none: a [`Reply::Number`].
    Target { part: Range, register: u32 },
    /// Whether the texture the game names by this hash is the one bound at a register: a [`Reply::Is`]. Where it is, it is
    /// at no other register of the part.
    Tagged { part: Range, register: u32, hash: u64 },
    /// The looks the game draws the character in: a [`Reply::Looks`].
    Looks,
    /// What each look binds at a register: a [`Reply::Bound`].
    LookBinds { part: Range, register: u32 },
    /// How many bits each look's picture at a register lies from this dHash: a [`Reply::Distances`].
    Distances { part: Range, register: u32, dhash: u64 },
    /// What an output of a shader an ini names holds at rest: a [`Reply::Holds`].
    Holds { ini: String, shader: String, output: String },
    /// Which ini parameter weighs which key of a shader an ini names: a [`Reply::Weighs`].
    Weighs { ini: String, shader: String },
    /// What is lost by reading what a shader an ini names builds at a map as the skeleton's own bones in order, where it
    /// builds nothing else there: a [`Reply::Loses`].
    Loses { ini: String, shader: String, map: u32 },
    /// The buffer a draw reads a laid stream from: a [`Reply::Buffer`], its file as the ini would name it.
    Laid { ini: String, laying: Box<Laying> },
}

/// What a `World` replies.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Reply {
    /// Nothing is known of it.
    Unknown,
    Is(bool),
    Number(u32),
    Texture(Texture),
    /// The variable whose values are the looks, and those values.
    Looks(String, Vec<f64>),
    /// By look, what each binds; none for one that is not told.
    Bound(Vec<Option<Bound>>),
    /// By look, how far its picture lies; none for one with no picture there.
    Distances(Vec<Option<u32>>),
    Holds(Holds),
    Weighs(Weighs),
    Loses(String),
    Buffer(Buffer),
}

/// A stream passes lay from their tables, asked for one draw.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Laying {
    pub stream: Stream<Buffer>,
    /// The format and stride the draw binds it as.
    pub shape: Buffer,
    /// The ini's own buffers of that shape, which the draw reads instead where its vertices are theirs.
    pub whole: Vec<Buffer>,
    pub index: Buffer,
    /// The first index, how many at most and the base vertex the draw draws.
    pub drawn: (u32, u32, i32),
}

/// One `[Resource*Buffer]` section.
#[derive(Debug, Default, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Buffer {
    /// As written, relative to the ini's own folder. Forward slashes, usually.
    pub file: String,
    /// The DXGI name, verbatim.
    pub format: String,
    /// Zero when the section declared none, which real inis do.
    pub stride: u32,
    /// The `type` it declares, verbatim; empty where it declares none.
    pub kind: String,
}

impl From<&Resource> for Buffer {
    fn from(resource: &Resource) -> Self {
        Buffer { file: resource.file.clone().unwrap_or_default(), format: resource.format.clone().unwrap_or_default(), stride: resource.stride(), kind: resource.kind.clone().unwrap_or_default() }
    }
}
