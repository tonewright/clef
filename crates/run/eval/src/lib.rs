// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an ini does when the loader runs it, answered by running it:
//! `[Constants]` once, then every override the game draws and `[Present]`, frame
//! after frame until nothing it holds changes. [`conditions`] runs it once over
//! every value of the mod's inputs and says what each line ran under, which is
//! where `xxmi-ini`'s `draws` takes a draw's condition from, over the [`Inputs`]
//! `xxmi-kinds` reads from what writes each variable; `xxmi-settle` runs it at one
//! set of values, reading the [`Program`] this crate lowers.
//!
//! Handed text, opening nothing. What the loader and the game supply — a mod id,
//! a resource that exists, the time — comes from a [`Host`]; what somebody chose
//! is pinned, and the program cannot write over it.

mod conditions;
pub mod load_set;

use xxmi_logic::{expr, symbolic};
use xxmi_program::{applied, Applied};

pub use conditions::{both_sides, rows, conditions, cursor_axis, whole, Button, Clicks, Conditions, Holds, Icon, Inputs, Menu, Press, Row, Stands};
pub use xxmi_program::{cycle, entries, entry_at, step, stood, Step, Stepping};
pub use xxmi_program::{is_local, is_parameter, parameter_of};
pub use xxmi_program::written;
pub use xxmi_program::{across, picture_of, reset_on_entry, PictureCells, PictureFilter};
pub use xxmi_syntax::is_resource;
pub use conditions::{Away, Binding, Computed, Merged, Palette, Param, Piece, Remapped, Run, Shader, Spelled, Swap, Taken};

pub use expr::Value;
pub use xxmi_host::filters::{self, entry_sets_in, filters};
pub use xxmi_program::{hash_tags, identity, is_identity, set_of, shifted, Bound, Checks, Filters, Range, Seen, Unmatched};
pub use xxmi_program::{declared, lines_of, reaching, shared_binding, shared_variable, Reach};
pub use xxmi_host::{order, Host, Scene, Weighs};
pub use xxmi_framework_table::{pass_named, Composite, Does, Forward, Framework, Importer, Known, Library, List, Merger, Pass, Remapper, Slot, Writes};
pub use xxmi_program::{numbered, Index, Key, LayoutChange, LayoutOverride, Program, Section, Source, Stmt, ToggleKind};
pub use xxmi_program::{declared_role, declared_role_of, Declared, Role};
pub use xxmi_program::{derived, read_document};
pub use xxmi_program::{wearing, Composed, Rendered};

/// Frames run before a program that is still changing is called unsettled, and run once more where only parameters
/// still change, those read as unknown.
///
/// A countdown the exporters write — `$active1 = 8`, less one a frame — needs nine.
pub const FRAMES: usize = 32;

pub use xxmi_program::DEPTH;

/// The longest cycle of frames a program at rest may repeat.
pub const CYCLE: usize = 4;

pub use xxmi_bound::{game_slot, is_game, standing, unbound, NULL};

#[cfg(any(test, feature = "fixture"))]
pub mod fixture;
