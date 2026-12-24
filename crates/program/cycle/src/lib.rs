// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A `[Key*]` cycle list as the loader reads its positions and steps through them.

mod list;
mod step;

pub use list::{cycle, entries, entry_at};
pub use step::{step, stood, Step, Stepping};
