// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the lines of a section hand a list a library ships: the values they leave its variables at ([`Handed`]), and the
//! numbers each run of the list passes its shaders with a sheet ([`Effects`]).

mod effects;
mod handed;

pub use effects::{sheet, Effects};
pub use handed::Handed;
