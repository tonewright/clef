// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What of an ini hangs by what is on screen: the game textures it swaps only while one of its own draws is, and the
//! variables that decide whether something shows.

use std::collections::{BTreeMap, BTreeSet};

use fx_hash::FxSet;
use xxmi_logic::expr::{self, eval, Expr, Value};

use crate::program::{Lowered, Stmt};
use crate::tree::presence;
use crate::DEPTH;

impl Lowered {
    /// The variables tested where something shown hangs by the test: a draw, a texture bound or a key.
    pub fn deciding(&self) -> Vec<usize> {
        let (mut slots, mut atoms) = (Vec::new(), Vec::new());
        let mut tested = |when: Expr| expr::reads(&self.nodes, when, &mut slots, &mut atoms);
        let shows = |stmt: &Stmt| match stmt {
            Stmt::Line { shows, .. } => *shows,
            Stmt::Run { to: Some(to), .. } => self.sections[*to].shows,
            _ => false,
        };
        for section in &self.sections {
            Stmt::each(&section.body, &mut |stmt| if let Stmt::If(arms) = stmt {
                if arms.iter().any(|(_, body)| Stmt::any(body, &shows)) {
                    arms.iter().filter_map(|(when, _)| *when).for_each(&mut tested);
                }
            });
        }
        self.keys.iter().flat_map(|key| key.conditions.iter().flatten()).for_each(|&when| tested(when));
        slots.sort_unstable();
        slots.dedup();
        slots
    }

    /// The hashes, lowercased, of the game textures every override of which binds a file only where the ini's own
    /// presence flag is set, the flag set by its draws alone and cleared each frame: what the loader swaps only in a
    /// frame one of the ini's own draws has set it in.
    pub fn shown_only(&self) -> BTreeSet<String> {
        if !self.presence_per_frame() {
            return BTreeSet::new();
        }
        let mut seen: BTreeMap<String, Shows> = BTreeMap::new();
        for (_, section) in self.overrides().filter(|(_, s)| !s.geometry) {
            let mut walked = FxSet::default();
            let Some(hash) = section.hash() else { continue };
            self.shows(&section.body, false, (seen.entry(hash.to_ascii_lowercase()).or_default(), &mut walked), 0);
        }
        seen.into_iter().filter(|(_, s)| s.shown && !s.bare).map(|(hash, _)| hash).collect()
    }

    fn presence_per_frame(&self) -> bool {
        let flag = |stmt: &Stmt| matches!(stmt, Stmt::Set { slot, .. } if self.own_presence(&self.index.names[*slot]));
        let clears = |stmt: &Stmt| flag(stmt) && matches!(stmt, Stmt::Set { value: Some(v), .. } if self.constant(*v) == Some(false));
        let cleared = self.section("present").is_some_and(|at| Stmt::any(&self.sections[at].body, &clears));
        cleared && !self.overrides().any(|(_, s)| !s.geometry && Stmt::any(&s.body, &flag))
    }

    fn shows(&self, body: &[Stmt], under: bool, (seen, walked): (&mut Shows, &mut FxSet<(usize, usize, bool)>), depth: usize) {
        for stmt in body {
            match stmt {
                Stmt::Line { shows: true, .. } | Stmt::Run { to: None, .. } => seen.saw(under),
                Stmt::Run { to: Some(to), .. } if self.sections[*to].shows && depth >= DEPTH => seen.saw(under),
                Stmt::Run { to: Some(to), .. } if self.sections[*to].shows && walked.insert((*to, depth, under)) => self.shows(&self.sections[*to].body, under, (seen, walked), depth + 1),
                Stmt::If(arms) => arms.iter().for_each(|(test, body)| self.shows(body, under || test.as_ref().is_some_and(|t| self.needs_presence(*t)), (seen, walked), depth)),
                _ => {}
            }
        }
    }

    fn needs_presence(&self, test: Expr) -> bool {
        let down = |name: &str| if self.own_presence(name) { Value::Num(0.0) } else { Value::Unknown };
        let atoms: Vec<Value> = self.index.atoms.iter().map(|a| down(a)).collect();
        eval(&self.nodes, test, &|slot| down(&self.index.names[slot]), &atoms).truth() == Some(false)
    }

    fn constant(&self, value: Expr) -> Option<bool> {
        let atoms = vec![Value::Unknown; self.index.atoms.len()];
        eval(&self.nodes, value, &|_| Value::Unknown, &atoms).truth()
    }

    fn own_presence(&self, name: &str) -> bool {
        let own = |space: &str| xxmi_syntax::namespace::key(space).as_deref() == self.namespace.as_deref();
        presence(name) && xxmi_syntax::namespace::of_variable(name).is_none_or(|(space, _)| own(space))
    }
}

#[derive(Default)]
struct Shows {
    shown: bool,
    bare: bool,
}

impl Shows {
    fn saw(&mut self, under: bool) {
        if under {
            self.shown = true;
        } else {
            self.bare = true;
        }
    }
}
