// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What reading a mod's inis asks of the world outside them. An answer rests on the inis and on the replies to these
//! questions and nothing else, so whoever keeps one keeps them beside it: [`Asking`] writes down each as it is asked.

mod asking;
mod told;

use serde::{Deserialize, Serialize};
use xxmi_facts::{Bound, Range, Texture};
use xxmi_host::Weighs;
use xxmi_rest::{Holds, Stream};

pub use asking::{Asked, Asking};
pub use told::{Replying, Silent};

/// The world outside a mod's inis: the game, and the mod's other files.
///
/// The same question is given the same reply for as long as a mod is read, whatever was asked before it, and is asked
/// from any thread.
pub trait World: Sync {
    /// The reply to `question`: [`Reply::Unknown`], or one of another kind than it asks, where nothing is known.
    fn reply(&self, question: &Question) -> Reply;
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
    /// Whether the texture the game names by this hash is the one bound at a register: a [`Reply::Is`].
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

/// What a [`World`] replies.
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

impl Buffer {
    /// The buffer the kept section `name` of `document` declares; none where it names no file.
    pub fn declared_by(document: &xxmi_syntax::Document, name: &str) -> Option<Self> {
        xxmi_syntax::Resource::named(document, name).map(|resource| Self::of(&resource)).filter(|buffer| !buffer.file.is_empty())
    }

    /// The buffer the section at `section` declares, whatever it leaves out empty.
    pub fn declared(document: &xxmi_syntax::Document, section: u32) -> Self {
        Self::of(&xxmi_syntax::Resource::declared(document, section))
    }

    fn of(resource: &xxmi_syntax::Resource) -> Self {
        Buffer { file: resource.file.clone().unwrap_or_default(), format: resource.format.clone().unwrap_or_default(), stride: resource.stride(), kind: resource.kind.clone().unwrap_or_default() }
    }
}
