// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The states some variables reach: each held to its values, every other free.

use fx_hash::FxMap;

use crate::{Diagram, Values};

/// Each variable held to its values, by name as given: a question of a diagram is answered over these states alone.
#[derive(Debug, Default, Clone)]
pub struct Reach(FxMap<String, Values>);

impl Reach {
    /// Each `(variable, values)` holds that variable to those values; a later entry for one variable replaces it.
    pub fn new<V: IntoIterator<Item = i32>>(held: impl IntoIterator<Item = (String, V)>) -> Self {
        Self(held.into_iter().map(|(variable, values)| (variable, Values::of(values))).collect())
    }

    /// Whether `a` tests a variable this holds.
    pub fn bears(&self, a: &Diagram<bool>) -> bool {
        !self.0.is_empty() && a.tests(|v| self.0.contains_key(v))
    }

    /// Whether `a` holds at no state reached, each variable held apart from the rest.
    pub fn never(&self, a: &Diagram<bool>) -> bool {
        !a.holds_within(|v| self.0.get(v))
    }
}
