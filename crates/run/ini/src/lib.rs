// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading WWMI / 3DMigoto mod inis. Nothing here writes one.
//!
//! Its own crate because it is about a *file format*, not about a library of
//! mods: nothing here opens a file, makes a request, or knows that a mod
//! manager exists. Libretto reads identity separately for a scan.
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
#[cfg(test)]
mod skeleton_tests;

#[cfg(test)]
mod fixture;

#[cfg(test)]
mod running_tests;

pub use draw::dressed::drawn;
pub use draw::{draw_line_numbers, draws, draws_of, draws_together_named, draws_with, read_together_beside, read_together_named, shape, Together, Weighs, Compare, Condition, DrawCall, DrawSource, Draws, Removal, Fade, Term, Role};

/// The program an ini is, the scene it is run in and what its menu says, for a host that reads those itself.
pub mod eval {
    #[cfg(feature = "fixture")]
    pub use xxmi_framework_table::fixture;
    pub use xxmi_cycle::{entry_at, step, stood, Stepping};
    pub use xxmi_eval::Taken;
    pub use xxmi_facts::{shifted, whole, Bound, Seen};
    pub use xxmi_framework_table::Framework;
    pub use xxmi_host::{Host, Scene};
    pub use xxmi_logic::expr::Value;
    pub use xxmi_menu::{icons, rows, Button, Icon, Menu, Press};
    pub use xxmi_program::{derived, hash_tags, is_parameter, numbered, Key, LayoutChange, LayoutOverride, PictureFilter, Program, Unmatched};
}
pub use xxmi_kinds as kinds;
pub use xxmi_settle as settle;
pub use xxmi_program::ToggleKind;
pub use xxmi_logic::Union;
pub use xxmi_logic::{first_holding, first_holding_numbered, Cube, Diagram, Reach, Rows, Values};
pub use xxmi_press::key;
