// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What each call draws from and what it wears: the buffers and the `ps-tN` sheets the ways to it bound.

use std::collections::{BTreeMap, BTreeSet};

use super::buffers::Buffers;
use super::ini::Ini;
use super::walked::{self, Walked};
use super::{Bound, Condition, DrawSource, Shaded, Skeleton, Slots};
use xxmi_eval::{Binding, Conditions, Run};
use xxmi_host::Host;
use xxmi_program::Role;
use xxmi_logic::{Union, Diagram};
use xxmi_remaps::{ids_at, Forwards, Reading, Rewriting};

type Registers = Vec<(u32, Option<String>)>;
type Roles = Vec<(Role, Option<String>)>;
type Sheets<'a> = (&'a [Option<u32>], &'a [Option<(Role, &'a str)>]);
type Worn = (Registers, Roles, pictured::Pictures, swapped::Swapped, Vec<super::Stood>);
type By = Vec<(Worn, Diagram<bool>)>;
type Palettes = Vec<(String, Skeleton)>;
type Read = ((Skeleton, Palettes), Option<String>);
type Way = (DrawSource, (Skeleton, Palettes), Option<Shaded>);
type Besides = Vec<(DrawSource, Diagram<bool>)>;
type One = (Way, By, Vec<Slots>, (Besides, Besides));
type Ways = Vec<One>;

// A draw whose runs agree keeps its condition untouched. One whose runs bind different buffers, or read different palettes
// at a register the framework names the game's at, becomes one draw per buffers and palettes, under the runs that bound
// them.
pub(super) fn sourced(walked: Vec<Walked>, earlier: &BTreeMap<usize, Vec<usize>>, ini: Ini<'_>, buffers: &Buffers, ran: &Forwards, shading: &xxmi_shaded::Beside) -> (Vec<Walked>, super::Redrawn, (BTreeSet<String>, Rewriting)) {
    let file = |name: &str| buffers.declared(name).map(|b| b.file.as_str());
    let wearing = Reading { file: &file, ran, ids: ids_at(ini.conditions, ini.host) };
    let reader = one::Reader::new(ini, buffers, wearing, shading);
    let left = left::left((&walked, earlier), ini.conditions, &|run, before| skeleton(run, reader.skeleton_at, (buffers, wearing), before));
    let told = side_by_side::side_by_side(&groups(&walked), |group| reader.read(&walked[group.clone()], &left));
    let mut remapped = Rewriting::new();
    let mut redraws = redraws::Redraws::default();
    let mut out = Vec::with_capacity(walked.len());
    for (mut one, mut told) in walked.into_iter().zip(told.into_iter().flatten()) {
        one.call.into = told.into;
        if !told.remapped.is_empty() {
            remapped.entry(one.call.component).or_default().extend(told.remapped);
        }
        if redraws.settle(one.call.component, told.redrawn, told.alone) || told.ways.is_empty() {
            continue;
        }
        if let Some(always) = told.game {
            redraws.tentative(&one.call, always, out.len()..out.len() + told.ways.len());
        }
        let last = told.ways.pop();
        out.extend(told.ways.into_iter().map(|way| way.of(one.clone())));
        out.extend(last.map(|way| way.of(one)));
    }
    redraws.game_ranges(&mut out);
    (out, redraws.done(), (reader.waiting(), remapped))
}

mod alike;
mod gathered;
mod layered;
mod left;
mod one;
mod mirrored;
mod pictured;
mod swapped;
mod redraws;
pub(super) use redraws::claimed;
mod stood;
mod slots;

fn add(besides: &mut Besides, beside: DrawSource, way: &Diagram<bool>) {
    match besides.iter_mut().find(|(had, _)| *had == beside) {
        Some((_, when)) => *when = when.or(way),
        None => besides.push((beside, way.clone())),
    }
}

fn cut(by: &By, whole: &Condition, conditions: &Conditions, host: &dyn Host) -> Option<Condition> {
    let framework = host.framework();
    let (cut, bare): (Vec<_>, Vec<_>) = by.iter().partition(|((_, set, ..), _)| set.iter().any(|(role, _)| framework.cuts_by(*role)));
    if cut.is_empty() || bare.is_empty() {
        return (!cut.is_empty()).then(|| whole.clone());
    }
    Some(conditions.condition(&cut.into_iter().map(|(_, when)| when).collect::<Union>().whole()))
}

fn either(by: &By) -> Diagram<bool> {
    by.iter().map(|(_, when)| when).collect::<Union>().whole()
}

fn rest_own(mut lent: Besides, by: &By) -> Besides {
    if by.is_empty() || lent.is_empty() {
        return lent;
    }
    let own = lent.iter().fold(either(by), |own, (_, when)| own.and(&when.not()));
    if !own.is_never() {
        lent.push((DrawSource::default(), own));
    }
    lent
}

fn drawing(list: walked::Besides, bare: bool) -> Option<walked::Besides> {
    (bare || list.iter().any(|(source, _)| *source != DrawSource::default())).then_some(list)
}

fn settled(besides: Besides, conditions: &Conditions) -> walked::Besides {
    besides.into_iter().map(|(source, when)| (source, conditions.condition(&when))).collect()
}

fn buffered(runs: &[Run], shading: &xxmi_shaded::Beside) -> Vec<u32> {
    let held: BTreeSet<(u32, &str)> = runs
        .iter()
        .flat_map(|run| &run.bound)
        .filter_map(|(slot, held)| match held {
            Binding::Resource(name) => Some((*slot, *name)),
            _ => None,
        })
        .collect();
    let mut out: Vec<u32> = held.into_iter().filter(|(_, name)| shading.buffer(name)).map(|(slot, _)| slot).collect();
    out.dedup();
    out
}

fn groups(walked: &[Walked]) -> Vec<std::ops::Range<usize>> {
    let key = |one: &Walked| (one.entered.entry, one.entered.line, one.entered.beside);
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    for (k, one) in walked.iter().enumerate() {
        match out.last_mut() {
            Some(last) if key(&walked[last.start]) == key(one) => last.end = k + 1,
            _ => out.push(k..k + 1),
        }
    }
    out
}

fn unbuffered<'a, T: Copy>(said: &'a [Option<T>], buffers: &[u32]) -> std::borrow::Cow<'a, [Option<T>]> {
    match buffers.is_empty() {
        true => std::borrow::Cow::Borrowed(said),
        false => std::borrow::Cow::Owned(said.iter().enumerate().map(|(slot, said)| said.filter(|_| buffers.binary_search(&(slot as u32)).is_err())).collect()),
    }
}

fn shaded_alike(ways: &mut Ways) {
    let folds = |shaded: &Option<Shaded>| shaded.as_ref().is_some_and(|s| !s.overlays);
    let mut at = 0;
    while at < ways.len() {
        let ((source, skeleton, shaded), by, ..) = &ways[at];
        if shaded.as_ref().is_some_and(Shaded::ships) {
            at += 1;
            continue;
        }
        let sides = shaded.as_ref().is_some_and(|shaded| shaded.two_sided);
        let all = either(by);
        let alike: Vec<usize> = (0..ways.len())
            .filter(|&i| i != at && folds(&ways[i].0 .2) && (&ways[i].0 .0, &ways[i].0 .1) == (source, skeleton))
            .filter(|&i| either(&ways[i].1) == all)
            .collect();
        let [into] = alike[..] else {
            at += 1;
            continue;
        };
        std::mem::take(&mut ways[at].2).into_iter().for_each(|way| way.add_to(&mut ways[into].2));
        let (besides, lent) = std::mem::take(&mut ways[at].3);
        let (into_besides, into_lent) = &mut ways[into].3;
        besides.into_iter().for_each(|(beside, way)| add(into_besides, beside, &way));
        lent.into_iter().for_each(|(beside, way)| add(into_lent, beside, &way));
        ways.remove(at);
        let ((_, _, shaded), ..) = &mut ways[if into > at { into - 1 } else { into }];
        shaded.iter_mut().for_each(|shaded| {
            shaded.only = false;
            shaded.two_sided |= sides;
        });
    }
}

fn skeleton(run: &Run, slot: Option<u32>, (buffers, wearing): (&Buffers, Reading), left: &Skeleton) -> Skeleton {
    if let Some(gather) = wearing.gather(run, slot) {
        return Skeleton::Mod(gather.to_string());
    }
    let Some(slot) = slot else { return Skeleton::Unknown };
    match run.bound.iter().find(|(had, _)| *had == slot) {
        Some((_, Binding::Resource(name))) => buffers.links(name).last().map_or(Skeleton::Unknown, |name| Skeleton::Mod(name.to_string())),
        Some((_, Binding::Game)) => Skeleton::Game,
        None => left.clone(),
        Some(_) => Skeleton::Unknown,
    }
}

fn reads(runs: &[Run], (skeleton_at, before): (Option<u32>, &Skeleton), palettes_at: &[(&str, Option<u32>)], sources: (&Buffers, Reading), conditions: &Conditions) -> Vec<Read> {
    let agreed = |slot: Option<u32>, left: &Skeleton| {
        let mut read: Vec<Skeleton> = runs.iter().map(|run| skeleton(run, slot, sources, left)).collect();
        agree(&mut read);
        read
    };
    let at: Vec<(&str, Vec<Skeleton>)> = palettes_at.iter().filter(|(_, slot)| slot.is_some()).map(|&(at, slot)| (at, agreed(slot, &Skeleton::Game))).collect();
    let own = |i: usize| at.iter().filter(|(_, read)| matches!(read[i], Skeleton::Mod(_))).map(|(at, read)| (at.to_string(), read[i].clone())).collect();
    let read = agreed(skeleton_at, before);
    let writers = writers(runs, &read, skeleton_at, sources.1, conditions);
    read.into_iter().zip(writers).enumerate().map(|(i, (read, writer))| ((read, own(i)), writer)).collect()
}

pub(super) fn worn(walked: &[Walked]) -> Vec<(u32, Option<&str>)> {
    walked::calls(walked).filter(|call| call.count != 0).map(|call| (call.component, call.skeleton.as_deref())).collect()
}

fn written_by(writers: &BTreeMap<String, BTreeSet<String>>, skeleton: &Skeleton) -> Option<String> {
    match writers.get(skeleton.as_deref()?)?.iter().collect::<Vec<_>>()[..] {
        [one] if !one.is_empty() => Some(one.clone()),
        _ => None,
    }
}

fn writers(runs: &[Run], read: &[Skeleton], slot: Option<u32>, wearing: Reading, conditions: &Conditions) -> Vec<Option<String>> {
    let writer = |(run, read): (&Run, &Skeleton)| {
        let (_, by) = run.wrote.iter().find(|(had, _)| Some(*had) == slot).filter(|_| matches!(read, Skeleton::Mod(_)) && wearing.gather(run, slot).is_none())?;
        conditions.pass_run_by(*by).map(str::to_string)
    };
    runs.iter().zip(read).map(writer).collect()
}

fn alike(mut read: impl Iterator<Item = Skeleton>) -> Skeleton {
    let first = read.next().unwrap_or_default();
    if read.all(|other| other == first) {
        first
    } else {
        Skeleton::Unknown
    }
}

fn agree(read: &mut [Skeleton]) {
    let named: Vec<&str> = read.iter().filter_map(Skeleton::as_deref).collect::<BTreeSet<_>>().into_iter().collect();
    let [one] = named[..] else { return };
    let one = Skeleton::Mod(one.to_string());
    read.iter_mut().filter(|s| **s == Skeleton::Unknown).for_each(|s| *s = one.clone());
}

fn bound_of(by: By, whole: &Condition, conditions: &Conditions) -> Vec<Bound> {
    match by.len() {
        1 if by[0].0 .0.is_empty() && by[0].0 .1.is_empty() && by[0].0 .2.is_empty() && by[0].0 .3.is_empty() && by[0].0 .4.is_empty() => Vec::new(),
        1 => by.into_iter().map(|((registers, roles, pictures, swaps, stood), _)| Bound { condition: whole.clone(), registers, roles, pictures, swaps, stood }).collect(),
        _ => by.into_iter().map(|((registers, roles, pictures, swaps, stood), when)| Bound { condition: conditions.condition(&when), registers, roles, pictures, swaps, stood }).collect(),
    }
}

#[cfg(test)]
mod layered_tests;

#[cfg(test)]
mod writer_tests;

#[cfg(test)]
mod tests;
