// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The first arm of a test whose condition holds, and what a slot two arms of one wrote holds after it. An arm
//! [`xxmi_program::derived::shader_derived`] marked lies under a test of the game's shader, which a draw under it keeps.

use xxmi_program::Stmt;
use xxmi_syntax::Register;
use xxmi_logic::{symbolic::{decided, unknown, Leaf, Sym, Want}, forks::Fork};
use super::{Arms, Machine, Path, Phase};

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

    pub(super) fn joined(&mut self, slot: u32, condition: &Sym, (a, b, before): (Option<Sym>, Option<Sym>, Option<Sym>), wrote: (bool, bool), dressed: Option<(bool, bool)>) -> Option<Sym> {
        if a == b {
            return a;
        }
        let binding = self.binding(slot as usize);
        let sheet = binding.is_some_and(|name| xxmi_syntax::pixel_texture(name).is_some() || xxmi_program::picture_of(name).is_some());
        let bound = binding.is_some();
        let sighted = condition.leaves().any(|leaf| matches!(leaf, Leaf::Sighted(_)));
        if let Some((taken_dresses, _)) = dressed.filter(|(t, p)| sighted && t != p && own(if *t { &a } else { &b })) {
            let side = if taken_dresses { 1.0 } else { 0.0 };
            let told = condition.map(|leaf| if matches!(leaf, Leaf::Sighted(_)) { Leaf::Num(side) } else { *leaf });
            return Some(self.memo.select(&told, &self.resolved(slot, &a), &self.resolved(slot, &b)));
        }
        if self.tells(slot) {
            let unsighted = condition.map(|leaf| if matches!(leaf, Leaf::Sighted(_)) { Leaf::Unknown } else { *leaf });
            return Some(self.memo.either(&unsighted, &self.resolved(slot, &a), &self.resolved(slot, &b)));
        }
        if sighted && !bound {
            if self.answers(slot, condition, [&a, &b, &before]) {
                self.flags.tell(slot, before);
                let told = condition.map(|leaf| if let Leaf::Sighted(colour) = leaf { Leaf::Num(if *colour == 0.0 { 0.0 } else { 1.0 }) } else { *leaf });
                return Some(self.memo.select(&told, &self.resolved(slot, &a), &self.resolved(slot, &b)));
            }
            if matches!(condition.constant(), Some(Leaf::Sighted(_))) {
                return before;
            }
            let unsighted = condition.map(|leaf| if matches!(leaf, Leaf::Sighted(_)) { Leaf::Num(0.0) } else { *leaf });
            let joined = self.memo.select(&unsighted, &self.resolved(slot, &a), &self.resolved(slot, &b));
            return Some(condition.map(|leaf| matches!(leaf, Leaf::Sighted(_))).select(&self.resolved(slot, &before), &joined));
        }
        if sighted && bound && wrote.0 != wrote.1 && !condition.leaves().any(|leaf| *leaf == Leaf::Unknown) {
            let written = if wrote.0 { 1.0 } else { 0.0 };
            let told = condition.map(|leaf| if matches!(leaf, Leaf::Sighted(_)) { Leaf::Num(written) } else { *leaf });
            return Some(self.memo.select(&told, &self.resolved(slot, &a), &self.resolved(slot, &b)));
        }
        let unsighted = sighted.then(|| condition.map(|leaf| if matches!(leaf, Leaf::Sighted(_)) { Leaf::Unknown } else { *leaf }));
        let condition = unsighted.as_ref().unwrap_or(condition);
        // A resource the game may leave empty and textures that disagree need both paths.
        let game = condition.constant() == Some(&Leaf::Unknown);
        let both = wrote.0 && wrote.1;
        let compare = sheet && both || (game || both) && self.picture_sources.contains_key(&slot);
        if bound && !compare && game {
            return if wrote.0 { a } else { b };
        }
        if bound && !compare && !sheet && condition.leaves().any(|leaf| *leaf == Leaf::Unknown) && (pass_wrote(&a) || pass_wrote(&b) || self.takes_written()) {
            let written = if wrote.0 { 1.0 } else { 0.0 };
            let told = condition.map(|leaf| if *leaf == Leaf::Unknown { Leaf::Num(written) } else { *leaf });
            return Some(self.memo.select(&told, &self.resolved(slot, &a), &self.resolved(slot, &b)));
        }
        Some(self.memo.select(condition, &self.resolved(slot, &a), &self.resolved(slot, &b)))
    }

    fn answers(&self, slot: u32, condition: &Sym, values: [&Option<Sym>; 3]) -> bool {
        let open = |leaf: &Leaf| leaf.is_unknown() || matches!(leaf, Leaf::Sighted(colour) if colour.is_nan());
        let numbers = |value: &Option<Sym>| value.as_ref().is_some_and(|value| value.leaves().all(|leaf| matches!(leaf, Leaf::Num(_))));
        !condition.leaves().any(open) && values.into_iter().all(numbers) && !xxmi_program::is_parameter(&self.memo.names()[slot as usize]) && self.flags.reset(slot)
    }

    fn dresses(&self, wrote: &[(u32, Option<Sym>)]) -> bool {
        wrote.iter().any(|(slot, value)| self.binding(*slot as usize).is_some_and(|name| xxmi_syntax::pixel_texture(name).is_some()) && own(value))
    }

    fn stream(&self, slot: u32) -> bool {
        self.binding(slot as usize).is_some_and(|name| matches!(xxmi_syntax::slot(name), Some((Register::Vertex | Register::Index, _))))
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
        let passed = self.undo(mark);
        self.watching.window.join();
        self.left.joined();
        let mut forks = key.as_ref().map(|_| Vec::new());
        self.rejoin_keeping(condition, (taken, passed), &again, forks.as_mut());
        if let (Some(key), Some(forks)) = (key, forks) {
            self.forks.keep(key, forks.into_iter().map(|fork| if holds { fork } else { fork.turned() }).collect());
        }
    }

    pub(super) fn rejoin(&mut self, condition: &Sym, taken: Vec<(u32, Option<Sym>)>, passed: Vec<(u32, Option<Sym>)>) {
        self.rejoin_keeping(condition, (taken, passed), &[], None);
    }

    fn rejoin_keeping(&mut self, condition: &Sym, (mut taken, mut passed): (Wrote, Wrote), again: &[(usize, Side, Side)], mut forks: Option<&mut Vec<Fork<Side>>>) {
        self.stamp += 1;
        let mut written = self.slots.pop().unwrap_or_default();
        written.extend(taken.iter().chain(&passed).map(|(slot, _)| *slot));
        let mut dressed = None;
        // Looked up once per slot written: a chain of thirty arms each setting its own flags is quadratic otherwise.
        taken.sort_unstable_by_key(|(slot, _)| *slot);
        passed.sort_unstable_by_key(|(slot, _)| *slot);
        for &slot in &written {
            if self.stamps[slot as usize] == self.stamp {
                continue;
            }
            self.stamps[slot as usize] = self.stamp;
            let before = self.values[slot as usize].clone();
            let find = |from: &[(u32, Option<Sym>)]| from.binary_search_by_key(&slot, |(s, _)| *s).ok().map(|at| from[at].1.clone());
            let (left, right) = (find(&taken), find(&passed));
            let both_written = left.is_some() && right.is_some();
            let (a, b) = (left.unwrap_or_else(|| before.clone()), right.unwrap_or_else(|| before.clone()));
            let streams = (a != b && self.stream(slot)).then(|| *dressed.get_or_insert_with(|| (self.dresses(&taken), self.dresses(&passed))));
            let begun = again.iter().find(|(cell, ..)| *cell == slot as usize);
            let same = begun.is_some_and(|(_, taken, passed)| a == taken.value && b == passed.value);
            let repeated = both_written && (self.picture_sources.contains_key(&slot) || self.binding(slot as usize).and_then(xxmi_program::picture_of).is_some());
            let wrote = begun.map_or((repeated || a != before, repeated || b != before), |(_, taken, passed)| (taken.wrote || a != taken.value, passed.wrote || b != passed.value));
            let sides = forks.is_some().then(|| (Side { value: a.clone(), wrote: wrote.0 }, Side { value: b.clone(), wrote: wrote.1 }));
            let joined = if self.unread(slot as usize) { Some(unknown()) } else if same { before } else { self.joined(slot, condition, (a, b, before), wrote, streams).map(|joined| self.weigh(slot as usize, joined)) };
            self.flags.met(slot as usize, joined.as_ref());
            self.assign(slot as usize, joined);
            let apart = sides.as_ref().is_some_and(|(taken, passed)| taken.value != passed.value);
            if let Some((forks, sides)) = forks.as_deref_mut().zip(sides).filter(|_| apart || self.values[slot as usize].as_ref().is_some_and(unknowable)) {
                forks.push(self.forks.fork(slot as usize, sides));
            }
        }
        written.clear();
        self.slots.push(written);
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
