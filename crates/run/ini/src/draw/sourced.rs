// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What each call draws from and what it wears: the buffers and the `ps-tN` sheets the ways to it bound.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use super::{buffer_of, filling, Bound, Buffer, Condition, DrawCall, DrawSource, Shaded, Skeleton, Slot, Slots, STREAMS};
use xxmi_eval::{Binding, Conditions, Run};
use xxmi_host::Host;
use xxmi_program::Role;
use xxmi_logic::{Union, Diagram};
use xxmi_remaps::{ids_at, Forwards, Reading, Rewriting};
use xxmi_syntax::Register;

type Registers = Vec<(u32, Option<String>)>;
type Roles = Vec<(Role, Option<String>)>;
type Sheets<'a> = (&'a [Option<u32>], &'a [Option<(Role, &'a str)>]);
type Worn = (Registers, Roles, pictured::Pictures, swapped::Swapped, Vec<super::Stood>);
type By = Vec<(Worn, Diagram<bool>)>;
pub(crate) struct Entered {
    pub(crate) entry: Option<usize>,
    pub(crate) line: usize,
    pub(crate) beside: Option<(usize, usize)>,
    pub(crate) filed: Option<bool>,
}
type Palettes = Vec<(String, Skeleton)>;
type Read = ((Skeleton, Palettes), Option<String>);
type Way = (DrawSource, (Skeleton, Palettes), Option<Shaded>);
type Inis<'a> = (&'a super::lists::Elsewhere<'a>, usize, Option<&'a str>);
type Besides = Vec<(DrawSource, Diagram<bool>)>;
type Ways = Vec<(Way, By, Vec<Slots>, (Besides, Besides))>;

/// Each call with the buffers its runs drew from, split where they drew from more than one, and what each way to it
/// bound at its registers.
///
/// A call whose runs agree keeps its condition untouched. One whose runs bind different buffers, or read different
/// palettes at a register the framework names the game's at, becomes one call per buffers and palettes, under the runs
/// that bound them.
#[allow(clippy::too_many_arguments)]
pub(super) fn sourced(
    calls: Vec<DrawCall>,
    read_at: &[usize],
    (entered, earlier): (&[Entered], &BTreeMap<usize, Vec<usize>>),
    conditions: &Conditions,
    host: &dyn Host,
    declared: &BTreeMap<String, Buffer>,
    (filled, ran): (&BTreeMap<String, String>, &Forwards),
    (described, shading, parts, (elsewhere, here, namespace)): (&BTreeMap<String, Buffer>, &xxmi_shaded::Beside, &BTreeMap<String, u32>, Inis<'_>),
) -> (Vec<DrawCall>, Vec<usize>, super::Redrawn, (BTreeSet<String>, Rewriting)) {
    // Asked once for the whole file rather than by name for every run of every call.
    let index = conditions.slot(Register::Index.prefix());
    let vertex: [Option<u32>; STREAMS] = std::array::from_fn(|at| conditions.slot(&Register::Vertex.name(at as u32)));
    let skeleton_at = host.framework().merger.as_ref().and_then(|merger| conditions.slot(merger.palettes().0));
    let file = |name: &str| super::declared::file_of(name, declared, filled).map(|b| b.file.as_str());
    let wearing = Reading { file: &file, ran, ids: ids_at(conditions, host) };
    let mut remapped = Rewriting::new();
    let palettes_at: Vec<(&str, Option<u32>)> = host.framework().merger.as_ref().into_iter().flat_map(|merger| merger.palettes().1).map(|at| (at, conditions.slot(at))).collect();
    let known = slots::Known::new((declared, filled, described), (elsewhere, here, namespace), (conditions, parts, vertex[0]));
    let named = conditions.sheet_registers();
    let roled: Vec<Option<(Role, &str)>> =
        conditions.sheet_roles().into_iter().map(|said| said.and_then(|(namespace, spelled, own)| Some((host.framework().role_of(namespace, spelled)?, own)))).collect();
    let pictures = conditions.sheet_pictures();
    let binds_sheets = named.iter().any(Option::is_some) || roled.iter().any(Option::is_some) || pictures.iter().any(Option::is_some);
    let skins: BTreeSet<String> = conditions.remaps().into_iter().flat_map(|r| r.palettes).flat_map(|p| [p.palette, p.skeleton]).flatten().collect();
    let file = |run: &Run, slot: Option<u32>, own_shader: bool| {
        let slot = slot?;
        run.bound.iter().find(|(had, _)| *had == slot).and_then(|(_, held)| match held {
            Binding::Resource(name) if own_shader => known.file_named(name),
            Binding::Resource(name) => buffer_of(name, declared, filled, described).or_else(|| known.copied_by_pass(name)),
            _ => None,
        })
    };
    let worn = |run: &Run, own_shader: bool, (sheets, roles): Sheets| -> Worn {
        if !binds_sheets {
            return (Vec::new(), Vec::new(), Vec::new(), Vec::new(), stood::worn(run, conditions, (filled, elsewhere)));
        }
        let mut registers: Registers = run
            .bound
            .iter()
            .filter_map(|(slot, held)| {
                let register = sheets.get(*slot as usize).copied().flatten()?;
                match held {
                    Binding::Resource(name) => Some((register, Some(name.to_string()))),
                    Binding::Null => (!own_shader).then(|| (register, Some(String::from(super::texture::NULL)))),
                    Binding::Unknown => Some((register, None)),
                    Binding::Game | Binding::Saved(..) | Binding::Kept(..) | Binding::Merged { .. } => None,
                }
            })
            .collect();
        let mut set: Roles = run
            .bound
            .iter()
            .filter_map(|(slot, held)| {
                let (role, own) = roles.get(*slot as usize).copied().flatten()?;
                match held {
                    Binding::Resource(name) if *name != own => Some((role, Some(name.to_string()))),
                    Binding::Unknown => Some((role, None)),
                    Binding::Resource(_) | Binding::Game | Binding::Saved(..) | Binding::Kept(..) | Binding::Merged { .. } | Binding::Null => None,
                }
            })
            .collect();
        registers.sort();
        set.sort();
        (registers, set, pictured::worn(run, &pictures), swapped::worn(run, sheets, conditions), stood::worn(run, conditions, (filled, elsewhere)))
    };
    let left = left::left((entered, earlier), conditions, &|run, before| skeleton(run, skeleton_at, (filled, wearing), before));
    let mut out = Vec::with_capacity(calls.len());
    let mut at = Vec::with_capacity(calls.len());
    let mut redraws = redraws::Redraws::default();
    let mut only: Vec<bool> = Vec::new();
    let mut writers: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut through: BTreeMap<(String, Option<String>), Option<bool>> = BTreeMap::new();
    let ids = |source: &DrawSource| source.vertex.get(wearing.ids? as usize)?.as_ref().map(|blend| blend.file.clone());
    let drew: Vec<(u32, u32)> = calls.iter().map(|call| (call.count, call.first_index)).collect();
    let groups = groups(entered);
    let ran = |group: &std::ops::Range<usize>| -> Vec<Ran> {
        let Entered { entry, line, beside, .. } = entered[group.start];
        let overlaid = conditions.shaders_at(entry, line, beside).into_iter().any(xxmi_shaded::overlays);
        let mut base = Some(conditions.runs_beside(entry, line, beside));
        let mut read: Option<(Vec<Option<u32>>, Vec<Run>)> = None;
        let mut folded: Option<(Folding, layered::Layers)> = None;
        let before = entry.and_then(|entry| left.get(&entry)).unwrap_or(&Skeleton::Game);
        group.clone().map(|k| {
            let handed = |run: &Run| entered[k].filed.is_none_or(|filed| run.drew() == Some(drew[k]) && run.filed() == filed);
            let all: Vec<Run> = shared(&mut base, k + 1 == group.end, &handed);
            let buffers = buffered(&all, shading);
            let (sheets, roles) = (unbuffered(&named, &buffers), unbuffered(&roled, &buffers));
            let (runs, every) = match overlaid {
                true => {
                    if read.as_ref().is_none_or(|(had, _)| **had != *sheets) {
                        read = Some((sheets.to_vec(), conditions.runs_beside_reading(entry, line, beside, &|slot| sheets.get(slot as usize).is_none_or(Option::is_none))));
                    }
                    layered::split(read.iter().flat_map(|(_, runs)| runs).filter(|run| handed(run)).cloned(), all)
                }
                false => (all, Vec::new()),
            };
            let folding = (sheets.to_vec(), entered[k].filed.map(|filed| (filed, drew[k])));
            if folded.as_ref().is_none_or(|(had, _)| *had != folding) {
                folded = Some((folding, layered::folded(every, &sheets, conditions)));
            }
            let layers = folded.as_ref().map(|(_, layers)| layers.clone()).unwrap_or_default();
            let read = reads(&runs, (skeleton_at, before), &palettes_at, (filled, wearing), conditions);
            Ran { runs, read, sheets, roles, layers }
        })
        .collect()
    };
    let mut prepared = groups.chunks(side_by_side::width() * WINDOW).flat_map(|window| side_by_side::side_by_side(window, ran)).flatten();
    for (((call, &read_line), &Entered { entry, .. }), Ran { runs, read, sheets, roles, layers }) in calls.into_iter().zip(read_at).zip(entered).zip(&mut prepared) {
        let mut gathered = gathered::Gathered::default();
        only.clear();
        writers.clear();
        through.clear();
        let followed = !runs.is_empty();
        let mut bare = false;
        let mut into_own = false;
        let mut game = Some(true);
        let call = DrawCall { into: conditions.target_of(&runs), ..call };
        for (run, (read, writer)) in runs.into_iter().zip(read) {
            let own = call.into.is_none() && xxmi_shaded::lands_elsewhere(&run, conditions);
            into_own |= own;
            if own && !xxmi_shaded::apart(&run, conditions) || redraws.read(&known, &run, &call, (entry, index, &vertex)) {
                continue;
            }
            game = game.zip(redraws::Redraws::game_drawn(&known, &run, &call, (index, &vertex))).map(|(all, now)| all && now);
            if let Some(by) = wearing.remap(&run, skeleton_at) {
                remapped.entry(call.component).or_default().insert(by);
            }
            if let Skeleton::Mod(name) = &read.0 {
                writers.entry(name.clone()).or_default().insert(writer.unwrap_or_default());
            }
            let slots = Slots { index: known.held(&run, index), position: known.held(&run, vertex[0]) };
            let beside = DrawSource { index: known.beside(&run, index), vertex: vertex.map(|at| known.beside(&run, at)) };
            let rested = known.rested(&run, (entry, &call), (index, &vertex), &beside);
            let fills = |slot: &Slot| !matches!(slot, Slot::Nothing | Slot::Unread);
            let empty = !fills(&slots.index) || !fills(&slots.position) || matches!(slots.index, Slot::Computed(_)) || rested.is_none();
            bare |= empty;
            let shaded = xxmi_shaded::shaded(&run, conditions, host, shading, (&skins, &sheets), layered::of(&layers, &run));
            let own = shaded.as_ref().is_some_and(Shaded::ships);
            let source = (DrawSource { index: file(&run, index, own), vertex: vertex.map(|at| file(&run, at, own)) }, read, shaded);
            if let Skeleton::Mod(name) = &source.1 .0 {
                wearing.through(&run, skeleton_at, through.entry((name.clone(), ids(&source.0))));
            }
            let registers = worn(&run, own, (&sheets, &roles));
            let theirs = (!own).then(|| DrawSource { index: beside.index.clone().filter(|_| source.0.index.is_none()), vertex: std::array::from_fn(|at| beside.vertex[at].clone().filter(|_| source.0.vertex[at].is_none())) }).filter(|theirs| *theirs != DrawSource::default());
            let (at, way) = gathered.way(source);
            if at == only.len() {
                only.push(true);
            }
            only[at] &= run.tested;
            slots.add_to(&mut way.slots);
            rested.into_iter().flatten().filter(|_| !empty).for_each(|(beside, when)| way.besides.add(beside, &when));
            if let Some(theirs) = theirs {
                way.lent.add(theirs, &run.when);
            }
            way.worn.add(registers, &run.when);
        }
        let mut ways = gathered.ways();
        if redraws.settle(call.component, ways.is_empty()) || into_own && ways.is_empty() {
            continue;
        }
        ways.iter_mut().zip(&only).for_each(|(((_, _, shaded), ..), only)| shaded.iter_mut().filter(|shaded| shaded.ships()).for_each(|shaded| shaded.only = *only));
        shaded_alike(&mut ways);
        if let Some(always) = game.filter(|_| followed && !ways.is_empty()) {
            redraws.tentative(&call, always, out.len()..out.len() + ways.len());
        }
        if ways.len() < 2 {
            let ((source, (skeleton, palettes), shaded), by, slots, (besides, lent)) = ways.pop().unwrap_or_default();
            let written_by = written_by(&writers, &skeleton);
            let remapped = skeleton.as_deref().and_then(|name| *through.get(&(name.to_string(), ids(&source)))?);
            let (beside, lent) = (drawing(settled(besides, conditions), bare), drawing(settled(rest_own(lent, &by), conditions), false));
            let cut = cut(&by, &call.condition, conditions, host);
            let bound = followed.then(|| bound_of(by, &call.condition, conditions));
            out.push(DrawCall { source, slots, beside, lent, bound, cut, skeleton, palettes, written_by, remapped, shaded, ..call });
            at.push(read_line);
            continue;
        }
        // Each run's condition is its path through the branches and the case of each binding, so it already lies
        // inside the call's; and-ing the two again only spells contradictions a condition cannot absorb.
        for ((source, (skeleton, palettes), shaded), by, slots, (besides, lent)) in ways {
            let written_by = written_by(&writers, &skeleton);
            let remapped = skeleton.as_deref().and_then(|name| *through.get(&(name.to_string(), ids(&source)))?);
            let when = either(&by);
            let condition = conditions.condition(&when);
            let (beside, lent) = (drawing(settled(besides, conditions), bare), drawing(settled(rest_own(lent, &by), conditions), false));
            let cut = cut(&by, &condition, conditions, host);
            let bound = Some(bound_of(by, &condition, conditions));
            out.push(DrawCall { source, slots, beside, lent, condition, bound, cut, skeleton, palettes, written_by, remapped, shaded, ..call.clone() });
            at.push(read_line);
        }
    }
    redraws.game_ranges(&mut out, &mut at);
    (out, at, redraws.done(), (known.waiting.into_inner(), remapped))
}

mod gathered;
mod layered;
mod left;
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

type Settled = Vec<(DrawSource, Condition)>;

fn drawing(list: Settled, bare: bool) -> Option<Settled> {
    (bare || list.iter().any(|(source, _)| *source != DrawSource::default())).then_some(list)
}

pub(super) fn merged((ours, our_when): (Option<Settled>, &Condition), (theirs, their_when): (Option<Settled>, &Condition)) -> Option<Settled> {
    if ours.is_none() && theirs.is_none() {
        return None;
    }
    let whole = |list: Option<Settled>, when: &Condition| list.unwrap_or_else(|| vec![(DrawSource::default(), when.clone())]);
    let mut ours = whole(ours, our_when);
    for (source, when) in whole(theirs, their_when) {
        match ours.iter_mut().find(|(had, _)| *had == source) {
            Some((_, had)) => *had = had.or(&when),
            None => ours.push((source, when)),
        }
    }
    Some(ours)
}

fn settled(besides: Besides, conditions: &Conditions) -> Vec<(DrawSource, Condition)> {
    besides.into_iter().map(|(source, when)| (source, conditions.condition(&when))).collect()
}

pub(super) fn settle_beside(out: &mut super::Draws) {
    let built = !out.remaps.built.is_empty();
    if built {
        out.remaps.undrawn = out.calls.iter().filter(|call| call.slots.iter().any(|way| [&way.index, &way.position].contains(&&Slot::Unread))).count();
    }
    out.calls = drawn_beside(std::mem::take(&mut out.calls), built);
    out.layers = drawn_beside(std::mem::take(&mut out.layers), built);
}

fn drawn_beside(calls: Vec<DrawCall>, built: bool) -> Vec<DrawCall> {
    let mut out = Vec::with_capacity(calls.len());
    for mut call in calls {
        let (rested, lent) = (call.beside.take(), call.lent.take());
        let Some(beside) = (if built { rested } else { lent }) else {
            out.push(call);
            continue;
        };
        for (theirs, when) in beside {
            let source = DrawSource { index: theirs.index.or_else(|| call.source.index.clone()), vertex: std::array::from_fn(|at| theirs.vertex[at].clone().or_else(|| call.source.vertex[at].clone())) };
            out.push(DrawCall { source, condition: when, ..call.clone() });
        }
    }
    out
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

struct Ran<'c, 'n> {
    runs: Vec<Run<'c>>,
    read: Vec<Read>,
    sheets: Cow<'n, [Option<u32>]>,
    roles: Cow<'n, [Option<(Role, &'n str)>]>,
    layers: layered::Layers<'c>,
}

const WINDOW: usize = 8;

fn groups(entered: &[Entered]) -> Vec<std::ops::Range<usize>> {
    let key = |e: &Entered| (e.entry, e.line, e.beside);
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    for (k, one) in entered.iter().enumerate() {
        match out.last_mut() {
            Some(last) if key(&entered[last.start]) == key(one) => last.end = k + 1,
            _ => out.push(k..k + 1),
        }
    }
    out
}

fn shared<'c>(base: &mut Option<Vec<Run<'c>>>, last: bool, handed: &dyn Fn(&Run) -> bool) -> Vec<Run<'c>> {
    match last {
        true => base.take().unwrap_or_default().into_iter().filter(|run| handed(run)).collect(),
        false => base.iter().flatten().filter(|run| handed(run)).cloned().collect(),
    }
}

fn unbuffered<'a, T: Copy>(said: &'a [Option<T>], buffers: &[u32]) -> std::borrow::Cow<'a, [Option<T>]> {
    match buffers.is_empty() {
        true => std::borrow::Cow::Borrowed(said),
        false => std::borrow::Cow::Owned(said.iter().enumerate().map(|(slot, said)| said.filter(|_| buffers.binary_search(&(slot as u32)).is_err())).collect()),
    }
}

type Folding = (Vec<Option<u32>>, Option<(bool, (u32, u32))>);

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

fn skeleton(run: &Run, slot: Option<u32>, (filled, wearing): (&BTreeMap<String, String>, Reading), left: &Skeleton) -> Skeleton {
    if let Some(gather) = wearing.gather(run, slot) {
        return Skeleton::Mod(gather.to_string());
    }
    let Some(slot) = slot else { return Skeleton::Unknown };
    match run.bound.iter().find(|(had, _)| *had == slot) {
        Some((_, Binding::Resource(name))) => filling(name, filled).last().map_or(Skeleton::Unknown, |name| Skeleton::Mod(name.to_string())),
        Some((_, Binding::Game)) => Skeleton::Game,
        None => left.clone(),
        Some(_) => Skeleton::Unknown,
    }
}

fn reads(runs: &[Run], (skeleton_at, before): (Option<u32>, &Skeleton), palettes_at: &[(&str, Option<u32>)], sources: (&BTreeMap<String, String>, Reading), conditions: &Conditions) -> Vec<Read> {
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

pub(super) fn worn(calls: &[DrawCall]) -> Vec<(u32, Option<&str>)> {
    calls.iter().filter(|call| call.count != 0).map(|call| (call.component, call.skeleton.as_deref())).collect()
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
mod tests {
    use std::collections::BTreeMap;

    use super::super::{DrawCall, Slot, Slots};
    use crate::fixture::draws_of;

    const SKIN: &str = "[Constants]\nglobal persist $skin = 0\n[KeySkin]\nkey = VK_F1\ntype = cycle\n$skin = 0,1\n";

    fn worn(call: &DrawCall, skin: i32) -> Vec<&str> {
        let at = BTreeMap::from([(String::from("skin"), skin)]);
        let bound = call.bound.as_ref().expect("its ways followed");
        bound.iter().filter(|b| b.condition.holds(&at)).flat_map(|b| &b.registers).filter_map(|(_, r)| r.as_deref()).collect()
    }

    #[test]
    fn a_draw_no_way_binds_a_sheet_at_wears_nothing_alone_or_drawn_in_several_branches() {
        let ini = format!(
            "{SKIN}[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nps-t0 = ResourceOwn\ndrawindexed = 3, 100, 0\n\
             [TextureOverrideComponent4]\nhash = aa\nmatch_first_index = 200\nhandling = skip\ndrawindexed = 3, 200, 0\n\
             [TextureOverrideComponent5]\nhash = aa\nmatch_first_index = 300\nhandling = skip\nif $skin == 0\n    drawindexed = 3, 300, 0\nelse\n    drawindexed = 3, 300, 0\nendif\n\
             [ResourceOwn]\nfilename = own.dds\n"
        );
        let calls = &draws_of(&[&ini])[0].calls;
        let bound = |first: u32| calls.iter().find(|c| c.first_index == first).and_then(|c| c.bound.clone());
        assert_eq!((bound(200), bound(300)), (Some(Vec::new()), Some(Vec::new())));
    }

    #[test]
    fn each_draw_wears_what_its_ways_bound_before_it() {
        let ini = format!(
            "{SKIN}[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nps-t0 = ResourceOwn\ndrawindexed = 3, 100, 0\nrun = CommandListMaterials\ndrawindexed = 3, 103, 0\nrun = CommandListLate\n\
             [CommandListMaterials]\nif $skin == 0\n    ps-t0 = ResourceA\nelse\n    ps-t0 = ResourceB\nendif\n[CommandListLate]\nps-t0 = ResourceLate\n\
             [ResourceOwn]\nfilename = own.dds\n[ResourceA]\nfilename = a.dds\n[ResourceB]\nfilename = b.dds\n[ResourceLate]\nfilename = late.dds\n"
        );
        let calls = &draws_of(&[&ini])[0].calls;
        assert_eq!((worn(&calls[0], 0), worn(&calls[0], 1)), (vec!["resourceown"], vec!["resourceown"]));
        assert_eq!((worn(&calls[1], 0), worn(&calls[1], 1)), (vec!["resourcea"], vec!["resourceb"]));
    }

    #[test]
    fn each_draw_wears_the_roles_a_librarys_list_last_set_or_its_registers_last_bound_before_it_and_none_before_the_first() {
        let ini = format!(
            "{SKIN}[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nResourceSaved = ref ps-t60\ndrawindexed = 3, 100, 0\n\
             Resource\\RabbitFX\\Diffuse = ref ResourceBody\nrun = CommandList\\RabbitFX\\SetTextures\ndrawindexed = 3, 103, 0\n\
             if $skin == 1\n    Resource\\RabbitFX\\Diffuse = ref ResourceJacket\n    run = CommandList\\RabbitFX\\SetTextures\nendif\ndrawindexed = 3, 106, 0\n\
             ps-t60 = ref ResourceSaved\ndrawindexed = 3, 109, 0\nps-t60 = ResourceBody\ndrawindexed = 3, 112, 0\n\
             [ResourceBody]\nfilename = body.dds\n[ResourceJacket]\nfilename = jacket.dds\n[ResourceSaved]\n"
        );
        let calls = &draws_of(&[&ini])[0].calls;
        let roles = |call: &DrawCall, skin: i32| -> Vec<String> {
            let at = BTreeMap::from([(String::from("skin"), skin)]);
            let bound = call.bound.as_ref().expect("its ways followed");
            bound.iter().filter(|b| b.condition.holds(&at)).flat_map(|b| &b.roles).filter_map(|(_, r)| r.clone()).collect()
        };
        assert!(roles(&calls[0], 0).is_empty());
        assert_eq!((roles(&calls[1], 0), roles(&calls[1], 1)), (vec![String::from("resourcebody")], vec![String::from("resourcebody")]));
        assert_eq!((roles(&calls[2], 0), roles(&calls[2], 1)), (vec![String::from("resourcebody")], vec![String::from("resourcejacket")]));
        assert!(roles(&calls[3], 0).is_empty() && roles(&calls[3], 1).is_empty());
        assert_eq!(roles(&calls[4], 1), [String::from("resourcebody")]);
    }

    #[test]
    fn the_draws_after_a_list_another_ini_runs_wear_what_that_list_leaves_bound() {
        let part = "namespace = Mine\n[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nps-t0 = ResourceA\ndrawindexed = 3, 100, 0\nrun = CommandListRoute\ndrawindexed = 3, 103, 0\nps-t0 = ResourceB\ndrawindexed = 3, 106, 0\n[ResourceA]\nfilename = a.dds\n[ResourceB]\nfilename = b.dds\n";
        let routes = "namespace = Mine\n[CommandListRoute]\nResourceHeld = ref ps-t0\nps-t0 = ResourceMask\nrun = CustomShaderWater\nps-t0 = ResourceHeld\nps-t1 = ResourceMask\n[CustomShaderWater]\nps = water.hlsl\ndrawindexed = 3, 0, 0\n[ResourceMask]\nfilename = mask.dds\n[ResourceHeld]\n";
        let read = &draws_of(&[part, routes])[0];
        let worn = |first: u32| -> Vec<(u32, Option<String>)> {
            let call = read.calls.iter().find(|c| c.first_index == first).expect("drawn");
            call.bound.iter().flatten().flat_map(|way| way.registers.clone()).collect()
        };
        assert_eq!(worn(100), [(0, Some("resourcea".into()))]);
        assert_eq!(worn(103), [(0, Some("resourcea".into())), (1, Some(r"resource\mine\mask".into()))]);
        assert_eq!(worn(106), [(0, Some("resourceb".into())), (1, Some(r"resource\mine\mask".into()))]);
    }

    #[test]
    fn a_draw_on_a_palette_its_mod_builds_draws_each_file_set_another_ini_declares_under_its_way_and_nothing_where_a_way_binds_nothing() {
        let part = "namespace = Mine\n[Constants]\nglobal persist $v = 0\n[KeyV]\nkey = VK_F1\ntype = cycle\n$v = 0,1,2\n[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandList\\Theirs\\Build\nrun = CommandListPick\nvs-cb4 = ref Resource\\Theirs\\Current\ndrawindexed = 3, 0, 0\n\
             [CommandListPick]\nif $v == 0\n    ib = Resource\\Theirs\\I0\n    vb0 = Resource\\Theirs\\P0\nelif $v == 1\n    ib = Resource\\Theirs\\I1\n    vb0 = Resource\\Theirs\\P1\nelse\n    ib = null\n    vb0 = Resource\\Theirs\\P1\nendif\n";
        let theirs = "namespace = Theirs\n[CommandListBuild]\ncs-u0 = ResourceCurrent\nrun = CustomShaderB\n[CustomShaderB]\ncs = b.hlsl\ndispatch = 1, 1, 1\n[ResourceCurrent]\n\
             [ResourceI0]\nformat = DXGI_FORMAT_R32_UINT\nfilename = I0.buf\n[ResourceI1]\nformat = DXGI_FORMAT_R32_UINT\nfilename = I1.buf\n[ResourceP0]\nstride = 12\nfilename = P0.buf\n[ResourceP1]\nstride = 12\nfilename = P1.buf\n";
        let every = part.replace("elif $v == 1", "else").replace("else\n    ib = null\n    vb0 = Resource\\Theirs\\P1\nendif", "endif");
        for part in [part, &every] {
            let read = crate::read_together_beside(&crate::fixture::WWMI, &[(crate::fixture::WWMI.names)()], &[(r"Mods\A\Part\part.ini", part), (r"Mods\A\Rig\theirs.ini", theirs)], &[], &Default::default(), &Default::default());
            let mut files: Vec<(String, String)> = read.draws[0].calls.iter().map(|c| (c.source.index.as_ref().unwrap().file.clone(), c.source.vertex[0].as_ref().unwrap().file.clone())).collect();
            files.sort();
            assert_eq!(files, [(String::from("../Rig/I0.buf"), String::from("../Rig/P0.buf")), (String::from("../Rig/I1.buf"), String::from("../Rig/P1.buf"))]);
        }
    }

    fn picked(pick: &str) -> Vec<DrawCall> {
        let part = format!("namespace = Mine\n[Constants]\nglobal persist $v = 0\n[KeyV]\nkey = VK_F1\ntype = cycle\n$v = 0,1\n[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandList\\Theirs\\Build\nrun = CommandListPick\nvs-cb4 = ref Resource\\Theirs\\Current\ndrawindexed = 3, 0, 0\n[CommandListPick]\n{pick}\n[ResourceOwnI]\nformat = DXGI_FORMAT_R32_UINT\nfilename = O.buf\n[ResourceOwnP]\nstride = 12\nfilename = P.buf\n");
        let theirs = "namespace = Theirs\n[CommandListBuild]\ncs-u0 = ResourceCurrent\nrun = CustomShaderB\n[CustomShaderB]\ncs = b.hlsl\ndispatch = 1, 1, 1\n[ResourceCurrent]\n";
        draws_of(&[&part, theirs]).swap_remove(0).calls
    }

    #[test]
    fn a_way_binding_nothing_is_left_out_of_a_draw_on_a_built_palette_whatever_its_other_ways_bind() {
        let at = |v: i32| BTreeMap::from([(String::from(r"\mine\v"), v)]);
        for pick in ["if $v == 0\n    ib = null\nendif", "if $v == 0\n    vb0 = null\nendif", "if $v == 0\n    ib = null\nelse\n    ib = ResourceOwnI\n    vb0 = ResourceOwnP\nendif"] {
            let calls = picked(pick);
            assert_eq!(calls.len(), 1, "{pick}");
            assert_eq!((calls[0].condition.holds(&at(0)), calls[0].condition.holds(&at(1))), (false, true), "{pick}");
        }
    }

    #[test]
    fn a_draw_on_a_built_palette_whose_buffers_are_not_to_be_read_is_counted() {
        let drawn = |position: Slot| DrawCall { slots: vec![Slots { index: Slot::File, position }], ..DrawCall::drawn(0, 0, 3, None) };
        let mut read = super::super::Draws { calls: vec![drawn(Slot::Unread), drawn(Slot::File)], ..Default::default() };
        read.remaps.built.push(String::from("bones"));
        super::settle_beside(&mut read);
        assert_eq!(read.remaps.undrawn, 1);
    }

    #[test]
    fn each_draw_of_a_list_another_ini_holds_wears_what_is_bound_when_it_draws_under_that_inis_constants() {
        let part = "namespace = Mine\n[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandList\\Theirs\\Draw\n";
        let theirs = "namespace = Theirs\n[Constants]\nglobal persist $enabled = 1\n[CommandListDraw]\nif $enabled == 1\n    ps-t0 = ResourceHair\n    drawindexed = 3, 100, 0\n    ps-t0 = ResourceFace\n    drawindexed = 3, 103, 0\nendif\n[ResourceHair]\nfilename = hair.dds\n[ResourceFace]\nfilename = face.dds\n";
        let read = &draws_of(&[part, theirs])[0];
        let worn: Vec<_> = read.calls.iter().map(|c| (c.first_index, c.bound.iter().flatten().flat_map(|way| way.registers.clone()).collect::<Vec<_>>())).collect();
        assert_eq!(worn, [(100, vec![(0, Some(r"resource\theirs\hair".into()))]), (103, vec![(0, Some(r"resource\theirs\face".into()))])]);
    }

    const FILLED: [&str; 3] = [
        "namespace = Draw\n[CommandListBody]\nps-t3 = Resource\\Images\\BodyMorphed\ndrawindexed = 3, 100, 0\n",
        "namespace = Images\n[ResourceBody]\nfilename = body.dds\n[ResourceSkin]\nfilename = skin.dds\n[ResourceHair]\nfilename = hair.dds\n[ResourceBodyMorphed]\ntype = Texture2D\nmode = uav\n[ResourceHairMorphed]\nfilename = stale.dds\n",
        "namespace = Main\n[Constants]\nglobal persist $skin = 0\nglobal $init = 0\n[KeySkin]\nkey = VK_F1\ntype = cycle\n$skin = 0,1\n[Present]\nif $init == 0\n    run = CommandListInit\n    $init = 1\nendif\n\
         [CommandListInit]\nResource\\Images\\HairMorphed = copy Resource\\Images\\Hair\nif $skin == 0\n    Resource\\Images\\BodyMorphed = copy Resource\\Images\\Body\nelse\n    Resource\\Images\\BodyMorphed = copy Resource\\Images\\Skin\nendif\n",
    ];

    #[test]
    fn a_draw_wears_the_file_another_inis_present_copies_into_the_resource_it_binds_at_each_value_of_a_switch() {
        let part = "namespace = Mine\n[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandList\\Draw\\Body\n";
        let read = &draws_of(&[part, FILLED[0], FILLED[1], FILLED[2]])[0];
        let bound = read.calls[0].bound.as_ref().expect("its ways followed");
        let worn = |skin: i32| -> Vec<&str> {
            let at = BTreeMap::from([(String::from(r"\main\skin"), skin)]);
            bound.iter().filter(|b| b.condition.holds(&at)).flat_map(|b| &b.registers).filter_map(|(_, r)| r.as_deref()).collect()
        };
        assert_eq!((worn(0), worn(1)), (vec![r"resource\images\body"], vec![r"resource\images\skin"]));
    }

    #[test]
    fn a_resource_an_ini_with_no_namespace_fills_is_its_own_and_no_other_inis_of_the_same_name() {
        let filler = "[ResourceTex]\n[ResourceSrc]\nfilename = a.dds\n[Present]\nResourceTex = copy ResourceSrc\n";
        let part = "[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nps-t0 = ResourceTex\ndrawindexed = 3, 100, 0\n[ResourceTex]\nfilename = b.dds\n";
        let read = &draws_of(&[part, filler])[0];
        let worn: Vec<_> = read.calls[0].bound.iter().flatten().flat_map(|way| way.registers.clone()).collect();
        assert_eq!(worn, [(0, Some(String::from("resourcetex")))]);
    }

    #[test]
    fn a_hash_swap_of_a_resource_another_ini_fills_by_a_copy_swaps_in_the_copied_file() {
        let part = "namespace = Mine\n[TextureOverrideHair]\nhash = 000000bb\nthis = Resource\\Images\\HairMorphed\n";
        let read = &draws_of(&[part, FILLED[0], FILLED[1], FILLED[2]])[0];
        let swapped: Vec<(&str, Option<&str>)> = read.textures.iter().map(|t| (t.file.as_str(), t.hash.as_deref())).collect();
        assert_eq!(swapped, [("hair.dds", Some("000000bb"))]);
    }

    const SCREEN: [&str; 3] = [
        "namespace = Mine\n[Constants]\nglobal $object_detected = 0\n[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\n$object_detected = 1\nrun = CommandList\\Draw\\Body\n",
        "namespace = Draw\n[CommandListBody]\nps-t3 = ResourceWorld\nif $\\Vars\\screen == 1\n    ps-t3 = ResourceScreen\nendif\ndrawindexed = 3, 100, 0\n[ResourceWorld]\nfilename = world.dds\n[ResourceScreen]\nfilename = screen.dds\n",
        "namespace = Vars\n[Constants]\nglobal $screen\n",
    ];

    fn worn_under(main: &str) -> Vec<(u32, Option<String>)> {
        let read = &draws_of(&[SCREEN[0], SCREEN[1], SCREEN[2], main])[0];
        read.calls[0].bound.iter().flatten().flat_map(|way| way.registers.clone()).collect()
    }

    #[test]
    fn a_value_another_ini_computes_is_what_a_list_a_third_ini_holds_reads_in_the_draw_that_runs_it() {
        let main = "namespace = Main\n[Present]\n$\\Vars\\screen = 0\n";
        assert_eq!(worn_under(main), [(3, Some(String::from(r"resource\draw\world")))]);
    }

    #[test]
    fn a_branch_that_only_moves_bound_sheets_between_registers_is_another_shaders_layout_and_read_without() {
        let part = "[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\n$screen = 1\nps-t3 = ResourceBody\nps-t2 = ResourceMaterial\nif $screen == 1\nBODY\nendif\ndrawindexed = 3, 100, 0\n[ResourceBody]\nfilename = body.dds\n[ResourceMaterial]\nfilename = material.dds\n[ResourceTemp]\n";
        let worn = |body: &str| -> Vec<(u32, Option<String>)> {
            let read = &draws_of(&[&part.replace("BODY", body)])[0];
            read.calls[0].bound.iter().flatten().flat_map(|way| way.registers.clone()).collect()
        };
        let (body, material) = (Some(String::from("resourcebody")), Some(String::from("resourcematerial")));
        assert_eq!(worn("ResourceTemp = ps-t2\nps-t2 = ps-t3\nps-t3 = ResourceTemp\nps-t5 = null"), [(2, material.clone()), (3, body.clone())]);
        assert_eq!(worn("ResourceTemp = ps-t2\nps-t2 = ps-t3\nps-t3 = ResourceTemp\nendif\nps-t2 = ResourceTemp\nif $screen == 1"), [(2, material.clone()), (3, body.clone())]);
        assert_eq!(worn("ps-t2 = ps-t3"), [(2, body.clone()), (3, body.clone())]);
        assert_eq!(worn("ResourceTemp = ps-t2\nps-t2 = ps-t3\npost ps-t3 = ResourceTemp"), [(2, body.clone()), (3, body)]);
    }

    #[test]
    fn a_draw_of_a_list_another_ini_holds_wears_what_it_binds_at_each_value_of_a_switch_only_that_ini_declares() {
        let part = "namespace = Mine\n[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandList\\Theirs\\Draw\n";
        let theirs = "namespace = Theirs\n[Constants]\nglobal persist $hat = 0\n[KeyHat]\nkey = VK_F1\ntype = cycle\n$hat = 0,1\n[CommandListDraw]\nif $hat == 0\n    ps-t0 = ResourceBare\nelse\n    ps-t0 = ResourceHat\nendif\ndrawindexed = 3, 100, 0\n[ResourceBare]\nfilename = bare.dds\n[ResourceHat]\nfilename = hat.dds\n";
        let read = &draws_of(&[part, theirs])[0];
        let bound = read.calls[0].bound.as_ref().expect("its ways followed");
        let worn = |hat: i32| -> Vec<&str> {
            let at = BTreeMap::from([(String::from(r"\theirs\hat"), hat)]);
            bound.iter().filter(|b| b.condition.holds(&at)).flat_map(|b| &b.registers).filter_map(|(_, r)| r.as_deref()).collect()
        };
        assert_eq!((worn(0), worn(1)), (vec![r"resource\theirs\bare"], vec![r"resource\theirs\hat"]));
    }
}
