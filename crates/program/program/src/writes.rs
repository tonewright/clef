// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the passes of a load set write, by slot name: a pass's own ini's binds, and those a caller in another ini binds
//! and runs it with, followed through the sections each ini enters and the runs it makes of another's.

use fx_hash::{FxMap, FxSet};
use xxmi_syntax::slot::written;
use xxmi_syntax::Work;

use crate::passes::dispatches;
use crate::{Program, Stmt};

type Reach<'a> = &'a dyn Fn(usize, usize) -> Option<(usize, usize)>;
type Handed = FxSet<(usize, usize, Vec<String>)>;

/// Each slot every pass of a load set writes, its runs across inis followed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Writes {
    passes: Vec<FxMap<(usize, Work), Vec<String>>>,
    runs: Vec<Runs>,
    entered: Vec<Runs>,
}

/// What the `run` and `dispatch` statements of one program of a load set write ([`Writes::runs`]), or the sections a run
/// enters ([`Writes::entered`]), each by its statement or its section.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Runs {
    written: FxMap<usize, Vec<String>>,
    through: FxMap<usize, Vec<Vec<String>>>,
}

impl Runs {
    /// Each slot a dispatch the statement `id` reaches writes, by name: of a run of a pass the program holds, every
    /// slot the pass writes; of a run of another ini's section, those of what it binds a dispatch there writes.
    pub fn run(&self, id: usize) -> &[String] {
        self.written.get(&id).map_or(&[], Vec::as_slice)
    }

    /// Whether a dispatch the statement `id` makes or reaches writes what is bound at the slot `slot`, by name, as the
    /// statement runs: past a run of another ini's section one of [`Self::run`], else one no line binds anew on some
    /// way from it to the dispatch.
    pub fn writes(&self, id: usize, slot: &str) -> bool {
        let open = |ways: &Vec<Vec<String>>| written(slot, Work::Dispatch).is_some() && ways.iter().any(|anew| !anew.iter().any(|had| had == slot));
        self.through.get(&id).map_or_else(|| self.run(id).iter().any(|had| had == slot), open)
    }

    /// Whether a dispatch the statement `id` makes or reaches writes the slot `slot`, by name, whatever binds it: a line
    /// on the way there ([`Self::run`]) or one before the statement ([`Self::writes`]).
    pub fn reaches(&self, id: usize, slot: &str) -> bool {
        self.run(id).iter().any(|had| had == slot) || self.writes(id, slot)
    }
}

impl Writes {
    /// What the passes of `programs`, a load set, write, `reach` finding the program and section a run of the program
    /// it is given, by statement, enters in another.
    pub fn of(programs: &[&Program], reach: &dyn Fn(usize, usize) -> Option<(usize, usize)>) -> Self {
        let own = |program: &Program| -> FxMap<(usize, Work), Vec<String>> {
            let named = |at: u32| program.index.bindings[at as usize].clone();
            program.index.passes.iter().map(|pass| ((pass.section, pass.work), once(pass.writes.iter().map(|&(slot, _)| named(slot))))).collect()
        };
        let mut out = Writes { passes: programs.iter().map(|program| own(program)).collect(), runs: vec![Runs::default(); programs.len()], entered: vec![Runs::default(); programs.len()] };
        for (q, program) in programs.iter().enumerate() {
            for handed in &program.index.handed {
                let slots = once(handed.bound.iter().map(|&(slot, _)| program.index.bindings[slot as usize].clone()));
                let mut dispatched = Vec::new();
                match reach(q, handed.run) {
                    Some(to) => out.hand((programs, reach), to, &slots, (crate::DEPTH, &mut dispatched, &mut FxSet::default())),
                    None if dispatches(None, program.elsewhere.get(&handed.run).map(String::as_str)) == Some(true) => dispatched = slots.into_iter().filter(|slot| written(slot, Work::Dispatch).is_some()).collect(),
                    None => {}
                }
                out.runs[q].written.insert(handed.run, dispatched);
            }
        }
        for (q, program) in programs.iter().enumerate() {
            let named = |at: &u32| program.index.bindings[*at as usize].clone();
            let anew = |section: usize| -> Vec<Vec<String>> {
                let passes = program.index.passes.iter().filter(|pass| pass.work == Work::Dispatch);
                passes.flat_map(|pass| pass.anew.iter().filter(move |(from, _)| *from == section)).map(|(_, closed)| closed.iter().map(named).collect()).collect()
            };
            let (mut local, mut through) = (Vec::new(), Vec::new());
            for section in &program.sections {
                Stmt::each(&section.body, &mut |stmt| match stmt {
                    Stmt::Run { to: Some(to), id, .. } => {
                        if program.sections[*to].computes {
                            local.push((*id, out.pass(q, *to, Work::Dispatch).to_vec()));
                        }
                        through.push((*id, anew(*to)));
                    }
                    Stmt::Dispatch { id, .. } => through.push((*id, vec![Vec::new()])),
                    _ => {}
                });
            }
            out.runs[q].written.extend(local);
            out.runs[q].through.extend(through.into_iter().filter(|(_, ways)| !ways.is_empty()));
            let entered = program.index.passes.iter().filter(|pass| pass.work == Work::Dispatch).flat_map(|pass| pass.anew.iter().map(|&(from, _)| from)).collect::<FxSet<usize>>();
            for from in entered {
                let written = out.pass(q, from, Work::Dispatch).to_vec();
                out.entered[q].written.insert(from, written);
                out.entered[q].through.insert(from, anew(from));
            }
        }
        out
    }

    /// Each slot the pass of program `q` at `section` writes as it does `work`, by name; none where it is no such pass.
    pub fn pass(&self, q: usize, section: usize, work: Work) -> &[String] {
        self.passes.get(q).and_then(|passes| passes.get(&(section, work))).map_or(&[], Vec::as_slice)
    }

    /// What the statements of program `q` write.
    pub fn runs(&self, q: usize) -> Runs {
        self.runs.get(q).cloned().unwrap_or_default()
    }

    /// As [`Self::runs`], by the section of program `q` a run enters, for a run another ini makes of it.
    pub fn entered(&self, q: usize) -> Runs {
        self.entered.get(q).cloned().unwrap_or_default()
    }

    fn hand(&mut self, (programs, reach): (&[&Program], Reach), (q, section): (usize, usize), slots: &[String], (depth, dispatched, seen): (usize, &mut Vec<String>, &mut Handed)) {
        let Some(program) = programs.get(q).filter(|_| seen.insert((q, section, slots.to_vec()))) else { return };
        let carried = |closed: &[u32]| -> Vec<String> { slots.iter().filter(|slot| !closed.iter().any(|&at| program.index.bindings[at as usize] == **slot)).cloned().collect() };
        for pass in &program.index.passes {
            for (_, closed) in pass.anew.iter().filter(|(from, _)| *from == section) {
                for slot in carried(closed).into_iter().filter(|slot| written(slot, pass.work).is_some()) {
                    if pass.work == Work::Dispatch {
                        push(dispatched, &slot);
                    }
                    push(self.passes[q].entry((pass.section, pass.work)).or_default(), &slot);
                }
            }
        }
        if depth == 0 {
            return;
        }
        for handed in &program.index.handed {
            for (_, closed) in handed.anew.iter().filter(|(from, _)| *from == section) {
                if let Some(to) = reach(q, handed.run) {
                    self.hand((programs, reach), to, &carried(closed), (depth - 1, &mut *dispatched, &mut *seen));
                }
            }
        }
    }
}

fn once(slots: impl Iterator<Item = String>) -> Vec<String> {
    let mut out = Vec::new();
    slots.for_each(|slot| push(&mut out, &slot));
    out
}

fn push(into: &mut Vec<String>, slot: &str) {
    if !into.iter().any(|had| had == slot) {
        into.push(slot.to_string());
    }
}

#[cfg(test)]
mod tests;
