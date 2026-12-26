// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading WWMI / 3DMigoto mod inis. Nothing here writes one.
//!
//! Its own crate because it is about a *file format*, not about a library of
//! mods: nothing here opens a file, makes a request, or knows that a mod
//! manager exists. What a mod says of itself, which a scan reads, is
//! `xxmi-identity`'s.
//!
//! [`draw`] reads what to *draw* and out of which buffers, which nothing
//! wants until somebody opens a preview and which no scan should pay for.
//!
//! [`eval`] runs the ini instead of reading patterns off it: what a draw needs
//! is whatever the program does, frame after frame, until it comes to rest.
//!
//! Key names and binding behavior for a host that handles a press.
//!
//! ```
//! use xxmi_ini::key::{fired, fires, in_ini, of_ini, read, Fit, Key};
//! let press: Key = read("Ctrl+F6").unwrap();
//! assert_eq!(of_ini(&in_ini(&press)), Some(press));
//! let hit = Fit { forward: fires("CTRL VK_F6", press), ..Fit::default() };
//! assert_eq!(fired(hit), Some(false));
//! ```

pub mod draw;
mod skeleton;

#[cfg(test)]
mod fixture;

#[cfg(test)]
mod running_tests;

pub use draw::dressed::drawn;
pub use draw::{draw_line_numbers, draws, draws_of, draws_together_named, draws_with, read_together_beside, read_together_named, shape, Together, Weighs, Compare, Condition, DrawCall, DrawSource, Draws, Removal, Fade, Term, Role};
pub use xxmi_eval as eval;
pub use xxmi_kinds as kinds;
pub use xxmi_settle as settle;
pub use xxmi_eval::ToggleKind;
pub use xxmi_logic::Union;
pub use xxmi_logic::{first_holding, first_holding_numbered, Cube, Diagram, Reach, Rows, Values};
pub use xxmi_press::key;
