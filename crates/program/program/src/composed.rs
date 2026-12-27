// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A custom shader of the mod's own that draws, from no buffer, into textures of the mod's own which stand from one
//! frame to the next: pictures it composes, read by what its last run wrote.

use std::sync::Arc;

use fx_hash::{FxMap, FxSet};
use xxmi_syntax::{Register, Work};

use crate::program::{Lowered, Program, Source, Stmt};

/// A custom shader of the mod's own composing textures of the mod's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Composed {
    /// The shader's section, lowercased.
    pub shader: String,
    /// Each texture it draws into by its render target's number, ascending: a resource, lowercased.
    pub targets: Vec<(u32, String)>,
    /// Whether no other section of the mod writes any of them.
    pub alone: bool,
    /// Each of its draws, by statement.
    pub draws: Vec<usize>,
}

pub(crate) fn read(program: &mut Lowered) {
    let Lowered { sections, index, .. } = program;
    let named = |at: u32| index.bindings.get(at as usize).map_or("", String::as_str);
    let mut read: Vec<(Composed, FxSet<u32>)> = Vec::new();
    for pass in index.passes.iter().filter(|pass| pass.work == Work::Draw) {
        let section = &sections[pass.section];
        if index.rendered(&section.name).is_some() {
            continue;
        }
        let target = |&(slot, held): &(u32, u32)| match xxmi_syntax::slot(named(slot)) {
            Some((Register::Output, Some(n))) if xxmi_syntax::is_resource(named(held)) => Some((n, held)),
            _ => None,
        };
        let Some(mut targets) = pass.writes.iter().map(target).collect::<Option<Vec<_>>>().filter(|targets| !targets.is_empty()) else { continue };
        targets.sort_unstable();
        let mut draws = Vec::new();
        crate::rendered::found(&section.body, &mut |stmt| draws.extend(if let Stmt::Line { id, draws: true, ranged: false, .. } = stmt { Some(*id) } else { None }));
        if targets.windows(2).any(|two| two[0].0 == two[1].0) || draws.is_empty() || draws.iter().any(|id| !index.unbuffered.contains(&(*id as u32))) {
            continue;
        }
        let held = targets.iter().map(|&(_, held)| held).collect();
        let targets = targets.into_iter().map(|(n, held)| (n, named(held).to_string())).collect();
        read.push((Composed { shader: section.name.clone(), targets, alone: true, draws }, held));
    }
    if read.is_empty() {
        return;
    }
    let every: FxSet<u32> = read.iter().flat_map(|(_, held)| held).copied().collect();
    let writers = crate::rendered::writers(sections, &named, &every);
    for (composed, held) in &mut read {
        composed.alone = held.iter().all(|target| writers.get(target).is_none_or(|by| by.len() <= 1));
    }
    read.sort_by(|(a, _), (b, _)| a.shader.cmp(&b.shader));
    Arc::make_mut(index).composed = read.into_iter().map(|(composed, _)| composed).collect();
}

impl Lowered {
    /// The [`crate::Rendered`] shaders this program runs under a test of a variable the same arm writes: drawn only as
    /// something changes, their textures standing between, which no file worn at each draw reads as.
    pub fn guarded(&self) -> Vec<String> {
        let shaders: Vec<(usize, &str)> = self.index.rendered.iter().filter_map(|r| Some((self.sections.iter().position(|s| s.name == r.shader)?, r.shader.as_str()))).collect();
        if shaders.is_empty() {
            return Vec::new();
        }
        let reaches: Vec<Reach> = (0..self.sections.len()).map(|at| Reach::of(self, at)).collect();
        let mut found = FxSet::default();
        reaches.iter().flat_map(|reach| &reach.guards).for_each(|(tested, arm)| {
            let within = arm.closed(&reaches);
            if within.writes.iter().any(|slot| tested.contains(slot)) {
                found.extend(within.runs);
            }
        });
        shaders.into_iter().filter(|(at, _)| found.contains(at)).map(|(_, shader)| shader.to_string()).collect()
    }
}

impl Program {
    /// This program with the binds of every texture the shaders `shaders` draw into made again, each then read as
    /// composed ([`crate::Composed`]) with every other shader drawing into it; `None` where none of them is a [`crate::Rendered`].
    pub fn composing(&self, shaders: &[String]) -> Option<Program> {
        let into: FxSet<&str> = self.index.rendered.iter().filter(|r| shaders.contains(&r.shader)).map(|r| r.target.as_str()).collect();
        if into.is_empty() {
            return None;
        }
        let at = |name: &str| self.index.bindings.iter().position(|had| had == name).map(|at| at as u32);
        let targets: FxSet<u32> = into.iter().filter_map(|name| at(name)).collect();
        let marks: FxMap<u32, u32> = self.index.rendered.iter().flat_map(|r| &r.at).filter_map(|register| Some((at(&crate::wearing(register))?, at(register)?))).collect();
        let mut made = Lowered::clone(&self.lowered);
        Arc::make_mut(&mut made.index).rendered.retain(|r| !into.contains(r.target.as_str()));
        made.sections.iter_mut().for_each(|section| bound(&mut section.body, &targets, &marks));
        read(&mut made);
        Some(Program { lowered: Arc::new(made), seen: self.seen.clone() })
    }
}

#[derive(Default)]
struct Reach {
    runs: FxSet<usize>,
    writes: FxSet<usize>,
    guards: Vec<(FxSet<usize>, Reach)>,
}

impl Reach {
    fn of(program: &Lowered, at: usize) -> Self {
        let mut out = Self::default();
        out.read(program, &program.sections[at].body);
        out
    }

    fn read(&mut self, program: &Lowered, body: &[Stmt]) {
        for stmt in body {
            match stmt {
                Stmt::Run { to: Some(to), .. } => {
                    self.runs.insert(*to);
                }
                Stmt::Set { slot, .. } => {
                    self.writes.insert(*slot);
                }
                Stmt::If(arms) => {
                    let mut tested = Vec::new();
                    for (condition, inner) in arms {
                        condition.iter().for_each(|&condition| xxmi_logic::expr::reads(&program.nodes, condition, &mut tested, &mut Vec::new()));
                        let mut arm = Self::default();
                        arm.read(program, inner);
                        self.runs.extend(&arm.runs);
                        self.writes.extend(&arm.writes);
                        self.guards.append(&mut arm.guards);
                        self.guards.push((tested.iter().copied().collect(), arm));
                    }
                }
                _ => {}
            }
        }
    }

    fn closed(&self, reaches: &[Reach]) -> Self {
        let mut out = Self { writes: self.writes.clone(), ..Self::default() };
        let mut open: Vec<usize> = self.runs.iter().copied().collect();
        while let Some(at) = open.pop() {
            if out.runs.insert(at) {
                out.writes.extend(&reaches[at].writes);
                open.extend(&reaches[at].runs);
            }
        }
        out
    }
}

fn bound(body: &mut [Stmt], targets: &FxSet<u32>, marks: &FxMap<u32, u32>) {
    for stmt in body {
        match stmt {
            Stmt::If(arms) => arms.iter_mut().for_each(|(_, arm)| bound(arm, targets, marks)),
            Stmt::Bind { to, from: Source::Binding(at), .. } if targets.contains(at) => *to = marks.get(to).copied().unwrap_or(*to),
            _ => {}
        }
    }
}
