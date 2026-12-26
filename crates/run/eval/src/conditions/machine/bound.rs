// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::super::super::symbolic::{num, Leaf, Sym};
use super::Machine;
use crate::{Source, NULL};
use xxmi_syntax::SectionKind;

impl Machine<'_> {
    pub(super) fn bind(&mut self, to: u32, from: &Source, unless_null: bool) {
        let offset = self.here().index.names.len();
        let binding = to;
        let Some(to) = self.target_of(to) else { return };
        let source = if let Source::Binding(at) = from { Some(self.cell(offset + *at as usize)) } else { None };
        let value = match from {
            Source::Null => num(NULL),
            Source::Binding(at) => {
                let at = self.cell(offset + *at as usize);
                let held = self.copied(at, to);
                if self.home() {
                    self.copy_of_written(&held, binding);
                }
                held
            }
            Source::Own => self.fallback[to].clone(),
            Source::Written { run, at } => self.written_into(to, (*run as usize, *at), binding),
            Source::Pool(at) => match self.here().index.bindings.get(*at as usize).is_some_and(|name| self.pools.holds(name)) {
                true => self.fallback[self.cell(offset + *at as usize)].clone(),
                false => return,
            },
        };
        let bound = !(unless_null && value == num(NULL));
        // A source null in some states alone leaves each of its targets what that one held there.
        let partly = unless_null && bound && value.leaves().any(|leaf| *leaf == Leaf::Num(NULL));
        let given = |machine: &Self, cell: usize| match partly {
            true => value.apply(&machine.resolved(cell as u32, &machine.values[cell]), |now, was| if *now == Leaf::Num(NULL) { *was } else { *now }),
            false => value.clone(),
        };
        self.left.bound(to, source, bound);
        if bound {
            for role in self.held_at.get(&to).cloned().unwrap_or_default() {
                let value = given(self, role);
                self.assign(role, Some(value));
            }
            let value = given(self, to);
            self.assign(to, Some(value));
            self.watching.window.bind(to);
        }
    }

    // 3DMigoto puts back the render targets a custom shader binds as it returns, so a capture or a composite drawn
    // into a texture of the mod's leaves the game's draws after it in the game's targets.
    pub(super) fn targets_held(&self, at: usize) -> Vec<(usize, Option<Sym>)> {
        let program = self.here();
        if program.index.targets.is_empty() || SectionKind::of(program.sections[at].name.as_bytes()) != SectionKind::CustomShader {
            return Vec::new();
        }
        let offset = program.index.names.len();
        program.index.targets.iter().map(|&target| self.cell(offset + target as usize)).map(|cell| (cell, self.values[cell].clone())).collect()
    }

    pub(super) fn targets_back(&mut self, held: Vec<(usize, Option<Sym>)>) {
        for (cell, value) in held {
            if self.values[cell] != value {
                self.assign(cell, value);
            }
        }
    }

    fn written_into(&mut self, to: usize, (run, register): (usize, u32), binding: u32) -> Sym {
        let held = self.resolved(to as u32, &self.values[to]);
        let Some((run, register, binding)) = (if self.home() { Some((self.running_pass().unwrap_or(run), register, binding)) } else { self.written_away(register, binding) }) else { return held };
        let into = self.passes_wrote.into.entry(run).or_default();
        if !into.contains(&(register, binding)) {
            into.push((register, binding));
        }
        let own = |leaf: &Leaf| matches!(leaf, Leaf::Num(n) if super::super::writer(*n) == Some(run));
        let over = self.passes_wrote.over.entry(run).or_default();
        // A pass is said to write once at its dispatch and once as its run returns, when it holds the run's own mark.
        match over.iter_mut().find(|(had, _)| *had == binding) {
            Some((_, was)) => *was = held.apply(was, |now, was| if own(now) { *was } else { *now }),
            None => over.push((binding, held.clone())),
        }
        held.map(|&leaf| match leaf {
            Leaf::Num(n) if crate::standing(n).is_some() => Leaf::Num(super::super::wrote(n, run)),
            leaf => leaf,
        })
    }

    fn written_away(&mut self, register: u32, binding: u32) -> Option<(usize, u32, u32)> {
        if !self.here().feeds(binding) {
            return None;
        }
        let run = self.program.index.statements + self.passes_wrote.run_away(*self.watching.away.last()?);
        let offset = self.here().index.names.len();
        let home = |slot: u32| (self.cell(offset + slot as usize) - self.program.index.names.len()) as u32;
        Some((run, home(register), home(binding)))
    }

    fn copy_of_written(&mut self, held: &Sym, binding: u32) {
        let runs: Vec<usize> = held.leaves().filter_map(|leaf| if let &Leaf::Num(n) = leaf { super::super::writer(n) } else { None }).collect();
        if runs.is_empty() || self.here().index.bindings.get(binding as usize).is_none_or(|name| xxmi_syntax::slot(name).is_some()) {
            return;
        }
        for run in runs {
            let copies = self.passes_wrote.copies.entry(run).or_default();
            if !copies.contains(&binding) {
                copies.push(binding);
            }
        }
    }
}
