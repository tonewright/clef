// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use fx_hash::FxMap;
use xxmi_program::ToggleKind;
use xxmi_logic::{symbolic::{num, Leaf, Want}, Diagram};
use super::super::{Position, When};
use super::{weigh::holds_lost, Machine, Path, Phase};

impl Machine<'_> {
    pub(super) fn pressed(&mut self, fallen: &dyn Fn(usize) -> bool, claimed: &dyn Fn(usize) -> bool) -> FxMap<String, Vec<Position>> {
        self.between();
        let program = self.program;
        let mut out = FxMap::default();
        let mut guards: FxMap<u32, (When, bool)> = FxMap::default();
        let mut runs: FxMap<(usize, usize), (Ran, bool)> = FxMap::default();
        let home = self.at;
        let rests = |slot: usize| matches!(self.values[slot].as_ref().unwrap_or(&self.fallback[slot]).constant(), Some(Leaf::Num(_)));
        let played: Vec<bool> = (0..self.framed.len()).map(|slot| self.framed[slot] && rests(slot)).collect();
        let fallen = |slot: usize| fallen(slot) || played.get(slot).copied().unwrap_or(false);
        let fallen: &dyn Fn(usize) -> bool = &fallen;
        let present = program.section("present");
        let pulses: Vec<(usize, f64)> = program.pulses().into_iter().map(|(slot, at)| (self.cell(slot), at)).collect();
        let mut rested = None;
        self.stands_in(None);
        for (k, key) in program.keys().iter().enumerate() {
            let next = present.filter(|_| key.lists.iter().any(|(slot, _)| pulses.iter().any(|&(cell, _)| cell == self.cell(*slot))));
            let mut positions: Vec<Position> = (0..key.positions())
                .map(|at| {
                    let (guard, lost) = match position_of(&key.conditions, at) {
                        Some(condition) => match guards.get(&condition.0) {
                            Some(known) => known.clone(),
                            None => {
                                let value = self.guard(condition, fallen);
                                let found = (self.memo.region(&value, Want::Taken), self.memo.gave_up() || holds_lost(&value));
                                guards.insert(condition.0, found.clone());
                                found
                            }
                        },
                        None => (Diagram::always(), false),
                    };
                    let ran = self.ran(home, k, at);
                    let ((before, after), wide) = match ran {
                        Some(to) => match runs.get(&to) {
                            Some(known) => known.clone(),
                            None => {
                                let ran = ((self.run_phase(to, Phase::Pre), self.run_phase(to, Phase::Post)), self.memo.gave_up());
                                runs.insert(to, ran.clone());
                                ran
                            }
                        },
                        None => Default::default(),
                    };
                    let sets: Vec<(String, f64)> = key
                        .lists
                        .iter()
                        .filter_map(|(slot, values)| Some((program.index.names[*slot].clone(), xxmi_cycle::entry_at(values, at)?)))
                        .collect();
                    let on_screen = position_of(&key.conditions, at).is_some_and(|condition| {
                        let (mut slots, mut atoms) = (Vec::new(), Vec::new());
                        xxmi_logic::expr::reads(&program.nodes, condition, &mut slots, &mut atoms);
                        slots.into_iter().any(claimed)
                    });
                    if lost || wide {
                        self.work.wide.insert(key.section.clone());
                    }
                    // A toggle's `post` lines run at the press that lets it go, where a hold's run in the one it is told by.
                    let (after, later) = match key.kind {
                        ToggleKind::Toggle => (Vec::new(), after),
                        _ => (after, Vec::new()),
                    };
                    let unsaid = sets.iter().filter(|_| lost).map(|(name, _)| name).chain(later.iter().map(|(name, _)| name)).cloned().collect();
                    let mut position = Position { guard, before, sets, after, groups: Vec::new(), unsaid, on_screen, runs: ran.is_some() };
                    if let Some(at) = next {
                        let rested = rested.get_or_insert_with(|| self.next_frame((home, at), &pulses, &position, true));
                        let moved = self.next_frame((home, at), &pulses, &position, false);
                        let pressed = |name: &String| position.before.iter().chain(&position.after).any(|(had, _)| had == name) || position.sets.iter().any(|(had, _)| had == name);
                        let moved: Vec<_> = moved.into_iter().filter(|written| pressed(&written.0) || !rested.contains(written)).collect();
                        position.after.extend(moved);
                        position.runs |= !position.after.is_empty();
                    }
                    position
                })
                .collect();
            if positions.iter().any(|p| p.runs) {
                let named = self.memo.names();
                let cell = |name: &str| program.index.slots.get(name).copied().or_else(|| named.iter().position(|had| had == name));
                let domain = |name: &str| cell(name).and_then(|cell| self.domains[cell].as_deref());
                for p in &mut positions {
                    let (groups, unsaid) = xxmi_pieces::pieces(named, &domain, (&p.before, &p.sets, &p.after));
                    p.groups = groups;
                    p.unsaid.extend(unsaid);
                    p.unsaid.sort_unstable();
                    p.unsaid.dedup();
                }
            }
            out.insert(key.section.clone(), positions);
        }
        out
    }

    pub(super) fn ran(&self, home: usize, k: usize, at: usize) -> Option<(usize, usize)> {
        let key = &self.program.keys()[k];
        match &self.beside {
            Some(beside) => beside.reach[home].key(home, (k, key), at),
            None => position_of(&key.runs, at).map(|to| (home, to)),
        }
    }

    pub(super) fn list(&mut self, (program, at): (usize, usize), phase: Phase, fresh: bool) -> Vec<usize> {
        let home = std::mem::replace(&mut self.at, program);
        let section = &self.here().sections[at];
        let locals: Vec<usize> = section.locals.iter().map(|&slot| self.cell(slot)).collect();
        for &cell in locals.iter().filter(|_| fresh) {
            self.assign(cell, None);
        }
        let ahead = self.ahead.len();
        self.ahead.extend((phase == Phase::Pre).then(|| super::live::Ahead::Post { q: program, body: &section.body }));
        self.exec(&section.body, phase, &Path::root(), 0);
        self.ahead.truncate(ahead);
        self.at = home;
        locals
    }

    fn next_frame(&mut self, present: (usize, usize), pulses: &[(usize, f64)], position: &Position, rest: bool) -> Vec<(String, super::Sym)> {
        let mark = self.journal.len();
        for &(cell, at) in pulses {
            self.assign(cell, Some(num(at)));
        }
        let names = self.memo.names();
        let sets = position.sets.iter().map(|(name, value)| (name, num(*value)));
        let pressed = position.before.iter().map(|(name, value)| (name, value.clone())).chain(sets).chain(position.after.iter().map(|(name, value)| (name, value.clone())));
        let pressed: Vec<(usize, super::Sym)> = pressed.filter(|_| !rest).filter_map(|(name, value)| Some((names.iter().position(|had| had == name)?, value))).collect();
        for (cell, value) in pressed {
            self.assign(cell, Some(value));
        }
        let start = self.journal.len();
        self.pressing = true;
        let locals = [Phase::Pre, Phase::Post].map(|phase| self.list(present, phase, phase == Phase::Pre));
        self.pressing = false;
        let mut written = self.undo(start);
        let names = self.memo.names();
        let out = written
            .iter()
            .filter(|(cell, _)| names.get(*cell as usize).is_some_and(|name| !name.is_empty()) && !locals.iter().flatten().any(|&local| local == *cell as usize))
            .map(|(cell, value)| (names[*cell as usize].clone(), value.clone().unwrap_or_else(|| num(0.0))))
            .collect();
        written.clear();
        self.spare.push(written);
        let mut undone = self.undo(mark);
        undone.clear();
        self.spare.push(undone);
        out
    }

    fn run_phase(&mut self, to: (usize, usize), phase: Phase) -> Vec<(String, super::Sym)> {
        let mark = self.journal.len();
        self.pressing = true;
        let locals = self.list(to, phase, true);
        self.pressing = false;
        let mut written = self.undo(mark);
        let names = self.memo.names();
        let out = written
            .iter()
            .filter(|(cell, _)| names.get(*cell as usize).is_some_and(|name| !name.is_empty()) && !locals.contains(&(*cell as usize)))
            .map(|(cell, value)| (names[*cell as usize].clone(), value.clone().unwrap_or_else(|| num(0.0))))
            .collect();
        written.clear();
        self.spare.push(written);
        out
    }
}

type Ran = (Vec<(String, super::Sym)>, Vec<(String, super::Sym)>);

fn position_of<T: Copy>(list: &[Option<T>], at: usize) -> Option<T> {
    xxmi_cycle::entry_at(list, at).flatten()
}
