// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A mod's `[Key*]` sections as the loader keeps them: which of its inis' variables are one, the order a
//! press runs its sections in, how a cycle steps, and what each writes.

mod classes;
pub mod key;
mod loaded;
mod order;
mod shape;
mod written;

pub use classes::{apart, class_path, rerooted, Classes};
pub use key::{fired, fires, Fit};
pub use loaded::{clicked, pressed, Loaded};
pub use order::order;
pub use written::{only_steps, read, writes_less, written, Written};

/// One ini of a mod, as the loader loads it.
#[derive(Clone, Copy)]
pub struct Ini<'a> {
    /// Its path as the loader names it, `Mods\<folder>\<file>.ini`: its namespace where it declares none.
    pub loaded: &'a str,
    /// Its path under the mod, which spells a variable of its own apart from another ini's.
    pub path: &'a str,
    pub program: &'a xxmi_program::Program,
}
