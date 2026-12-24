// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The frameworks XXMI mods are loaded by, and the libraries mods run beside them, each a table of what no mod's ini
//! can state of it: the names its own inis declare, what its compute passes read at their
//! registers, what its libraries bind. Nothing here runs an ini; the loader's rules are `xxmi-eval`'s.
//!
//! A framework is one `static`, and a game says which one its mods are written for. A library is shared by every
//! framework whose mods run it.

mod build;
mod help;
mod manager;
mod rabbitfx;
pub mod roles;
mod single_layer;
mod slotfix;
mod wwmi;
mod zzmi;

pub use wwmi::WWMI;
pub use zzmi::ZZMI;

/// Each framework by the word a game's table names it by.
pub static NAMED: [(&str, &xxmi_framework_table::Framework); 2] = [("wwmi", &WWMI), ("zzmi", &ZZMI)];

/// The framework a game's table names `word`.
pub fn named(word: &str) -> Option<&'static xxmi_framework_table::Framework> {
    NAMED.iter().find(|(named, _)| *named == word).map(|(_, framework)| *framework)
}
