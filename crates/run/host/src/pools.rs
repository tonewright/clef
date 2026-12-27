// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pools the framework's merger writes its skeleton into, by itself or through a resource a slot is then filled
//! with, and their copies slot for slot.

use xxmi_program::{Program, Source, Stmt};
use xxmi_syntax::SectionKind;

use crate::Host;

/// The pools one ini's lists fill with the merger's skeleton.
#[derive(Debug, Clone, Default)]
pub struct Pools {
    pools: Vec<(String, Option<String>)>,
    filled: Vec<(String, String)>,
}

fn slot(binding: &str) -> Option<(&str, Option<&str>)> {
    match xxmi_syntax::pool_slot(binding) {
        Some((pool, index)) => Some((pool, Some(index))),
        None => (SectionKind::of(binding.trim().as_bytes()) == SectionKind::Pool).then_some((binding.trim(), None)),
    }
}

/// The pool `binding` is, or is a slot of.
pub fn pool(binding: &str) -> Option<&str> {
    slot(binding).map(|(pool, _)| pool)
}

fn slot_for_slot<'n>(to: &'n str, from: &'n str) -> Option<(&'n str, &'n str)> {
    let ((to, at), (from, index)) = (slot(to)?, slot(from)?);
    (at == index).then_some((to, from))
}

impl Pools {
    /// Those of `program`; none where the framework of `host` has no merger or no list binds what it writes.
    pub fn of(program: &Program, host: &dyn Host) -> Self {
        let bindings = &program.index.bindings;
        let Some(writes) = host.framework().merger.as_ref().and_then(|merger| bindings.iter().position(|name| name.eq_ignore_ascii_case(merger.writes))) else { return Self::default() };
        let mut binds: Vec<(&str, &str)> = Vec::new();
        for section in &program.sections {
            Stmt::each(&section.body, &mut |stmt| {
                if let Stmt::Bind { to, from: Source::Binding(from), .. } = stmt {
                    binds.extend(bindings.get(*to as usize).zip(bindings.get(*from as usize)).map(|(to, from)| (to.as_str(), from.as_str())));
                }
            });
        }
        let mut pools: Vec<(String, Option<String>)> = Vec::new();
        for (_, from) in binds.iter().filter(|(to, _)| *to == bindings[writes]) {
            if let Some(written) = pool(from).filter(|written| !pools.iter().any(|(had, _)| had == written)) {
                pools.push((written.to_string(), None));
            }
        }
        let written = |from: &str| pool(from).is_none() && binds.iter().any(|(to, held)| *to == bindings[writes] && *held == from);
        let mut filled: Vec<(String, String)> = Vec::new();
        for (into, from) in binds.iter().filter_map(|(to, from)| Some((pool(to)?, *from))).filter(|(_, from)| written(from)) {
            filled.push((into.to_string(), from.to_string()));
            if !pools.iter().any(|(had, _)| had == into) {
                pools.push((into.to_string(), None));
            }
        }
        while let Some((to, from)) = binds.iter().filter_map(|(to, from)| slot_for_slot(to, from)).find(|(to, from)| pools.iter().any(|(had, _)| had == from) && !pools.iter().any(|(had, _)| had == to)) {
            pools.push((to.to_string(), Some(from.to_string())));
        }
        Self { pools, filled }
    }

    /// Whether there is none.
    pub fn is_empty(&self) -> bool {
        self.pools.is_empty()
    }

    /// Whether `binding` is one of them, or a slot of one.
    pub fn holds(&self, binding: &str) -> bool {
        !self.pools.is_empty() && pool(binding).is_some_and(|named| self.pools.iter().any(|(had, _)| had == named))
    }

    /// The resources the pool `root` is filled from, which the merger wrote.
    pub fn filled<'s>(&'s self, root: &'s str) -> impl Iterator<Item = &'s str> {
        self.filled.iter().filter(move |(into, _)| into == root).map(|(_, from)| from.as_str())
    }

    /// The pool the merger's skeleton reached `named` from: itself, or the one it copies.
    pub fn written<'s>(&'s self, mut named: &'s str) -> &'s str {
        while let Some((_, Some(from))) = self.pools.iter().find(|(had, _)| had == named) {
            named = from;
        }
        named
    }
}
