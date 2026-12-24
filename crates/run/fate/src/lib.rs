// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What lines may read before every way through them writes it, and what they may write: the walk a scratch variable
//! is found by.

use std::collections::BTreeSet;

use fx_hash::FxMap;

use xxmi_program::{Program, Stmt};
use xxmi_logic::expr::{self, Expr};

mod counted;
#[cfg(test)]
mod counted_tests;
pub use counted::Counted;

/// The inis of a load set a walk follows a `run` across, and the id each names a slot by.
pub trait Linked {
    /// Ini `q`.
    fn program(&self, q: usize) -> &Program;
    /// The id slot `slot` of ini `q` is counted by, where it is counted.
    fn id(&self, q: usize, slot: usize) -> Option<usize>;
    /// The ini and section statement `id` of ini `q` runs, where it runs a list another ini holds.
    fn away(&self, q: usize, id: usize) -> Option<(usize, usize)>;
}

/// A load set whose keys a walk enters by: [`read_first`] starts from them.
pub trait Keyed: Linked {
    /// The ini and section key `key` of ini `q` runs at its position `at`, where another ini holds it.
    fn keyed(&self, q: usize, key: usize, at: usize) -> Option<(usize, usize)>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Part {
    Pre,
    Post,
    Whole,
}

/// What lines read before writing, and what every way through them writes, by id.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fate {
    pub read: BTreeSet<usize>,
    pub written: BTreeSet<usize>,
}

/// How the lines of a load set read a variable.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Read {
    /// No line reads it.
    #[default]
    Never,
    /// Every line that reads it comes after one that writes it, on every way there: a scratch variable.
    AfterWrite,
    /// A line may read it before every way through writes it, from a section the loader enters on its own (one no
    /// `run` reaches, or one that draws or binds a texture), a key, or a draw's range.
    First,
}

/// By id, of `ids`: how the lines of the `count` inis `link` holds read it.
pub fn read_first(link: &dyn Keyed, count: usize, ids: usize) -> Vec<Read> {
    let mut out = vec![Read::Never; ids];
    let mut reached: Vec<Vec<bool>> = (0..count).map(|q| vec![false; link.program(q).sections.len()]).collect();
    for q in 0..count {
        let program = link.program(q);
        let mut runs = Vec::new();
        program.sections.iter().for_each(|section| ran(&section.body, &mut runs));
        for (to, id) in runs {
            if let Some((r, at)) = to.map(|at| (q, at)).or_else(|| link.away(q, id)) {
                reached[r][at] = true;
            }
        }
        let mut slots = Vec::new();
        program.sections.iter().for_each(|section| read_in(program, &section.body, &mut slots));
        slots.into_iter().filter_map(|slot| link.id(q, slot)).for_each(|id| out[id] = Read::AfterWrite);
    }
    let mut fates = Fates::default();
    for (q, reached) in reached.iter().enumerate() {
        let program = link.program(q);
        let mut roots: Vec<(usize, usize)> = (0..program.sections.len()).filter(|&at| !reached[at] || program.sections[at].shows).map(|at| (q, at)).collect();
        let mut slots = Vec::new();
        for (k, key) in program.keys().iter().enumerate() {
            key.conditions.iter().flatten().for_each(|&condition| expr::reads(&program.nodes, condition, &mut slots, &mut Vec::new()));
            slots.extend(key.lists.iter().map(|(slot, _)| *slot));
            roots.extend(key.runs.iter().flatten().map(|&to| (q, to)).chain((0..key.positions()).filter_map(|at| link.keyed(q, k, at))));
        }
        for (r, at) in roots {
            let Some(fate) = fates.section(link, r, at, Part::Whole) else { return vec![Read::First; ids] };
            fate.read.iter().for_each(|&id| out[id] = Read::First);
        }
        slots.into_iter().filter_map(|slot| link.id(q, slot)).for_each(|id| out[id] = Read::First);
    }
    out
}

/// Each section's [`Fate`] by the part a call runs, worked out once.
#[derive(Default)]
pub struct Fates {
    done: FxMap<(usize, usize, Part), Option<Fate>>,
}

impl Fates {
    fn section(&mut self, link: &dyn Linked, q: usize, at: usize, part: Part) -> Option<Fate> {
        if let Some(done) = self.done.get(&(q, at, part)) {
            return done.clone();
        }
        self.done.insert((q, at, part), None);
        let section = &link.program(q).sections[at];
        let mut fate = Fate::default();
        if part != Part::Post {
            fate.written.extend(section.locals.iter().filter_map(|&slot| link.id(q, slot)));
        }
        let ran = match part {
            Part::Pre => self.lines(link, q, &section.body, false, &mut fate),
            Part::Post => self.lines(link, q, &section.body, true, &mut fate),
            Part::Whole => self.lines(link, q, &section.body, false, &mut fate).and_then(|()| self.lines(link, q, &section.body, true, &mut fate)),
        };
        let fate = ran.map(|()| fate);
        self.done.insert((q, at, part), fate.clone());
        fate
    }

    /// The lines of `body`, of ini `q`, that run in one phase, after what `fate` already holds.
    pub fn lines(&mut self, link: &dyn Linked, q: usize, body: &[Stmt], post: bool, fate: &mut Fate) -> Option<()> {
        for stmt in body.iter().filter(|stmt| stmt.post().is_none_or(|own| own == post)) {
            match stmt {
                Stmt::If(arms) if arms.iter().any(|(_, arm)| holds(arm, post)) => {
                    let before = fate.written.clone();
                    let mut every: Option<BTreeSet<usize>> = None;
                    let mut otherwise = false;
                    for (condition, arm) in arms {
                        fate.written.clone_from(&before);
                        match condition {
                            Some(condition) => expr_read(link, q, *condition, fate),
                            None => otherwise = true,
                        }
                        self.lines(link, q, arm, post, fate)?;
                        every = Some(every.map_or_else(|| fate.written.clone(), |had| had.intersection(&fate.written).copied().collect()));
                    }
                    fate.written = if otherwise { every.unwrap_or(before) } else { before };
                }
                Stmt::Set { slot, value, .. } => {
                    if let Some(value) = value {
                        expr_read(link, q, *value, fate);
                    }
                    fate.written.extend(link.id(q, *slot));
                }
                Stmt::Run { to, split, id, .. } => {
                    let Some((r, at)) = to.map(|at| (q, at)).or_else(|| link.away(q, *id)) else { continue };
                    let part = match (split, post) {
                        (false, _) => Part::Whole,
                        (true, false) => Part::Pre,
                        (true, true) => Part::Post,
                    };
                    let called = self.section(link, r, at, part)?;
                    fate.read.extend(called.read.difference(&fate.written).copied().collect::<Vec<_>>());
                    fate.written.extend(called.written);
                }
                Stmt::Line { id, .. } => {
                    if let Some(range) = link.program(q).index.ranged.get(&(*id as u32)) {
                        range.iter().for_each(|&expr| expr_read(link, q, expr, fate));
                    }
                }
                _ => {}
            }
        }
        Some(())
    }
}

fn expr_read(link: &dyn Linked, q: usize, at: Expr, fate: &mut Fate) {
    let mut slots = Vec::new();
    expr::reads(&link.program(q).nodes, at, &mut slots, &mut Vec::new());
    fate.read.extend(slots.into_iter().filter_map(|slot| link.id(q, slot)).filter(|id| !fate.written.contains(id)));
}

// The loader tests an `if` again in a phase it holds no line of, which then decides nothing.
fn holds(body: &[Stmt], post: bool) -> bool {
    body.iter().any(|stmt| match stmt {
        Stmt::If(arms) => arms.iter().any(|(_, arm)| holds(arm, post)),
        other => other.post().is_none_or(|own| own == post),
    })
}

fn read_in(program: &Program, body: &[Stmt], out: &mut Vec<usize>) {
    for stmt in body {
        let reads: Vec<Expr> = match stmt {
            Stmt::If(arms) => {
                arms.iter().for_each(|(_, arm)| read_in(program, arm, out));
                arms.iter().filter_map(|(condition, _)| *condition).collect()
            }
            Stmt::Set { value: Some(value), .. } => vec![*value],
            Stmt::Line { id, .. } => program.index.ranged.get(&(*id as u32)).map(|range| range.to_vec()).unwrap_or_default(),
            _ => Vec::new(),
        };
        reads.into_iter().for_each(|at| expr::reads(&program.nodes, at, out, &mut Vec::new()));
    }
}

fn ran(body: &[Stmt], out: &mut Vec<(Option<usize>, usize)>) {
    for stmt in body {
        match stmt {
            Stmt::Run { to, id, .. } => out.push((*to, *id)),
            Stmt::If(arms) => arms.iter().for_each(|(_, body)| ran(body, out)),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
