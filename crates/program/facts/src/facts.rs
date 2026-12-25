// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the game binds in the parts an ini is read in, as its run reads it: a table of the parts, or the replies to the
//! questions its programs ask, all of them asked before it runs.

use serde::{Deserialize, Serialize};

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::atoms::{Held, Range};
use super::looks::Bound;
use super::seen::{Seen, EMPTY};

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
    pub const NONE: u32 = EMPTY;
}

/// The questions programs read together ask of what the game binds in their parts.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Foreseen {
    /// Each pixel texture register a test reads, in each part it is read in.
    pub textures: BTreeSet<(Range, u32)>,
    /// Each pixel texture register a line binds, where only whether the game binds one there is read.
    pub binds: BTreeSet<(Range, u32)>,
    /// Each pixel constant buffer register a test reads the size of.
    pub buffers: BTreeSet<(Range, u32)>,
    /// Each render target a test reads.
    pub targets: BTreeSet<(Range, u32)>,
    /// Each texture tagged by its hash, at each register its tag is read at.
    pub tagged: BTreeSet<(Range, u32, u64)>,
    /// Each register a test reads what a look binds at, and those a format is read at.
    pub looks: BTreeSet<(Range, u32)>,
    /// Each picture, by its dHash, a test reads each look's distance from.
    pub pictures: BTreeSet<(Range, u32, u64)>,
}

/// The replies to a [`Foreseen`]'s questions; one left out is a question nothing answered.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Replies {
    pub textures: BTreeMap<(Range, u32), Texture>,
    pub binds: BTreeSet<(Range, u32)>,
    pub buffers: BTreeMap<(Range, u32), u32>,
    pub targets: BTreeMap<(Range, u32), u32>,
    pub tagged: BTreeMap<(Range, u32, u64), bool>,
    /// The variable whose values are the character's looks, and those values.
    pub looks: Option<(String, Vec<f64>)>,
    pub bound: BTreeMap<(Range, u32), Vec<Option<Bound>>>,
    pub pictures: BTreeMap<(Range, u32, u64), Vec<Option<u32>>>,
}

/// What the game binds in an ini's parts.
#[derive(Debug, Clone, PartialEq)]
pub enum Facts {
    /// A table of the parts, read as the run comes to each.
    Told(Seen),
    /// The replies to the questions `foreseen` for the inis it is read with.
    Replied { foreseen: Arc<Foreseen>, replies: Arc<Replies> },
}

impl Default for Facts {
    fn default() -> Self {
        Facts::Told(Seen::default())
    }
}

impl From<Seen> for Facts {
    fn from(seen: Seen) -> Self {
        Facts::Told(seen)
    }
}

macro_rules! read {
    ($foreseen:expr, $set:ident, $question:expr) => {
        debug_assert!($foreseen.$set.contains(&$question), "{:?} was not foreseen of {}", $question, stringify!($set))
    };
}

impl Facts {
    /// What the parts `part` matches hold at the pixel texture register `register`.
    pub fn texture(&self, part: Range, register: u32) -> Texture {
        match self {
            Facts::Told(seen) => seen.texture(part, register),
            Facts::Replied { foreseen, replies } => {
                read!(foreseen, textures, (part, register));
                replies.textures.get(&(part, register)).copied().unwrap_or_default()
            }
        }
    }

    /// Whether the game binds a texture at `register` in any of the parts `part` matches.
    pub fn binds(&self, part: Range, register: u32) -> bool {
        match self {
            Facts::Told(seen) => seen.texture(part, register).binds,
            Facts::Replied { foreseen, .. } if foreseen.textures.contains(&(part, register)) => self.texture(part, register).binds,
            Facts::Replied { foreseen, replies } => {
                read!(foreseen, binds, (part, register));
                replies.binds.contains(&(part, register))
            }
        }
    }

    /// What a test tells the texture or the buffer at `register` by: its format, or its bytes.
    pub fn measure(&self, held: Held, part: Range, register: u32) -> Option<u32> {
        match (held, self) {
            (Held::Texture, _) => self.texture(part, register).format,
            (Held::Buffer, Facts::Told(seen)) => seen.size(part, register),
            (Held::Buffer, Facts::Replied { foreseen, replies }) => {
                read!(foreseen, buffers, (part, register));
                replies.buffers.get(&(part, register)).copied()
            }
        }
    }

    /// The format the parts draw into the render target `register`.
    pub fn target(&self, part: Range, register: u32) -> Option<u32> {
        match self {
            Facts::Told(seen) => seen.target(part, register),
            Facts::Replied { foreseen, replies } => {
                read!(foreseen, targets, (part, register));
                replies.targets.get(&(part, register)).copied()
            }
        }
    }

    /// Whether the texture `hash` is the one bound at `register`; none where nothing tells.
    pub fn placed(&self, hash: Option<u64>, part: Range, register: u32) -> Option<bool> {
        match self {
            Facts::Told(seen) => seen.tagged(part, register, hash?),
            Facts::Replied { foreseen, replies } => {
                read!(foreseen, tagged, (part, register, hash?));
                replies.tagged.get(&(part, register, hash?)).copied()
            }
        }
    }

    /// The variable whose values are the looks the game draws the parts in, and those values; none where no look is told.
    pub fn looks(&self) -> Option<(&str, &[f64])> {
        match self {
            Facts::Told(seen) => seen.looks().told(),
            Facts::Replied { replies, .. } => replies.looks.as_ref().map(|(variable, values)| (variable.as_str(), values.as_slice())),
        }
    }

    /// What each look binds at `register`.
    pub fn look_binds(&self, part: Range, register: u32) -> Option<&[Option<Bound>]> {
        match self {
            Facts::Told(seen) => seen.looks().bound(part, register),
            Facts::Replied { foreseen, replies } => {
                read!(foreseen, looks, (part, register));
                replies.bound.get(&(part, register)).map(Vec::as_slice)
            }
        }
    }

    /// How far each look's picture at `register` lies from `dhash`.
    pub fn distances(&self, part: Range, register: u32, dhash: u64) -> Option<Vec<Option<u32>>> {
        match self {
            Facts::Told(seen) => seen.looks().distances(part, register, dhash),
            Facts::Replied { foreseen, replies } => {
                read!(foreseen, pictures, (part, register, dhash));
                replies.pictures.get(&(part, register, dhash)).cloned()
            }
        }
    }
}
