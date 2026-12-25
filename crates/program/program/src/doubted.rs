// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the run of one ini leaves untold where it checks a texture's identity: it runs the sections of its own that the
//! check does, and none of another ini's, so what those write is not known, nor anything worked out from it.

use fx_hash::FxSet;

use crate::expr::{reads, Expr};
use crate::{held_of, same_of, Program, Reach, Side, Stmt};

struct Doubts<'a> {
    programs: &'a [&'a Program],
    reach: &'a [Reach],
    cells: &'a [Vec<usize>],
    /// The variables and resources not known, by the place `cells` gives each.
    held: FxSet<usize>,
    /// The sections that may run unseen, or not run where they seem to.
    sections: FxSet<(usize, usize)>,
    /// The programs that test what is not known, or hold a section of those.
    read: FxSet<usize>,
}

/// The programs of a load set whose lines may run otherwise than a run of one of them tells, once it checks a texture's
/// identity. `cells` places each program's variables and then its bindings among the load set's; one with none is out.
pub fn doubted(programs: &[&Program], reach: &[Reach], cells: &[Vec<usize>]) -> FxSet<usize> {
    let runnable = (0..programs.len()).flat_map(|q| programs[q].checks.runnable().iter().map(move |&at| (q, at)));
    let sections: FxSet<(usize, usize)> = runnable.filter(|&(q, at)| !cells[q].is_empty() && !draws(programs, reach, (q, at))).collect();
    if sections.is_empty() {
        return FxSet::default();
    }
    let mut doubts = Doubts { programs, reach, cells, held: FxSet::default(), sections, read: FxSet::default() };
    loop {
        let had = (doubts.held.len(), doubts.sections.len());
        for q in (0..programs.len()).filter(|&q| !cells[q].is_empty()) {
            for (at, section) in programs[q].sections.iter().enumerate() {
                doubts.lines(q, &section.body, doubts.sections.contains(&(q, at)));
            }
        }
        if had == (doubts.held.len(), doubts.sections.len()) {
            return doubts.read;
        }
    }
}

// A section drawing through another ini's list is matched by the buffer of the draw it stands in for, not by a texture.
fn draws(programs: &[&Program], reach: &[Reach], from: (usize, usize)) -> bool {
    let (mut left, mut seen, mut draws) = (vec![from], FxSet::default(), false);
    while let Some((q, at)) = left.pop().filter(|_| !draws) {
        if seen.insert((q, at)) {
            Stmt::each(&programs[q].sections[at].body, &mut |stmt| match stmt {
                Stmt::Line { draws: true, .. } => draws = true,
                Stmt::Run { to, id, .. } => left.extend(to.map(|to| (q, to)).or_else(|| reach[q].runs.get(id).copied())),
                _ => {}
            });
        }
    }
    draws
}

impl Doubts<'_> {
    fn binding(&self, q: usize, at: usize) -> bool {
        self.held.contains(&self.cells[q][self.programs[q].index.names.len() + at])
    }

    fn reads(&self, q: usize, expr: Expr) -> bool {
        let (program, mut slots, mut atoms) = (self.programs[q], Vec::new(), Vec::new());
        reads(&program.nodes, expr, &mut slots, &mut atoms);
        let side = |side: Side| match side {
            Side::Variable(slot) => self.held.contains(&self.cells[q][slot]),
            Side::Binding(at) => self.binding(q, at),
        };
        slots.iter().any(|&slot| self.held.contains(&self.cells[q][slot]))
            || atoms.iter().any(|&atom| {
                let name = &program.index.atoms[atom];
                let alone = program.index.resources.get(atom).copied().flatten().map(|(at, _)| at as usize);
                alone.or_else(|| held_of(name)).is_some_and(|at| self.binding(q, at)) || same_of(name).is_some_and(|(left, right)| side(left) || side(right))
            })
    }

    fn lines(&mut self, q: usize, body: &[Stmt], unseen: bool) {
        let program = self.programs[q];
        for stmt in body {
            match stmt {
                Stmt::If(arms) => {
                    let mut within = unseen;
                    for (test, body) in arms {
                        if test.is_some_and(|test| self.reads(q, test)) {
                            self.read.insert(q);
                            within = true;
                        }
                        self.lines(q, body, within);
                    }
                }
                Stmt::Set { slot, value, .. } if unseen || value.is_some_and(|value| self.reads(q, value)) => _ = self.held.insert(self.cells[q][*slot]),
                Stmt::Bind { to, from, .. } if xxmi_syntax::slot(&program.index.bindings[*to as usize]).is_none() => {
                    if unseen || matches!(from, crate::Source::Binding(at) if self.binding(q, *at as usize)) {
                        self.held.insert(self.cells[q][program.index.names.len() + *to as usize]);
                    }
                }
                Stmt::Run { to, id, .. } if unseen => {
                    let run = to.map(|to| (q, to)).or_else(|| self.reach[q].runs.get(id).copied());
                    self.sections.extend(run);
                    self.read.extend(run.map(|(q, _)| q));
                }
                _ => {}
            }
        }
    }
}
