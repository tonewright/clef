// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The first arm of a test whose condition holds, and what a slot two arms of one wrote holds after it. An arm
//! [`xxmi_program::derived::shader_derived`] marked lies under a test of the game's shader, which a draw under it keeps.

use xxmi_program::Stmt;
use xxmi_syntax::Register;
use xxmi_logic::{symbolic::{decided, unknown, Leaf, Sym, Want}, forks::Fork};
use super::{Arms, Machine, Path, Phase};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Role { Variable, Stream, Texture, Filter, Source, Capture, Other }

pub(super) fn role(binding: Option<&str>) -> Role {
    let Some(name) = binding else { return Role::Variable };
    match xxmi_syntax::slot(name) {
        Some((Register::Vertex | Register::Index, _)) => Role::Stream,
        Some((Register::Texture(xxmi_syntax::Stage::Pixel), Some(_))) => Role::Texture,
        _ if xxmi_program::picture_of(name).is_some() => Role::Filter,
        _ => Role::Other,
    }
}

type Wrote = Vec<(u32, Option<Sym>)>;

#[derive(Debug, Clone, Default)]
pub(super) struct Side {
    value: Option<Sym>,
    wrote: bool,
}

impl<'a> Machine<'a> {
    pub(super) fn branch(&mut self, arms: &'a Arms, phase: Phase, path: &Path, depth: usize) {
        let under = self.left.under();
        self.branched(arms, phase, path, depth);
        self.left.out_to(under);
    }

    fn branched(&mut self, arms: &'a Arms, phase: Phase, path: &Path, depth: usize) {
        for (at, (condition, body)) in arms.iter().enumerate() {
            let Some(condition) = condition else { return self.exec(body, phase, path, depth) };
            self.left.tested((self.at, *condition), self.program.index.record(self.row, self.top));
            let value = self.tested(*condition);
            if self.click.is_some() {
                self.met(*condition, &value);
            }
            let marked = u32::from(self.here().unreached.get(condition.0 as usize) == Some(&true));
            match decided(&value) {
                Some(true) => return self.arm(marked, body, phase, path, depth),
                Some(false) => continue,
                None => match self.memo.reached_side(&value, || path.when(&self.memo)) {
                    Some(true) => return self.arm(marked, body, phase, path, depth),
                    Some(false) => continue,
                    None => return self.split(&arms[at..], &value, marked, phase, path, depth),
                },
            }
        }
    }

    pub(super) fn arm(&mut self, marked: u32, body: &'a [Stmt], phase: Phase, path: &Path, depth: usize) {
        self.under += marked;
        self.exec(body, phase, path, depth);
        self.under -= marked;
    }

    fn joined(&mut self, slot: u32, condition: &Sym, (a, b, before): (&Option<Sym>, &Option<Sym>, &Option<Sym>), wrote: (bool, bool), dressed: Option<(bool, bool)>) -> Option<Sym> {
        let role = self.roles[slot as usize];
        let sheet = matches!(role, Role::Texture | Role::Filter);
        let bound = role != Role::Variable;
        let sighted = condition.leaves().any(|leaf| matches!(leaf, Leaf::Sighted(_)));
        if let Some((taken_dresses, _)) = dressed.filter(|(t, p)| sighted && t != p && own(if *t { a } else { b })) {
            let side = if taken_dresses { 1.0 } else { 0.0 };
            let told = condition.map(|leaf| if matches!(leaf, Leaf::Sighted(_)) { Leaf::Num(side) } else { *leaf });
            return Some(self.memo.select(&told, self.value_at(slot, a), self.value_at(slot, b)));
        }
        if self.tells(slot) {
            let unsighted = condition.map(|leaf| if matches!(leaf, Leaf::Sighted(_)) { Leaf::Unknown } else { *leaf });
            return Some(self.memo.either(&unsighted, self.value_at(slot, a), self.value_at(slot, b)));
        }
        if sighted && !bound {
            if self.answers(slot, condition, [a, b, before]) {
                self.flags.tell(slot, before.clone());
                let told = condition.map(|leaf| if let Leaf::Sighted(colour) = leaf { Leaf::Num(if *colour == 0.0 { 0.0 } else { 1.0 }) } else { *leaf });
                return Some(self.memo.select(&told, self.value_at(slot, a), self.value_at(slot, b)));
            }
            if matches!(condition.constant(), Some(Leaf::Sighted(_))) {
                return before.clone();
            }
            let unsighted = condition.map(|leaf| if matches!(leaf, Leaf::Sighted(_)) { Leaf::Num(0.0) } else { *leaf });
            let joined = self.memo.select(&unsighted, self.value_at(slot, a), self.value_at(slot, b));
            return Some(condition.map(|leaf| matches!(leaf, Leaf::Sighted(_))).select(self.value_at(slot, before), &joined));
        }
        if sighted && bound && wrote.0 != wrote.1 && !condition.leaves().any(|leaf| *leaf == Leaf::Unknown) {
            let written = if wrote.0 { 1.0 } else { 0.0 };
            let told = condition.map(|leaf| if matches!(leaf, Leaf::Sighted(_)) { Leaf::Num(written) } else { *leaf });
            return Some(self.memo.select(&told, self.value_at(slot, a), self.value_at(slot, b)));
        }
        let unsighted = sighted.then(|| condition.map(|leaf| if matches!(leaf, Leaf::Sighted(_)) { Leaf::Unknown } else { *leaf }));
        let condition = unsighted.as_ref().unwrap_or(condition);
        // A resource the game may leave empty and textures that disagree need both paths.
        let game = condition.constant() == Some(&Leaf::Unknown);
        let both = wrote.0 && wrote.1;
        let compare = sheet && both || (game || both) && matches!(role, Role::Source | Role::Capture);
        if bound && !compare && game {
            return if wrote.0 { a } else { b }.clone();
        }
        if bound && !compare && !sheet && condition.leaves().any(|leaf| *leaf == Leaf::Unknown) && (pass_wrote(a) || pass_wrote(b) || self.takes_written()) {
            let written = if wrote.0 { 1.0 } else { 0.0 };
            let told = condition.map(|leaf| if *leaf == Leaf::Unknown { Leaf::Num(written) } else { *leaf });
            return Some(self.memo.select(&told, self.value_at(slot, a), self.value_at(slot, b)));
        }
        Some(self.memo.select(condition, self.value_at(slot, a), self.value_at(slot, b)))
    }

    fn answers(&self, slot: u32, condition: &Sym, values: [&Option<Sym>; 3]) -> bool {
        let open = |leaf: &Leaf| leaf.is_unknown() || matches!(leaf, Leaf::Sighted(colour) if colour.is_nan());
        let numbers = |value: &Option<Sym>| value.as_ref().is_some_and(|value| value.leaves().all(|leaf| matches!(leaf, Leaf::Num(_))));
        !condition.leaves().any(open) && values.into_iter().all(numbers) && !xxmi_program::is_parameter(&self.memo.names()[slot as usize]) && self.flags.reset(slot)
    }

    fn dresses(&self, wrote: &[(u32, Option<Sym>)]) -> bool {
        wrote.iter().any(|(slot, value)| self.roles[*slot as usize] == Role::Texture && own(value))
    }

    // The one read of the switch, so a run that answered without it is known to read the same either way.
    fn takes_written(&mut self) -> bool {
        self.met_written = true;
        self.takes_written
    }

    pub(super) fn split(&mut self, arms: &'a Arms, condition: &Sym, marked: u32, phase: Phase, path: &Path, depth: usize) {
        let key = arms[0].0.filter(|_| unknowable(condition)).and_then(|expr| self.forks.key(&self.here().nodes, expr, &|slot| self.cell(slot as usize)));
        if let Some(holds) = key.as_ref().and_then(|(key, holds)| Some(self.forks.known(key)? == *holds)) {
            return match holds {
                true => self.arm(marked, &arms[0].1, phase, path, depth),
                false => self.branch(&arms[1..], phase, path, depth),
            };
        }
        let holds = key.as_ref().is_none_or(|(_, holds)| *holds);
        let key = key.map(|(key, _)| key);
        let turned = |(cell, taken, passed)| if holds { (cell, taken, passed) } else { (cell, passed, taken) };
        let again: Vec<_> = key.as_ref().map(|key| self.forks.again(key)).unwrap_or_default().into_iter().map(turned).collect();
        let split = key.is_some();
        let mark = self.journal.len();
        self.watching.window.split();
        self.left.parted();
        again.iter().for_each(|(slot, taken, _)| self.assign(*slot, taken.value.clone()));
        key.into_iter().for_each(|key| self.forks.enter(key, holds));
        self.arm(marked, &arms[0].1, phase, &Path::within(path, condition, Want::Taken), depth);
        let key = if split { self.forks.leave() } else { None };
        let taken = self.undo(mark);
        self.watching.window.next_arm();
        self.left.other_way();
        again.iter().for_each(|(slot, _, passed)| self.assign(*slot, passed.value.clone()));
        self.work.down();
        key.into_iter().for_each(|key| self.forks.enter(key, !holds));
        self.branch(&arms[1..], phase, &Path::within(path, condition, Want::Passed), depth);
        let key = if split { self.forks.leave() } else { None };
        self.work.up();
        let mut forks = key.as_ref().map(|_| Vec::new());
        self.rejoin(condition, mark, taken, &again, forks.as_mut());
        if let (Some(key), Some(forks)) = (key, forks) {
            self.forks.keep(key, forks.into_iter().map(|fork| if holds { fork } else { fork.turned() }).collect());
        }
    }

    pub(super) fn rejoin(&mut self, condition: &Sym, mark: usize, mut taken: Wrote, again: &[(usize, Side, Side)], mut forks: Option<&mut Vec<Fork<Side>>>) {
        let mut passed = self.undo(mark);
        self.watching.window.join();
        self.left.joined();
        // Undo returns one entry per cell in first-write order. Consume the opposite index once
        // so a cell written on both paths keeps its first place and is joined only once.
        for (at, &(slot, _)) in passed.iter().enumerate() {
            self.write_index[slot as usize] = at as u32 + 1;
        }
        let mut dressed = None;
        for (at, &(slot, ref value)) in taken.iter().chain(&passed).enumerate() {
            let from = std::mem::take(&mut self.write_index[slot as usize]);
            let left = at < taken.len();
            if !left && from == 0 {
                continue;
            }
            let before = self.values[slot as usize].clone();
            let a = if left { value } else { &before };
            let b = if from == 0 { &before } else { &passed[from as usize - 1].1 };
            let equal = a == b;
            let streams = (!equal && self.roles[slot as usize] == Role::Stream).then(|| *dressed.get_or_insert_with(|| (self.dresses(&taken), self.dresses(&passed))));
            // Both arms restore the saved cells first. Undo keeps that prefix in first-write order.
            let begun = again.get(at);
            debug_assert!(begun.is_none_or(|(cell, ..)| *cell == slot as usize));
            let same = begun.is_some_and(|(_, taken, passed)| a == &taken.value && b == &passed.value);
            let repeated = left && from != 0 && matches!(self.roles[slot as usize], Role::Source | Role::Capture | Role::Filter);
            let wrote = begun.map_or_else(|| (repeated || left && a != &before, repeated || from != 0 && b != &before),
                |(_, taken, passed)| (taken.wrote || a != &taken.value, passed.wrote || b != &passed.value));
            let joined = if self.unread(slot as usize) { Some(unknown()) } else if same { before.clone() } else {
                let value = if equal { a.clone() } else { self.joined(slot, condition, (a, b, &before), wrote, streams) };
                value.map(|joined| self.weigh(slot as usize, joined))
            };
            self.flags.met(slot as usize, joined.as_ref());
            self.assign(slot as usize, joined);
            if let Some(forks) = forks.as_deref_mut().filter(|_| !equal || self.values[slot as usize].as_ref().is_some_and(unknowable)) {
                forks.push(self.forks.fork(slot as usize, (Side { value: a.clone(), wrote: wrote.0 }, Side { value: b.clone(), wrote: wrote.1 })));
            }
        }
        taken.clear();
        passed.clear();
        self.spare.push(taken);
        self.spare.push(passed);
    }
}

fn unknowable(value: &Sym) -> bool {
    value.leaves().any(|leaf| leaf.modelled().is_unknown())
}

fn pass_wrote(value: &Option<Sym>) -> bool {
    value.as_ref().is_some_and(|value| value.leaves().any(|leaf| matches!(*leaf, Leaf::Num(n) if super::super::writer(n).is_some())))
}

fn own(value: &Option<Sym>) -> bool {
    value.as_ref().is_some_and(|value| value.leaves().all(|leaf| matches!(*leaf, Leaf::Num(n) if xxmi_bound::standing(n).is_some())))
}
