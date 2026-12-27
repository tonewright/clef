// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! An ini read as the program the loader runs: its sections lowered to statements over numbered slots, its `[Key*]`
//! sections, the `filter_index` tags its sections declare and what they read against the textures the game binds, and
//! the roles its bindings name. Handed text, it opens nothing and asks nothing of a host: `xxmi-eval` runs what it
//! reads.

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
mod replied;
mod role;
mod same;
mod shown;
mod spread;
mod tested;
mod tree;
mod writes;

/// How many `run`s deep a command list is followed; one deeper runs nothing.
pub const DEPTH: usize = 16;

/// Frames run before what still changes in a program is given up, and run again with that unknown.
///
/// A countdown the exporters write — `$active1 = 8`, less one a frame — needs nine.
pub const FRAMES: usize = 32;

/// The longest cycle of frames a program at rest may repeat.
pub const CYCLE: usize = 4;

/// The levels an expression, the arms of a section or a run through them may nest before the mod is given up: many times
/// what a real mod's do.
pub const NESTED: usize = 512;

pub use checked::Checks;
pub use xxmi_cycle::{cycle, entries, entry_at, step, stood, Step, Stepping};
pub use link::{declared, lines_of, reaching, shared_binding, shared_variable, Reach};
pub use filters::{hash_tags, set_of, Filters, Unmatched};
pub use placed::foreseen;
pub use xxmi_facts::{resolved, shifted, whole, Bound, Facts, Foreseen, Looks, Range, Replies, Seen};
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
pub use layout::{LayoutChange, LayoutOverride};
pub use xxmi_answer::stated::declared_among;
pub use program::{numbered, Index, Key, Lowered, Program, Section, Source, Stmt, ToggleKind};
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
