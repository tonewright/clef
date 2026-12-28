// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_syntax::Work;

use crate::program::{Source, Stmt};
use super::OPEN;

pub(super) type Bound = Vec<(u32, u32)>;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Held {
    Written { draw: bool, dispatch: bool },
    Resource,
    Other,
}

#[derive(Clone, Default)]
pub(super) struct Reached {
    pub(super) marked: Bound,
    pub(super) drawn: Bound,
    pub(super) through: Vec<u32>,
    pub(super) draws: bool,
    pub(super) entered: Entered,
    pub(super) leaves: [Left; 2],
}

#[derive(Clone, Default, PartialEq)]
pub(super) struct Left {
    pub(super) binds: Bound,
    pub(super) closed: u64,
}

pub(super) fn union(into: &mut Bound, more: Bound) -> bool {
    let before = into.len();
    for one in more {
        if !into.contains(&one) {
            into.push(one);
        }
    }
    into.len() != before
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Owner {
    Pass(usize, Work),
    Draw,
    Handed(usize),
}

pub(super) type Entered = Vec<(Owner, u64)>;

pub(super) fn enter(into: &mut Entered, owner: Owner, closed: u64) -> bool {
    match into.iter_mut().find(|(had, _)| *had == owner) {
        Some((_, had)) => {
            let changed = *had & closed != *had;
            *had &= closed;
            changed
        }
        None => {
            into.push((owner, closed));
            true
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Bind {
    slot: u32,
    resource: u32,
    called: bool,
    nested: bool,
}

#[derive(Clone)]
struct Way {
    binds: Vec<Bind>,
    open: u64,
}

impl Way {
    fn own(&self) -> impl Iterator<Item = Bind> + '_ {
        self.binds.iter().copied().filter(|bind| !bind.nested)
    }
}

pub(super) struct Seen<'a> {
    pub(super) computes: &'a dyn Fn(Option<usize>, usize) -> bool,
    pub(super) away: &'a dyn Fn(usize) -> bool,
    pub(super) held: &'a [Held],
    pub(super) custom: &'a [bool],
    pub(super) open: &'a [u32],
    pub(super) all: u64,
    pub(super) drawing: bool,
}

impl Seen<'_> {
    fn writes(&self, slot: u32, work: Work) -> bool {
        match self.held.get(slot as usize) {
            Some(Held::Written { draw, dispatch }) => if work == Work::Draw { *draw } else { *dispatch },
            _ => false,
        }
    }

    fn written(&self, bound: &[Bind], work: Work) -> Bound {
        bound.iter().filter(|bind| !bind.nested && self.writes(bind.slot, work)).map(|bind| (bind.slot, bind.resource)).collect()
    }

    fn slot(&self, at: u32) -> bool {
        matches!(self.held.get(at as usize), Some(Held::Written { .. }))
    }

    fn resource(&self, at: u32) -> bool {
        self.held.get(at as usize) == Some(&Held::Resource)
    }

    fn entering(&self, inherited: &Bound) -> Way {
        let binds = inherited.iter().map(|&(slot, resource)| Bind { slot, resource, called: true, nested: false }).collect();
        Way { binds, open: self.all }
    }

    fn left(&self, way: &Way) -> Left {
        Left { binds: way.binds.iter().filter(|bind| !bind.called).map(|bind| (bind.slot, bind.resource)).collect(), closed: self.closed(way) }
    }

    fn bit(&self, slot: u32) -> u64 {
        self.open.iter().position(|&open| open == slot).filter(|&at| at < OPEN).map_or(0, |at| 1 << at)
    }

    fn closed(&self, way: &Way) -> u64 {
        self.all & !way.open
    }

    pub(super) fn slots(&self, closed: u64) -> Vec<u32> {
        self.open.iter().take(OPEN).enumerate().filter(|&(at, _)| closed & (1 << at) != 0).map(|(_, &slot)| slot).collect()
    }
}

pub(super) struct Walk<'a> {
    pub(super) seen: &'a Seen<'a>,
    pub(super) reached: &'a [Reached],
    pub(super) at: usize,
    pub(super) insert: bool,
    pub(super) track: bool,
    pub(super) post: bool,
    pub(super) calls: Vec<(usize, Bound)>,
    pub(super) marked: Bound,
    pub(super) drawn: Bound,
    pub(super) own: Bound,
    pub(super) through: Vec<u32>,
    pub(super) dispatched: Bound,
    pub(super) draws: bool,
    pub(super) entered: Entered,
    pub(super) handed: Vec<(usize, Bound)>,
}

impl<'a> Walk<'a> {
    pub(super) fn new(seen: &'a Seen<'a>, reached: &'a [Reached], (at, insert, track): (usize, bool, bool)) -> Self {
        let (marked, drawn, own, dispatched) = (Bound::new(), Bound::new(), Bound::new(), Bound::new());
        Walk { seen, reached, at, insert, track, post: false, calls: Vec::new(), marked, drawn, own, through: Vec::new(), dispatched, draws: false, entered: Vec::new(), handed: Vec::new() }
    }

    pub(super) fn run(&mut self, body: &mut Vec<Stmt>, inherited: &Bound) -> [Left; 2] {
        let mut bound = self.seen.entering(inherited);
        [false, true].map(|post| {
            self.post = post;
            self.walk(body, &mut bound);
            self.seen.left(&bound)
        })
    }

    fn walk(&mut self, body: &mut Vec<Stmt>, bound: &mut Way) {
        if !self.insert {
            body.iter_mut().for_each(|stmt| drop(self.step(stmt, bound)));
            return;
        }
        let mut out = Vec::with_capacity(body.len());
        for mut stmt in std::mem::take(body) {
            let ran = self.step(&mut stmt, bound);
            out.push(stmt);
            if let Some((run, post, written)) = ran {
                out.extend(written.into_iter().map(|(register, resource)| Stmt::Bind { to: resource, from: Source::Written { run: run as u32, at: register }, unless_null: false, post }));
            }
        }
        *body = out;
    }

    fn drew(&mut self, bind: Bind) {
        union(&mut self.drawn, vec![(bind.slot, bind.resource)]);
        match bind.called {
            true if !self.through.contains(&bind.slot) => self.through.push(bind.slot),
            true => {}
            false => drop(union(&mut self.own, vec![(bind.slot, bind.resource)])),
        }
    }

    fn enter(&mut self, owner: Owner, bound: &Way) {
        if self.track {
            enter(&mut self.entered, owner, self.seen.closed(bound));
        }
    }

    fn ran(&mut self, to: Option<usize>, id: usize, bound: &Way) {
        match to {
            Some(to) => {
                let Some(list) = self.reached.get(to).filter(|list| self.track && !list.entered.is_empty()) else { return };
                let closed = self.seen.closed(bound);
                for &(owner, inner) in &list.entered {
                    let owner = if owner == Owner::Draw && self.seen.custom[to] { Owner::Pass(to, Work::Draw) } else { owner };
                    enter(&mut self.entered, owner, closed | inner);
                }
            }
            None if (self.seen.away)(id) => {
                self.enter(Owner::Handed(id), bound);
                if self.insert {
                    self.handed.push((id, bound.own().map(|bind| (bind.slot, bind.resource)).collect()));
                }
            }
            None => {}
        }
    }

    // A view another list left bound says nothing of what a list's own draws write, as no shader need declare it; one a
    // pass's own section runs a list to bind does, however deep.
    fn left(&self, to: usize, phase: usize, bound: &mut Way) {
        let Some(list) = self.reached.get(to).filter(|_| !self.seen.custom[to]) else { return };
        let left = &list.leaves[phase];
        bound.binds.retain(|bind| self.seen.bit(bind.slot) & left.closed == 0);
        bound.open &= !left.closed;
        for &(slot, resource) in &left.binds {
            let bind = Bind { slot, resource, called: false, nested: !self.seen.custom[self.at] };
            if !bound.binds.contains(&bind) {
                bound.binds.push(bind);
            }
        }
    }

    fn step(&mut self, stmt: &mut Stmt, bound: &mut Way) -> Option<(usize, bool, Bound)> {
        let post = match stmt {
            Stmt::If(_) => self.post,
            Stmt::Run { to: Some(to), split: true, post: false, .. } if self.post => {
                self.left(*to, 1, bound);
                return None;
            }
            Stmt::Bind { post, .. } | Stmt::Line { post, .. } | Stmt::Run { post, .. } | Stmt::Dispatch { post, .. } | Stmt::Set { post, .. } | Stmt::Check { post, .. } | Stmt::Picture { post, .. } | Stmt::Snapshot { post, .. } => *post,
        };
        if post != self.post {
            return None;
        }
        let ran = match stmt {
            Stmt::If(arms) => {
                let mut after = match arms.last().is_some_and(|(when, _)| when.is_none()) {
                    true => Way { binds: Vec::new(), open: 0 },
                    false => bound.clone(),
                };
                for (_, arm) in arms.iter_mut() {
                    let mut ends = bound.clone();
                    self.walk(arm, &mut ends);
                    ends.binds.into_iter().for_each(|bind| if !after.binds.contains(&bind) { after.binds.push(bind) });
                    after.open |= ends.open;
                }
                *bound = after;
                None
            }
            Stmt::Bind { to, from, .. } if self.seen.slot(*to) => {
                let held: Vec<(u32, bool)> = match from {
                    Source::Binding(from) if self.seen.resource(*from) => vec![(*from, false)],
                    Source::Binding(from) => bound.binds.iter().filter(|bind| bind.slot == *from).map(|bind| (bind.resource, bind.nested)).collect(),
                    _ => Vec::new(),
                };
                bound.binds.retain(|bind| bind.slot != *to);
                bound.open &= !self.seen.bit(*to);
                bound.binds.extend(held.into_iter().map(|(resource, nested)| Bind { slot: *to, resource, called: false, nested }));
                None
            }
            Stmt::Line { draws: true, .. } => {
                self.draws = true;
                for bind in bound.own().filter(|bind| self.seen.writes(bind.slot, Work::Draw)).collect::<Vec<_>>() {
                    self.drew(bind);
                }
                if self.seen.drawing {
                    self.enter(Owner::Draw, bound);
                }
                None
            }
            Stmt::Run { to, id, post, split } => {
                let split = *split;
                self.calls.extend(to.map(|to| (to, bound.own().map(|bind| (bind.slot, bind.resource)).collect())));
                self.ran(*to, *id, bound);
                if let Some(list) = to.filter(|to| !self.seen.custom[*to]).and_then(|to| self.reached.get(to)) {
                    self.draws |= list.draws;
                    for &(slot, resource) in &list.drawn {
                        self.drew(Bind { slot, resource, called: false, nested: false });
                    }
                    for bind in bound.own().filter(|bind| list.through.contains(&bind.slot)).collect::<Vec<_>>() {
                        self.drew(bind);
                    }
                }
                let ran = (self.seen.computes)(*to, *id).then(|| {
                    let mut written = self.seen.written(&bound.binds, Work::Dispatch);
                    union(&mut written, to.and_then(|to| self.reached.get(to)).map(|reached| reached.marked.clone()).unwrap_or_default());
                    (*id, *post, written)
                });
                if let Some(to) = *to {
                    self.left(to, usize::from(!split), bound);
                }
                ran
            }
            Stmt::Dispatch { id, post } => {
                let written = self.seen.written(&bound.binds, Work::Dispatch);
                union(&mut self.dispatched, written.clone());
                self.enter(Owner::Pass(self.at, Work::Dispatch), bound);
                Some((*id, *post, written))
            }
            _ => None,
        };
        if let Some((_, _, written)) = &ran {
            union(&mut self.marked, written.clone());
        }
        ran
    }
}
