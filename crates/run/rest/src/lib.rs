// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a stream a mod's own passes write holds at rest, by what a row proves each pass writes: an input whole, or the
//! vertices it lays from a table over what the run before it left.

mod chain;
mod lay;

pub use chain::{Passes, Stream, Way, Writer};
pub use lay::{lay, listed, Places, Positions, POSITION};
pub use xxmi_answer::asked::{Holds, Layer};
