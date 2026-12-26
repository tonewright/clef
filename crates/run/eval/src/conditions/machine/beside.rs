// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use fx_hash::{FxMap, FxSet};

use super::super::super::expr::Value;
use super::super::super::symbolic::Sym;
use crate::{lines_of, shared_binding, shared_variable, Reach};
use super::super::HOME;
use crate::Program;
use xxmi_untold::Unsure;
use super::super::super::Host;
use super::{sets, Machine, Path, Phase};

pub(super) enum Cell {
    Variable { zero: bool, name: Option<String> },
    Binding(String),
}

impl Cell {
    pub(super) fn binding(&self) -> &str {
        match self {
            Cell::Binding(name) => name,
            Cell::Variable { .. } => "",
        }
    }
}

pub(super) struct Parameter {
    pub(super) cell: usize,
    pub(super) name: String,
    pub(super) by: Vec<bool>,
}

pub(super) fn parameters(own: &Program, beside: Option<&Beside<'_>>) -> Vec<Parameter> {
    let alone = [own];
    let programs = beside.map_or(&alone[..], |b| b.programs);
    let past = own.index.names.len() + own.index.bindings.len();
    let extra = beside.into_iter().flat_map(|b| b.extra.iter().enumerate()).filter_map(|(at, cell)| match cell {
        Cell::Variable { name: Some(name), .. } => Some((past + at, name)),
        _ => None,
    });
    let cells = own.index.names.iter().enumerate().chain(extra);
    let by = |name: &String| programs.iter().map(|program| program.index.slots.contains_key(name)).collect();
    cells.filter_map(|(cell, name)| Some(Parameter { cell, name: crate::parameter_of(name)?.to_string(), by: by(name) })).collect()
}

pub(super) fn across<'a>(own: &'a Program, extra: &'a [Cell]) -> Vec<&'a str> {
    own.index.bindings.iter().map(String::as_str).chain(extra.iter().map(Cell::binding)).collect()
}

pub(crate) struct Beside<'a> {
    pub(super) programs: &'a [&'a Program],
    pub(super) home: usize,
    pub(super) reach: &'a [Reach],
    pub(super) atoms: Vec<Vec<Vec<Value>>>,
    pub(super) sets: Vec<sets::Sets>,
    pub(super) held: sets::Held,
    pub(super) cells: Vec<Vec<usize>>,
    pub(super) lines: Vec<Vec<usize>>,
    pub(super) extra: Vec<Cell>,
    pub(super) past: FxSet<usize>,
    pub(super) declared: FxSet<usize>,
    pub(super) unsure: Unsure,
    variables: FxMap<String, usize>,
    away: Vec<bool>,
}

impl<'a> Beside<'a> {
    pub(crate) fn of(programs: &'a [&'a Program], hosts: &[&dyn Host], reach: &'a [Reach], home: usize, pins: Option<&crate::filters::Pins>) -> Option<Self> {
        if reach[home].is_empty() {
            return None;
        }
        let away = away(reach, home);
        if !away.contains(&true) {
            return None;
        }
        let own = programs[home];
        let (names, bindings) = (own.index.names.len(), own.index.bindings.len());
        let mut variables: FxMap<String, usize> = (0..names).filter_map(|slot| Some((shared_variable(own, slot)?.to_string(), slot))).collect();
        let mut bound: FxMap<String, usize> = (0..bindings).map(|at| (shared_binding(own, at), names + at)).collect();
        let mut extra: Vec<Cell> = Vec::new();
        let fresh = |extra: &mut Vec<Cell>, cell: Cell| {
            extra.push(cell);
            names + bindings + extra.len() - 1
        };
        let mut cells = vec![Vec::new(); programs.len()];
        let (mut past, mut declared) = (FxSet::default(), FxSet::default());
        cells[home] = (0..names + bindings).collect();
        for (q, program) in programs.iter().enumerate().filter(|(q, _)| away[*q]) {
            for slot in 0..program.index.names.len() {
                let zero = program.zero[slot];
                let cell = match shared_variable(program, slot) {
                    Some(name) => *variables.entry(name.to_string()).or_insert_with(|| fresh(&mut extra, Cell::Variable { zero: false, name: Some(name.to_string()) })),
                    None => fresh(&mut extra, Cell::Variable { zero, name: None }),
                };
                if let Some(Cell::Variable { zero: shared, .. }) = cell.checked_sub(names + bindings).map(|at| &mut extra[at]) {
                    *shared |= zero;
                }
                if zero {
                    declared.insert(cell);
                }
                if program.written_past_constants[slot] {
                    past.insert(cell);
                }
                cells[q].push(cell);
            }
            for at in 0..program.index.bindings.len() {
                let name = shared_binding(program, at);
                let cell = *bound.entry(name.clone()).or_insert_with(|| fresh(&mut extra, Cell::Binding(name)));
                cells[q].push(cell);
            }
        }
        let place = |q: usize, at: usize| match (cells[q].get(at), at.checked_sub(programs[q].index.names.len())) {
            (Some(&cell), _) => Some(cell),
            (None, Some(at)) => bound.get(&shared_binding(programs[q], at)).copied(),
            (None, None) => variables.get(shared_variable(programs[q], at)?).copied(),
        };
        let unsure = Unsure::of(programs, reach, home, &place);
        let atoms = programs.iter().zip(hosts).zip(&away).map(|((program, host), &away)| match away {
            true => crate::filters::entry_sets_pinned(program, *host, own, pins),
            false => Vec::new(),
        });
        let mut held = Vec::new();
        let across = across(own, &extra);
        let applied: Vec<_> = crate::applied(&across).collect();
        let sets: Vec<sets::Sets> = programs
            .iter()
            .zip(hosts)
            .zip(&away)
            .map(|((program, host), &away)| {
                if !away {
                    return Default::default();
                }
                let (sets, theirs) = sets::sets(program, *host, (&across, &applied), names);
                held.extend(theirs);
                sets
            })
            .collect();
        let lines = programs.iter().zip(&away).map(|(program, &away)| if away { lines_of(program) } else { Vec::new() }).collect();
        Some(Self { programs, home, reach, atoms: atoms.collect(), sets, held, cells, lines, extra, past, declared, unsure, variables, away })
    }

    pub(super) fn variable(&self, name: &str) -> Option<usize> {
        self.variables.get(name).copied()
    }

    pub(super) fn away(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.programs.len()).filter(|&q| self.away[q])
    }

    pub(super) fn beyond(&self) -> Vec<String> {
        self.extra.iter().map(|cell| cell.binding().to_string()).collect()
    }

    pub(super) fn named(&self) -> impl Iterator<Item = &str> + '_ {
        self.extra.iter().map(|cell| match cell {
            Cell::Variable { name: Some(name), .. } => name.as_str(),
            _ => "",
        })
    }
}

pub(crate) fn away(reach: &[Reach], home: usize) -> Vec<bool> {
    let mut away = vec![false; reach.len()];
    let mut next = vec![home];
    while let Some(p) = next.pop() {
        for q in reach[p].reached() {
            if q != home && !away[q] {
                away[q] = true;
                next.push(q);
            }
        }
    }
    away
}

impl<'a> Machine<'a> {
    pub(super) fn leave(&mut self, id: usize, (path, depth): (&Path, usize), part: Option<Phase>) -> bool {
        let Some((program, at)) = self.beside.as_ref().and_then(|b| b.reach[self.at].runs.get(&id).copied()) else { return false };
        if self.passing(id) {
            self.take(id, path, super::shots::Taken::Run);
        }
        if part != Some(Phase::Post) {
            self.take_away(id, path, super::shots::Taken::Run);
        }
        let back = self.at;
        if self.home() && !self.pressing {
            self.left.went(self.row * self.program.index.statements + self.top, back);
        }
        self.at = program;
        self.call_away(at, path, depth, part);
        self.after_run(Some(at), id);
        self.at = back;
        true
    }

    pub(super) fn constants(&mut self, root: &Path) {
        let home = self.at;
        let order: Vec<usize> = match &self.beside {
            Some(b) => (0..b.programs.len()).filter(|&q| q == home || !b.cells[q].is_empty()).collect(),
            None => vec![home],
        };
        for q in order {
            self.at = q;
            let Some(at) = self.here().section("constants") else { continue };
            if q == home {
                self.row = self.program.index.entries[at].unwrap_or(0);
            }
            self.resting_away = q != home;
            self.call(at, root, 0);
            self.flags.end(&mut self.values);
        }
        (self.at, self.resting_away) = (home, false);
    }

    pub(super) fn presents_away(&mut self) {
        let home = self.at;
        let Some(b) = &self.beside else { return };
        let order: Vec<usize> = (0..b.programs.len()).filter(|&q| q != home && !b.cells[q].is_empty()).collect();
        let entered = (self.row, self.top, self.parted);
        (self.row, self.top, self.parted) = (self.program.index.rows, 0, false);
        self.resting_away = true;
        self.atom_set = 0;
        for q in order {
            self.at = q;
            if let Some(at) = self.here().section("present") {
                self.enter();
                self.call(at, &Path::root(), 0);
                self.flags.end(&mut self.values);
            }
        }
        (self.at, self.row, self.top, self.parted) = (home, entered.0, entered.1, entered.2);
        self.resting_away = false;
    }

    pub(super) fn shot_at(&self, id: usize) -> (usize, u32, u32) {
        match &self.beside {
            Some(b) if b.home != self.at => (self.row * self.program.index.statements + self.top, self.at as u32, b.lines[self.at][id] as u32),
            _ => (self.row * self.program.index.statements + id, HOME, HOME),
        }
    }

    pub(super) fn home(&self) -> bool {
        self.beside.as_ref().is_none_or(|b| b.home == self.at)
    }

    pub(super) fn here(&self) -> &'a Program {
        match &self.beside {
            Some(b) if b.home != self.at => b.programs[self.at],
            _ => self.program,
        }
    }

    pub(super) fn cell(&self, slot: usize) -> usize {
        match &self.beside {
            Some(b) if b.home != self.at => b.cells[self.at][slot],
            _ => slot,
        }
    }

    pub(super) fn parameter(&self, atom: usize) -> Option<usize> {
        let slot = (*self.watching.read_back.get(self.at)?.get(atom)?)?;
        Some(self.cell(slot))
    }

    pub(super) fn read_back(&self, atom: usize) -> Option<Sym> {
        self.parameter(atom).map(|cell| self.resolved(cell as u32, &self.values[cell]))
    }

    pub(super) fn sets_here(&self) -> &sets::Sets {
        match &self.beside {
            Some(b) if b.home != self.at => &b.sets[self.at],
            _ => &self.sets,
        }
    }

    pub(super) fn atoms(&self) -> &[Value] {
        match &self.beside {
            Some(b) if b.home != self.at => &b.atoms[self.at][self.atom_set.min(b.atoms[self.at].len() - 1)],
            _ => &self.atom_sets[self.atom_set],
        }
    }

    pub(super) fn binding(&self, cell: usize) -> Option<&str> {
        let (names, bindings) = (self.program.index.names.len(), &self.program.index.bindings);
        match cell.checked_sub(names) {
            None => None,
            Some(at) if at < bindings.len() => Some(&bindings[at]),
            Some(at) => match self.beside.as_ref()?.extra.get(at - bindings.len())? {
                Cell::Binding(name) => Some(name),
                Cell::Variable { .. } => None,
            },
        }
    }
}
