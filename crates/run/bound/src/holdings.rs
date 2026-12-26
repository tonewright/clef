// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the slots hold at each draw of a run, lists that say the same held once.

use std::sync::Arc;

use fx_hash::FxSet;
use xxmi_logic::symbolic::Sym;
use xxmi_logic::Diagram;

/// What each slot holds at one draw, by its place among the bindings.
pub type Holding = Arc<[(u32, Sym)]>;

/// When a line is reached.
pub type When = Diagram<bool>;

/// A draw reached one way: the branches around it, and each bound slot's value.
pub type Shot = (When, Holding);

/// The lists a run's draws hold, each once.
#[derive(Default)]
pub struct Holdings(FxSet<Holding>);

impl Holdings {
    /// The list saying what `held` says.
    pub fn one(&mut self, held: Vec<(u32, Sym)>) -> Holding {
        if let Some(had) = self.0.get(held.as_slice()) {
            return Arc::clone(had);
        }
        let list = Holding::from(held);
        self.0.insert(Arc::clone(&list));
        list
    }

    /// Lets go of the lists no draw holds any more.
    pub fn sweep(&mut self) {
        self.0.retain(|list| Arc::strong_count(list) > 1);
    }
}
