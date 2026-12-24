// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A mod's `[Key*]` sections as the loader keeps them: which of its inis' variables are one, the order a
//! press runs its sections in, and how a cycle steps.

mod classes;
mod loaded;
mod order;
mod shape;

pub use classes::{apart, class_path, rerooted, Classes};
pub use loaded::{clicked, pressed, Loaded};
pub use order::order;

/// One ini of a mod, as the loader loads it.
pub struct Ini<'a> {
    /// Its path as the loader names it, `Mods\<folder>\<file>.ini`: its namespace where it declares none.
    pub loaded: &'a str,
    /// Its path under the mod, which spells a variable of its own apart from another ini's.
    pub path: &'a str,
    pub program: &'a xxmi_eval::Program,
}
