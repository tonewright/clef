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

pub use conditions::{both_sides, conditions, whole, Away, Binding, Computed, Conditions, Merged, Palette, Param, Remapped, Run, Shader, Spelled, Swap, Taken};
