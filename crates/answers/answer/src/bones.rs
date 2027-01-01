// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the lists a mod's parts run take of the game's bones.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::moving::Moving;

/// What the lists a mod's parts run capture of the game's bones.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Captured {
    /// Each resource saved from the game's bones, by its name across inis, and the parts whose overrides run a list saving it.
    pub resources: BTreeMap<String, BTreeSet<u32>>,
    /// Each register bound to such a resource by a list a part runs, and the resources bound there.
    pub banks: BTreeMap<String, BTreeSet<String>>,
    /// Each register a list binds, and every binding of it.
    pub arms: BTreeMap<String, BTreeSet<Bound>>,
}

/// One binding of a register: the list, the branches open around it, outermost first, and its line.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Bound {
    pub list: String,
    pub branches: Vec<u32>,
    pub line: usize,
    pub resource: String,
}

impl Captured {
    /// The resources bound at `register` where `resource` is bound at `at`: in each list binding it, the binding of the
    /// register in its branch or one around it, the last before it or else the first after it.
    pub fn bound_with(&self, register: &str, (at, resource): (&str, &str)) -> BTreeSet<&str> {
        let bound = |at: &str| self.arms.get(at).into_iter().flatten();
        let in_effect = |table: &Bound| {
            let around: Vec<&Bound> = bound(register).filter(|b| b.list == table.list && table.branches.starts_with(&b.branches)).collect();
            let before = around.iter().filter(|b| b.line <= table.line).max_by_key(|b| b.line);
            before.or_else(|| around.iter().min_by_key(|b| b.line)).map(|b| b.resource.as_str())
        };
        bound(at).filter(|table| table.resource == resource).filter_map(in_effect).collect()
    }
}

/// What a parameter of a body pass holds at its run that no one number says.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Lane {
    /// 1 at the pass's run where, since its run before, a frame drew nothing of the body; 0 otherwise.
    Fresh,
    /// 1 where every one of these parts was drawn in the frame before; 0 otherwise.
    Before(Vec<u32>),
    /// What it follows from frame to frame, whatever is drawn.
    Moving(Moving),
}
