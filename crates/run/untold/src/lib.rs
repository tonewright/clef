// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the run of one ini cannot say of the lists of others it runs.
//!
//! The run of an ini runs its own overrides and no other's, so a variable or a resource another ini's override writes
//! holds a value the run does not know, until it writes one itself. A draw it passed by is never drawn there only where
//! every test on the way was of what it did know: [`Unsure`] finds the lines that read what it may not, before any run,
//! and [`Untold`] follows a run past them.

mod told;
mod unsure;

pub use told::Untold;
pub use unsure::Unsure;

#[cfg(test)]
mod tests;
