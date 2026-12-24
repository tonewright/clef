// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The states some variables reach: each held to its values, every other free.

use fx_hash::FxMap;

use crate::{Diagram, Values};

/// Each variable held to its values, by name as given: a question of a diagram is answered over these states alone.
#[derive(Debug, Default, Clone)]
pub struct Reach(FxMap<String, Diagram<bool>>);

impl Reach {
    /// Each `(variable, values)` holds that variable to those values; a later entry for one variable replaces it.
    pub fn new<V: IntoIterator<Item = i32>>(held: impl IntoIterator<Item = (String, V)>) -> Self {
        let within = |(variable, values): (String, V)| (Diagram::within(&variable, &Values::of(values)), variable);
        Self(held.into_iter().map(within).map(|(within, variable)| (variable, within)).collect())
    }

    /// Whether `a` tests a variable this holds.
    pub fn bears(&self, a: &Diagram<bool>) -> bool {
        !self.0.is_empty() && a.support().into_iter().any(|v| self.0.contains_key(v))
    }

    /// The states reached over `variables` alone. Each variable is held apart from the rest, so a question about
    /// diagrams has the same answer over the variables they test.
    pub fn over<S: AsRef<str>>(&self, variables: impl IntoIterator<Item = S>) -> Diagram<bool> {
        variables.into_iter().filter_map(|v| self.0.get(v.as_ref())).fold(Diagram::always(), |all, within| all.and(within))
    }

    /// Whether `a` holds at no state reached.
    pub fn never(&self, a: &Diagram<bool>) -> bool {
        a.constant().map_or_else(|| a.and(&self.over(a.support())).is_never(), |held| !held)
    }
}
