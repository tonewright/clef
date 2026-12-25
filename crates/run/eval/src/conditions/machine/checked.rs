// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A `checktextureoverride` run as the loader runs it: the game's texture at the slot
//! an identity, each identity's sections run under it, what an identity decided unknown once its draw is done, and a
//! sheet its own identity decides a swap table.

use std::sync::Arc;

use fx_hash::FxMap;
use xxmi_logic::beside::{fixed_where, one_beside};
use xxmi_logic::{Compare, Diagram};
use xxmi_program::{identity, is_identity, Range};

use super::super::super::symbolic::{unknown, Leaf, Sym, Want};
use super::super::super::DEPTH;
use super::super::swapped::Swaps;
use super::super::{cell_of, game_slot, is_game, Holding, Shot, When};
use crate::Program;
use super::{Machine, Path, Phase};

#[derive(Default)]
pub(super) struct Checking {
    pub(super) depth: u32,
    target: Option<usize>,
    this: Option<usize>,
    entry: Option<Range>,
    identified: bool,
    named: FxMap<(usize, u32), Sym>,
}

type Shots = FxMap<(usize, u32, u32), Vec<(u32, Shot)>>;

impl Machine<'_> {
    pub(super) fn entered(&mut self, at: usize, root: &Path) {
        self.checks.entry = self.program.sections[at].range();
        self.call(at, root, 0);
        self.forget_identities();
    }

    pub(super) fn decides(&self, slot: usize) -> bool {
        self.checks.depth == 0 || (self.home() && self.program.checks.decides(slot))
    }

    pub(super) fn check(&mut self, target: u32, phase: Phase, path: &Path, depth: usize) {
        self.left.checked();
        if self.checks.depth > 0 || !self.home() || depth >= DEPTH {
            return;
        }
        let cell = self.cell(self.program.index.names.len() + target as usize);
        let value = self.resolved(cell as u32, &self.values[cell]);
        let Some((slot, still)) = still_game(&value) else { return };
        let Some(binding) = self.program.index.bindings.get(slot) else { return };
        let admitted = self.program.checks.admitted(self.program, self.checks.entry);
        if admitted.is_empty() {
            return;
        }
        let name = identity(binding);
        let named = &mut self.checks.named;
        let mut arm = |of: u32| {
            let is = named.entry((slot, of)).or_insert_with(|| Diagram::compare(&name, Compare::Eq, of as i32).map(|is| Leaf::Num(f64::from(u8::from(*is)))));
            if still.is_always() { is.clone() } else { is.apply(&still, |is, still| if *still { *is } else { Leaf::Num(0.0) }) }
        };
        let arms: Vec<(Sym, Vec<usize>)> = admitted.into_iter().map(|(of, sections)| (arm(of), sections)).collect();
        self.checks.identified = true;
        self.checks.depth += 1;
        self.checks.target = xxmi_syntax::pixel_texture(binding).map(|_| cell);
        self.checked(&arms, phase, path, depth);
        self.checks.depth -= 1;
    }

    fn checked(&mut self, arms: &[(Sym, Vec<usize>)], phase: Phase, path: &Path, depth: usize) {
        let Some(((condition, sections), rest)) = arms.split_first() else { return };
        let mark = self.journal.len();
        let within = Path::within(path, condition, Want::Taken);
        self.watching.window.split();
        self.left.parted();
        for &at in sections {
            let reached = self.reached[at];
            self.checks.this = self.checks.target.filter(|_| self.program.checks.draws_this(at));
            self.call_part(at, &within, depth + 1, Some(phase));
            self.checks.this = None;
            self.reached[at] = reached;
        }
        let taken = self.undo(mark);
        self.watching.window.next_arm();
        self.left.other_way();
        self.checked(rest, phase, &Path::within(path, condition, Want::Passed), depth);
        let passed = self.undo(mark);
        self.watching.window.join();
        self.left.joined();
        self.rejoin(condition, taken, passed);
    }

    pub(super) fn target_of(&self, binding: u32) -> Option<usize> {
        match self.here().index.this == Some(binding) {
            true => self.checks.this,
            false => Some(self.cell(self.here().index.names.len() + binding as usize)).filter(|&cell| self.binds_here(cell)),
        }
    }

    fn binds_here(&self, cell: usize) -> bool {
        self.checks.depth == 0 || self.binding(cell).is_some_and(|name| self.program.own_resource(name))
    }

    fn forget_identities(&mut self) {
        if !std::mem::take(&mut self.checks.identified) && !self.program.checks.swaps() {
            return;
        }
        let mut written: Vec<usize> = self.journal.iter().map(|&(slot, _)| slot as usize).collect();
        written.sort_unstable();
        written.dedup();
        for slot in written {
            let held = |value: &Sym| self.program.checks.held(slot) && value.leaves().any(|leaf| matches!(*leaf, Leaf::Num(n) if is_game(n) && cell_of(n).is_none()));
            if !self.engine.holds(slot) && self.values[slot].as_ref().is_some_and(|value| identified(value) || held(value)) {
                self.assign(slot, Some(unknown()));
            }
        }
    }
}

fn still_game(value: &Sym) -> Option<(usize, When)> {
    let slot = |leaf: &Leaf| match leaf {
        Leaf::Num(held) => Some(game_slot(*held)),
        _ => None,
    };
    let held: Vec<Option<usize>> = value.leaves().map(slot).collect::<Option<_>>()?;
    let mut games = held.into_iter().flatten();
    let first = games.next()?;
    games.all(|at| at == first).then(|| (first, value.map(|leaf| slot(leaf) == Some(Some(first)))))
}

pub(super) fn identified<T>(value: &Diagram<T>) -> bool {
    value.support().iter().any(|name| is_identity(name))
}

pub(super) fn unnamed(program: &Program, ran: &mut FxMap<usize, When>, shots: &mut Shots) -> Swaps {
    let (index, mut swaps) = (&program.index, Swaps { hashes: program.checks.named().to_vec(), tables: Vec::new() });
    if program.checks.named().is_empty() {
        return swaps;
    }
    let statements = index.statements.max(1);
    for (at, when) in ran.iter_mut().filter(|(_, when)| identified(when)) {
        *when = match index.draws.get(at % statements).copied().unwrap_or(false) {
            true => when.exists(is_identity),
            false => fixed_where(when, is_identity, 0),
        };
    }
    let mut interned: FxMap<(u32, Vec<Leaf>), u32> = FxMap::default();
    let mut made: FxMap<Holding, Holding> = FxMap::default();
    for (_, (path, bound)) in shots.values_mut().flatten() {
        if identified(path) {
            *path = path.exists(is_identity);
        }
        if !bound.iter().any(|(_, value)| identified(value)) {
            continue;
        }
        let mut read = |(slot, value): &(u32, Sym)| {
            if !identified(value) {
                return (*slot, value.clone());
            }
            let named = index.bindings.get(*slot as usize).filter(|name| xxmi_syntax::pixel_texture(name).is_some());
            let table = named.and_then(|name| swapped((*slot, value), &identity(name), &mut swaps, &mut interned));
            (*slot, table.unwrap_or_else(|| fixed_where(value, is_identity, 0)))
        };
        *bound = Arc::clone(made.entry(Arc::clone(bound)).or_insert_with(|| bound.iter().map(&mut read).collect()));
    }
    swaps
}

fn swapped((slot, value): (u32, &Sym), own: &str, swaps: &mut Swaps, interned: &mut FxMap<(u32, Vec<Leaf>), u32>) -> Option<Sym> {
    let other = |name: &str| is_identity(name) && name != own;
    let others = value.support().into_iter().any(other);
    if others && !value.support().contains(&own) {
        return None;
    }
    let first = fixed_where(value, is_identity, 0).map(|leaf| vec![*leaf]);
    let game = |leaf: &Leaf| matches!(leaf, Leaf::Num(n) if is_game(*n));
    let value = &if others { one_beside(value, other, swaps.hashes.len() as i32).map(|(none, one)| one.filter(|_| game(none)).unwrap_or(*none)) } else { value.clone() };
    let rows = (1..=swaps.hashes.len() as i32).fold(first, |rows, k| rows.apply(&value.fixed(own, k), |row, leaf| row.iter().copied().chain([*leaf]).collect()));
    let mut cut: FxMap<&Vec<Leaf>, u32> = FxMap::default();
    for row in rows.leaves().filter(|row| row.iter().any(|leaf| *leaf != row[0])) {
        let next = swaps.tables.len() as u32;
        let at = *interned.entry((slot, row.clone())).or_insert_with(|| {
            swaps.tables.push((slot, row.clone()));
            next
        });
        cut.insert(row, at);
    }
    Some(rows.map(|row| cut.get(row).map_or(row[0], |&at| Swaps::cut(at))))
}
