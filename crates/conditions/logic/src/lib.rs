// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Conditions over a mod's variables: the [`Condition`] a draw hangs under, the
//! [`Diagram`] it and any function of them is held as, the values that depend on
//! them, and the expressions those values are worked out from.
//!
//! Its own crate because it is algebra, not a file format: nothing here reads an
//! ini. `xxmi-eval` lowers a program to [`expr`] and runs it through [`symbolic`].

mod condition;
pub mod diagram;
pub mod expr;
pub mod flags;
pub mod forks;
pub mod path;
mod reach;
mod rows;
pub mod symbolic;

pub use condition::{Compare, Condition, Term};
pub use diagram::{Together, Cube, Diagram, Values};
pub use reach::Reach;
pub use rows::{first_holding, first_holding_numbered, Rows};
