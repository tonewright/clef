// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an ini's expressions come to over a mod's variables: the expressions, the values that depend on the variables,
//! and where a statement runs. The conditions and diagrams it is all worked out in are [`tacet`]'s, named here too.
//!
//! Nothing here reads an ini: `xxmi-eval` lowers a program to [`expr`] and runs it through [`symbolic`].

/// The most steps one operation on diagrams takes before what it works out is given up: many times what a real mod's take.
pub const STEPS: usize = 1 << 20;

pub mod beside;
pub mod expr;
pub mod flags;
pub mod forks;
pub mod path;
mod spent;
mod splits;
pub mod symbolic;

pub use spent::{Spent, STATEMENTS};
pub use splits::Splits;
pub use tacet::{first_holding, first_holding_numbered, give_up, limited, Compare, Condition, Cube, Diagram, Reach, Rows, Term, Together, Union, Unions, Values};
