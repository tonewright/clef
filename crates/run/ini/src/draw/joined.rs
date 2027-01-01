// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! One call per object: an object an ini draws in several branches is one draw wherever any of them draws it.

use fx_hash::FxMap;
use super::walked::{self, Walked};
use super::{Bound, Condition, DrawCall, Over, Shaded};

pub(super) fn joined(walked: Vec<Walked>) -> (Vec<Walked>, Vec<Walked>) {
    let mut out: Vec<Walked> = Vec::with_capacity(walked.len());
    let mut reached: Vec<(usize, (usize, Condition))> = Vec::with_capacity(walked.len());
    // A join never changes the component or index range. Keep insertion order within
    // each range for both the forward coverage check and the last matching draw.
    let mut ranges: FxMap<(u32, u32, u32), Vec<usize>> = FxMap::default();
    for mut one in under_first(walked) {
        let range = ranges.entry((one.call.component, one.call.first_index, one.call.count)).or_default();
        let when = one.call.condition.clone();
        let sights = std::mem::take(&mut one.sights);
        let once = sights.len() == 1;
        let seen = |at: usize| sights.into_iter().map(|(place, sight)| (place, (at, if once { when.clone() } else { when.and(&sight) }))).filter(|(_, (_, when))| !when.is_never()).collect::<Vec<_>>();
        let redrawn = |had: &Walked| one.handed.is_some() && had.handed != one.handed && apart(&had.call) == apart(&one.call) && redrawn(&had.call, &one.call);
        let drawn: Vec<usize> = range.iter().copied().filter(|&at| redrawn(&out[at])).collect();
        if let Some(&last) = drawn.last() {
            let left = drawn.iter().fold(when.clone(), |left, &at| left.and(&out[at].call.condition.not()));
            if left.is_never() {
                for at in drawn {
                    out[at].call.shaded = sided(out[at].call.shaded.take(), one.call.shaded.clone());
                }
                out[last].call.ordinals.push(one.line);
                reached.extend(seen(last));
                continue;
            }
            only_where(&mut one, left);
        }
        match range.iter().rev().copied().find(|&at| alike(&out[at], &one)) {
            Some(at) => {
                join(&mut out[at], one);
                reached.extend(seen(at));
            }
            None => {
                one.call.layer = match apart(&one.call) {
                    true => Some(Over::Apart),
                    false => over(&out, &one.call),
                };
                reached.extend(seen(out.len()));
                range.push(out.len());
                out.push(one);
            }
        }
    }
    reached.sort_by_key(|(place, (at, _))| (out[*at].composited, *place));
    let reached: Vec<(usize, Condition)> = reached.into_iter().map(|(_, sight)| sight).collect();
    let parts: Vec<u32> = walked::calls(&out).map(|call| call.component).collect();
    for (place, at) in xxmi_order::ordered(&parts, &reached).into_iter().enumerate() {
        out[at].call.reached = place;
    }
    let (layers, mut kept): (Vec<Walked>, Vec<Walked>) = out.into_iter().partition(|one| one.call.layer.is_some());
    kept.sort_by_key(|one| one.call.reached);
    (kept, layers)
}

// The walk comes to a shader two lists run at the first list, with every list's range: what it draws over a later list's
// range comes before that list's own draw, which the loader draws first.
fn under_first(walked: Vec<Walked>) -> Vec<Walked> {
    let range = |one: &Walked| (one.call.component, one.call.first_index, one.call.count);
    let overlays = |one: &Walked| one.call.shaded.as_ref().is_some_and(|shaded| shaded.overlays && shaded.ships());
    let mut under: FxMap<(u32, u32, u32), usize> = FxMap::default();
    if !walked.iter().any(overlays) {
        return walked;
    }
    for (at, one) in walked.iter().enumerate().filter(|(_, one)| one.handed.is_some() && !overlays(one)) {
        under.entry(range(one)).or_insert(at);
    }
    let place = |at: usize, one: &Walked| match under.get(&range(one)).filter(|first| overlays(one) && at < **first) {
        Some(&first) => (first, 1, at),
        None => (at, 0, at),
    };
    let mut placed: Vec<((usize, usize, usize), Walked)> = walked.into_iter().enumerate().map(|(at, one)| (place(at, &one), one)).collect();
    placed.sort_by_key(|(place, _)| *place);
    placed.into_iter().map(|(_, one)| one).collect()
}

fn join(had: &mut Walked, one: Walked) {
    let (same, Walked { call, line, beside, lent, .. }) = (&mut had.call, one);
    same.bound = either(same, &call);
    same.cut = same.cut.take().into_iter().chain(call.cut).reduce(|had, cut| had.or(&cut));
    had.lent = walked::joined((had.lent.take(), &same.condition), (lent, &call.condition));
    had.beside = walked::joined((had.beside.take(), &same.condition), (beside, &call.condition));
    same.condition = same.condition.or(&call.condition);
    same.ordinals.push(line);
    same.ordinals.extend(call.ordinals);
    call.slots.into_iter().for_each(|way| way.add_to(&mut same.slots));
    same.shaded = sided(same.shaded.take(), call.shaded);
    for list in call.listed {
        if !same.listed.contains(&list) {
            same.listed.push(list);
        }
    }
}

fn apart(call: &DrawCall) -> bool {
    call.shaded.as_ref().is_some_and(|shaded| shaded.apart)
}

fn over(earlier: &[Walked], call: &DrawCall) -> Option<Over> {
    call.shaded.as_ref().filter(|s| s.ships())?;
    let drawing = |c: &&DrawCall| c.layer.is_none() && (c.component, &c.source.vertex, &c.skeleton, &c.palettes) == (call.component, &call.source.vertex, &call.skeleton, &call.palettes) && c.shaded != call.shaded;
    let end = |c: &DrawCall| u64::from(c.first_index) + u64::from(c.count);
    let inside = |c: &DrawCall| c.source.index != call.source.index || (c.first_index <= call.first_index && end(call) <= end(c));
    let covers = |c: &DrawCall| call.condition.and(&c.condition.not()).is_never();
    if let Some(under) = earlier.iter().rfind(|one| inside(&one.call) && drawing(&&one.call) && covers(&one.call)) {
        return Some(Over::Run(under.call.first_index, under.call.count, Some(under.line)));
    }
    let own = |c: &&DrawCall| c.source.index != call.source.index;
    let overlays = call.shaded.as_ref().is_some_and(|s| s.overlays);
    if overlays && walked::calls(earlier).filter(drawing).any(|c| own(&c)) && walked::calls(earlier).filter(drawing).all(|c| own(&c)) {
        return Some(Over::Part);
    }
    // Only intersecting ranges of this index buffer can extend the covered prefix.
    let overlaps = |c: &&DrawCall| u64::from(c.first_index) < end(call) && u64::from(call.first_index) < end(c) && !own(c);
    let held = |covered: &dyn Fn(&DrawCall) -> bool| {
        let mut ranges: Vec<(u64, u64)> = walked::calls(earlier).filter(overlaps).filter(drawing).filter(|c| covered(c)).map(|c| (u64::from(c.first_index), end(c))).collect();
        ranges.sort_unstable();
        let mut reached = u64::from(call.first_index);
        for (from, to) in ranges {
            if from > reached {
                break;
            }
            reached = reached.max(to);
        }
        reached >= end(call)
    };
    (held(&covers) || overlays && held(&|_| true)).then_some(Over::Part)
}

fn either(a: &DrawCall, b: &DrawCall) -> Option<Vec<Bound>> {
    let spelled = |call: &DrawCall| -> Option<Vec<Bound>> {
        let bound = call.bound.clone()?;
        Some(match bound.is_empty() {
            true => vec![Bound::none(call.condition.clone())],
            false => bound,
        })
    };
    let (mut out, more) = (spelled(a)?, spelled(b)?);
    for one in more {
        match out.iter_mut().find(|had| had.binds_as(&one)) {
            Some(had) => had.condition = had.condition.or(&one.condition),
            None => out.push(one),
        }
    }
    Some(match out.iter().all(Bound::is_empty) {
        true => Vec::new(),
        false => dressed(out),
    })
}

// Two draws of one object in one state are two passes of the game's: it wears what the one that dresses it binds.
fn dressed(mut ways: Vec<Bound>) -> Vec<Bound> {
    if let Some(at) = ways.iter().position(Bound::is_empty) {
        let others = ways.iter().filter(|way| !way.is_empty()).fold(Condition::never(), |all, way| all.or(&way.condition));
        ways[at].condition = ways[at].condition.and(&others.not());
        if ways[at].condition.is_never() {
            ways.remove(at);
        }
    }
    ways
}

fn alike(Walked { call: a, .. }: &Walked, Walked { call: b, handed, .. }: &Walked) -> bool {
    redrawn(a, b)
        && (&a.source, &a.skeleton, a.opacity, &a.palettes, &a.written_by) == (&b.source, &b.skeleton, b.opacity, &b.palettes, &b.written_by)
        && (handed.is_some() || a.label == b.label)
        && match (&a.shaded, &b.shaded) {
            (Some(a), Some(b)) => a.draws_as(b),
            (Some(sides), None) | (None, Some(sides)) => !sides.ships(),
            (None, None) => true,
        }
}

fn redrawn(a: &DrawCall, b: &DrawCall) -> bool {
    (a.component, a.first_index, a.count, a.fade) == (b.component, b.first_index, b.count, b.fade) && cut_alike(a, b) && cut_alike(b, a)
}

fn cut_alike(a: &DrawCall, b: &DrawCall) -> bool {
    a.cut.as_ref().is_none_or(|cut| {
        let both = cut.and(&b.condition);
        b.cut.as_ref().map_or_else(|| both.clone(), |other| both.and(&other.not())).is_never()
    })
}

fn only_where(one: &mut Walked, left: Condition) {
    let within = |when: &mut Condition| {
        *when = when.and(&left);
        !when.is_never()
    };
    one.call.bound.iter_mut().for_each(|bound| bound.retain_mut(|way| within(&mut way.condition)));
    [&mut one.lent, &mut one.beside].into_iter().flatten().for_each(|ways| ways.retain_mut(|(_, when)| within(when)));
    one.call.cut = one.call.cut.take().and_then(|mut cut| within(&mut cut).then_some(cut));
    one.call.condition = left;
}

fn sided(first: Option<Shaded>, again: Option<Shaded>) -> Option<Shaded> {
    match (first, again) {
        (Some(first), Some(again)) => Some(Shaded { two_sided: first.two_sided || again.two_sided, only: first.only && again.only, ..first }),
        (first, again) => first.or(again.filter(|again| !again.ships())),
    }
}

#[cfg(test)]
mod tests;
