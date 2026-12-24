// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! An ini read as the program the loader runs: its sections lowered to statements over numbered slots, its `[Key*]`
//! sections, the `filter_index` tags its sections declare and what they read against the textures the game binds, and
//! the roles its bindings name. Handed text, it opens nothing and asks nothing of a host: `xxmi-eval` runs what it
//! reads.

mod alike;
mod atoms;
mod carried;
mod checked;
mod composed;
mod constant_buffer;
mod decided;
pub mod derived;
mod fed;
mod geometry;
mod filters;
mod follows;
mod gated;
mod identities;
mod instance;
mod latched;
mod layout;
mod link;
mod look_reads;
mod looks;
mod matched;
mod names;
mod passes;
mod permuted;
mod pictures;
mod placed;
mod pools;
mod program;
mod pulses;
mod rendered;
mod role;
mod same;
mod seen;
mod shown;
mod tested;
mod tree;
mod writes;

use xxmi_logic::expr;

/// How many `run`s deep a command list is followed; one deeper runs nothing.
pub const DEPTH: usize = 16;

pub use checked::Checks;
pub use xxmi_cycle::{cycle, entries, entry_at, step, stood, Step, Stepping};
pub use link::{declared, lines_of, reaching, shared_binding, shared_variable, Reach};
pub use atoms::{resolved, Range};
pub use filters::{hash_tags, set_of, Filters, Unmatched};
pub use seen::{shifted, whole, Seen};
pub use looks::{Bound, Looks};
pub use names::{identity, is_identity, is_local, is_parameter, parameter_of};
pub use passes::{dispatches, Cleared, Handed, Pass, Target};
pub use writes::{Runs, Writes};
pub use pictures::{across, holds_itself, picture_of, pictured, reset_on_entry, PictureCells, PictureFilter, DEFAULT_CONFIDENCE};
pub use decided::written;
pub use composed::Composed;
pub use rendered::{wearing, Rendered};
pub use identities::held_of;
pub use same::{same_of, Side};
pub use xxmi_syntax::{Resource, Rows, Texture};
pub use program::{numbered, Index, Key, LayoutChange, LayoutOverride, Program, Section, Source, Stmt, ToggleKind};
pub use role::{applied, declared_role, declared_role_of, Applied, Declared, Role};
pub use tree::{presence, read_document};

#[cfg(test)]
mod binds_tests;
#[cfg(test)]
mod checked_tests;
#[cfg(test)]
mod gated_tests;
#[cfg(test)]
mod pulses_tests;
#[cfg(test)]
mod instance_tests;
#[cfg(test)]
mod keys_tests;
#[cfg(test)]
mod permuted_tests;
#[cfg(test)]
mod pictures_tests;
#[cfg(test)]
mod pools_tests;
#[cfg(test)]
mod program_tests;
#[cfg(test)]
mod composed_tests;
#[cfg(test)]
mod rendered_tests;
#[cfg(test)]
mod shown_tests;
