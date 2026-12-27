// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A draw the walk of an ini came upon, with what the phases after it read of it and its call does not say, until its
//! call is given out.

use super::{Condition, DrawCall, DrawSource, Draws, Slot};

pub(super) type Besides = Vec<(DrawSource, Condition)>;

pub(super) type Runs = Vec<(String, Condition)>;

#[derive(Clone, Copy)]
pub(super) struct Entered {
    pub(super) entry: Option<usize>,
    pub(super) line: usize,
    pub(super) beside: Option<(usize, usize)>,
    pub(super) filed: Option<bool>,
}

#[derive(Clone)]
pub(super) struct Walked {
    pub(super) call: DrawCall,
    pub(super) line: usize,
    pub(super) entered: Entered,
    pub(super) lists: Runs,
    pub(super) sights: Vec<(usize, Condition)>,
    pub(super) composited: bool,
    pub(super) handed: Option<usize>,
    pub(super) beside: Option<Besides>,
    pub(super) lent: Option<Besides>,
}

impl Walked {
    pub(super) fn new(call: DrawCall, (line, place): (usize, usize), entered: Entered, lists: Runs) -> Self {
        let sights = vec![(place, call.condition.clone())];
        Self { call, line, entered, lists, sights, composited: false, handed: None, beside: None, lent: None }
    }

    // A line's ways are read whole, whichever `run` reached it.
    pub(super) fn draws_again(&self, one: &Self) -> bool {
        let drawn = |one: &Self| (one.call.component, one.call.first_index, one.call.count, one.call.base_vertex, one.call.whole, one.call.fade);
        let plain = |one: &Self| one.handed.is_none() && one.entered.beside.is_none() && one.entered.filed.is_none();
        let named = |one: &Self| one.call.label.clone();
        let apart = named(self).is_some_and(|had| named(one).is_some_and(|label| label != had));
        !apart && plain(self) && plain(one) && (self.line, self.entered.entry, self.entered.line, self.composited) == (one.line, one.entered.entry, one.entered.line, one.composited) && drawn(self) == drawn(one)
    }

    pub(super) fn also(&mut self, one: Self) {
        self.call.condition = self.call.condition.or(&one.call.condition);
        self.call.label = self.call.label.take().or(one.call.label);
        self.sights.extend(one.sights);
        self.lists.extend(one.lists.into_iter().filter(|ran| !self.lists.contains(ran)).collect::<Runs>());
    }

    pub(super) fn draws(&self) -> bool {
        !self.call.condition.is_never() || self.beside.iter().flatten().any(|(_, when)| !when.is_never())
    }
}

pub(super) fn calls(walked: &[Walked]) -> impl DoubleEndedIterator<Item = &DrawCall> + Clone {
    walked.iter().map(|one| &one.call)
}

pub(super) fn joined((ours, our_when): (Option<Besides>, &Condition), (theirs, their_when): (Option<Besides>, &Condition)) -> Option<Besides> {
    if ours.is_none() && theirs.is_none() {
        return None;
    }
    let whole = |list: Option<Besides>, when: &Condition| list.unwrap_or_else(|| vec![(DrawSource::default(), when.clone())]);
    let mut ours = whole(ours, our_when);
    for (source, when) in whole(theirs, their_when) {
        match ours.iter_mut().find(|(had, _)| *had == source) {
            Some((_, had)) => *had = had.or(&when),
            None => ours.push((source, when)),
        }
    }
    Some(ours)
}

pub(super) fn given_out(out: &mut Draws, drawn: Vec<Walked>, layers: Vec<Walked>) {
    let built = !out.remaps.built.is_empty();
    if built {
        out.remaps.undrawn = calls(&drawn).filter(|call| call.slots.iter().any(|way| [&way.index, &way.position].contains(&&Slot::Unread))).count();
    }
    out.calls = drawn.into_iter().flat_map(|one| each(one, built)).collect();
    out.layers = layers.into_iter().flat_map(|one| each(one, built)).collect();
}

fn each(Walked { call, beside, lent, .. }: Walked, built: bool) -> Vec<DrawCall> {
    let Some(ways) = (if built { beside } else { lent }) else { return vec![call] };
    let over = |theirs: DrawSource| DrawSource { index: theirs.index.or_else(|| call.source.index.clone()), vertex: std::array::from_fn(|at| theirs.vertex[at].clone().or_else(|| call.source.vertex[at].clone())) };
    ways.into_iter().map(|(theirs, condition)| DrawCall { source: over(theirs), condition, ..call.clone() }).collect()
}
