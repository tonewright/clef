// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the lists a mod's parts run capture of the game's bones, and which branch of a list binds it.

use serde::{Deserialize, Serialize};

use std::collections::{BTreeMap, BTreeSet};

/// The registers the game binds a part's bones at.
pub const GAME_BONES: [&str; 2] = ["vs-cb4", "vs-cb3"];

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

/// The branches open at a line of a list read top to bottom, each numbered as it opens.
#[derive(Default)]
pub struct Arms {
    open: Vec<u32>,
    made: u32,
}

impl Arms {
    /// The list read on past `line`.
    pub fn step(&mut self, line: &str) {
        let word = line.split_whitespace().next().unwrap_or_default();
        let is = |what: &str| word.eq_ignore_ascii_case(what);
        if is("if") {
            self.made += 1;
            self.open.push(self.made);
        } else if is("elif") || is("else") {
            self.made += 1;
            if let Some(last) = self.open.last_mut() {
                *last = self.made;
            }
        } else if is("endif") {
            self.open.pop();
        }
    }

    /// The branches open now, outermost first.
    pub fn here(&self) -> Vec<u32> {
        self.open.clone()
    }
}
