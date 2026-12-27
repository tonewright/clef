// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading WWMI / 3DMigoto mod inis. Nothing here writes one.
//!
//! Its own crate because it is about a *file format*, not about a library of
//! mods: nothing here opens a file, makes a request, or knows that a mod
//! manager exists. Libretto reads identity separately for a scan.
//!
//! [`draws`] reads what to *draw* and out of which buffers, which nothing
//! wants until somebody opens a preview and which no scan should pay for.

mod draw;
pub use draw::{claims, programs_named, ranges};
#[cfg(test)]
mod skeleton_tests;

#[cfg(test)]
mod fixture;

#[cfg(test)]
mod running_tests;

pub use draw::dressed::drawn;
pub use draw::{draws, draws_of, draws_together_named, draws_with, read_together_beside, read_together_named, shape, Together};

#[cfg(test)]
use draw::{Condition, DrawCall, Draws, Fade};
