// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the game binds in the parts an ini is read in, as a condition tests it: how a condition names it ([`atoms`]), a
//! table of the parts ([`Seen`]), and the questions a run asks with the replies it reads ([`Foreseen`], [`Facts`]).

pub mod atoms;
mod facts;
mod looks;
mod placed;
mod scoped;
mod seen;

pub use atoms::{resolved, Range};
pub use facts::{Facts, Foreseen, Replies, Texture};
pub use looks::{Bound, Looks};
pub use scoped::{admits, range};
pub use seen::{shifted, whole, Seen};
