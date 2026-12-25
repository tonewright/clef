// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a stream a mod's own passes write holds at rest, by what a row proves each pass writes: an input whole, or the
//! vertices it lays from a table over what the run before it left.

use serde::{Deserialize, Serialize};

mod chain;
mod lay;

pub use chain::{Passes, Stream, Way, Writer};
pub use lay::{lay, listed, Places, Positions, POSITION};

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
