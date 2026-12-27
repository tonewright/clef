// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What each call draws from and what it wears: the buffers and the `ps-tN` sheets the ways to it bound.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use super::buffers::Buffers;
use super::ini::Ini;
use super::walked::{self, Entered, Walked};
use super::{Bound, Condition, DrawCall, DrawSource, Shaded, Skeleton, Slot, Slots, STREAMS};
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
type Palettes = Vec<(String, Skeleton)>;
type Read = ((Skeleton, Palettes), Option<String>);
type Way = (DrawSource, (Skeleton, Palettes), Option<Shaded>);
type Besides = Vec<(DrawSource, Diagram<bool>)>;
type Ways = Vec<(Way, By, Vec<Slots>, (Besides, Besides))>;

// A draw whose runs agree keeps its condition untouched. One whose runs bind different buffers, or read different palettes
// at a register the framework names the game's at, becomes one draw per buffers and palettes, under the runs that bound
// them.
pub(super) fn sourced(walked: Vec<Walked>, earlier: &BTreeMap<usize, Vec<usize>>, ini: Ini<'_>, buffers: &Buffers, ran: &Forwards, shading: &xxmi_shaded::Beside) -> (Vec<Walked>, super::Redrawn, (BTreeSet<String>, Rewriting)) {
    let Ini { conditions, host, .. } = ini;
    // Asked once for the whole file rather than by name for every run of every call.
    let index = conditions.slot(Register::Index.prefix());
    let vertex: [Option<u32>; STREAMS] = std::array::from_fn(|at| conditions.slot(&Register::Vertex.name(at as u32)));
    let skeleton_at = host.framework().merger.as_ref().and_then(|merger| conditions.slot(merger.palettes().0));
    let file = |name: &str| buffers.declared(name).map(|b| b.file.as_str());
    let wearing = Reading { file: &file, ran, ids: ids_at(conditions, host) };
    let mut remapped = Rewriting::new();
    let palettes_at: Vec<(&str, Option<u32>)> = host.framework().merger.as_ref().into_iter().flat_map(|merger| merger.palettes().1).map(|at| (at, conditions.slot(at))).collect();
    let known = slots::Known::new(ini, buffers, vertex[0]);
    let named = conditions.sheet_registers();
    let roled: Vec<Option<(Role, &str)>> =
        conditions.sheet_roles().into_iter().map(|said| said.and_then(|(namespace, spelled, own)| Some((host.framework().role_of(namespace, spelled)?, own)))).collect();
    let pictures = conditions.sheet_pictures();
    let binds_sheets = named.iter().any(Option::is_some) || roled.iter().any(Option::is_some) || pictures.iter().any(Option::is_some);
    let skins = ini.skins();
    let file = |run: &Run, slot: Option<u32>, own_shader: bool| {
        let slot = slot?;
        run.bound.iter().find(|(had, _)| *had == slot).and_then(|(_, held)| match held {
            Binding::Resource(name) if own_shader => known.file_named(name),
            Binding::Resource(name) => buffers.buffer(name).or_else(|| known.copied_by_pass(name)),
            _ => None,
        })
    };
    let worn = |run: &Run, own_shader: bool, (sheets, roles): Sheets| -> Worn {
        if !binds_sheets {
            return (Vec::new(), Vec::new(), Vec::new(), Vec::new(), stood::worn(run, buffers, ini));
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
        (registers, set, pictured::worn(run, &pictures), swapped::worn(run, sheets, conditions), stood::worn(run, buffers, ini))
    };
    let left = left::left((&walked, earlier), conditions, &|run, before| skeleton(run, skeleton_at, (buffers, wearing), before));
    let mut out = Vec::with_capacity(walked.len());
    let mut redraws = redraws::Redraws::default();
    let mut only: Vec<bool> = Vec::new();
    let mut writers: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut through: BTreeMap<(String, Option<String>), Option<bool>> = BTreeMap::new();
    let ids = |source: &DrawSource| source.vertex.get(wearing.ids? as usize)?.as_ref().map(|blend| blend.file.clone());
    let entered: Vec<(Entered, (u32, u32))> = walked.iter().map(|one| (one.entered, (one.call.count, one.call.first_index))).collect();
    let groups = groups(&walked);
    let ran = |group: &std::ops::Range<usize>| -> Vec<Ran> {
        let (Entered { entry, line, beside, .. }, _) = entered[group.start];
        let overlaid = conditions.shaders_at(entry, line, beside).into_iter().any(xxmi_shaded::overlays);
        let mut base = Some(conditions.runs_beside(entry, line, beside));
        let mut read: Option<(Vec<Option<u32>>, Vec<Run>)> = None;
        let mut folded: Option<(Folding, layered::Layers)> = None;
        let before = entry.and_then(|entry| left.get(&entry)).unwrap_or(&Skeleton::Game);
        group.clone().map(|k| {
            let (Entered { filed, .. }, drew) = entered[k];
            let handed = |run: &Run| filed.is_none_or(|filed| run.drew() == Some(drew) && run.filed() == filed);
            let all: Vec<Run> = shared(&mut base, k + 1 == group.end, &handed);
            let shaders = buffered(&all, shading);
            let (sheets, roles) = (unbuffered(&named, &shaders), unbuffered(&roled, &shaders));
            let (runs, every) = match overlaid {
                true => {
                    if read.as_ref().is_none_or(|(had, _)| **had != *sheets) {
                        read = Some((sheets.to_vec(), conditions.runs_beside_reading(entry, line, beside, &|slot| sheets.get(slot as usize).is_none_or(Option::is_none))));
                    }
                    layered::split(read.iter().flat_map(|(_, runs)| runs).filter(|run| handed(run)).cloned(), all)
                }
                false => (all, Vec::new()),
            };
            let folding = (sheets.to_vec(), filed.map(|filed| (filed, drew)));
            if folded.as_ref().is_none_or(|(had, _)| *had != folding) {
                folded = Some((folding, layered::folded(every, &sheets, conditions)));
            }
            let layers = folded.as_ref().map(|(_, layers)| layers.clone()).unwrap_or_default();
            let read = reads(&runs, (skeleton_at, before), &palettes_at, (buffers, wearing), conditions);
            Ran { runs, read, sheets, roles, layers }
        })
        .collect()
    };
    let mut prepared = groups.chunks(side_by_side::width() * WINDOW).flat_map(|window| side_by_side::side_by_side(window, ran)).flatten();
    for (mut one, Ran { runs, read, sheets, roles, layers }) in walked.into_iter().zip(&mut prepared) {
        let mut gathered = gathered::Gathered::default();
        only.clear();
        writers.clear();
        through.clear();
        let followed = !runs.is_empty();
        let mut bare = false;
        let mut into_own = false;
        let mut game = Some(true);
        one.call.into = conditions.target_of(&runs);
        let (call, entry) = (&one.call, one.entered.entry);
        for (run, (read, writer)) in runs.into_iter().zip(read) {
            let own = call.into.is_none() && xxmi_shaded::lands_elsewhere(&run, conditions);
            into_own |= own;
            if own && !xxmi_shaded::apart(&run, conditions) || redraws.read(&known, &run, call, (entry, index, &vertex)) {
                continue;
            }
            game = game.zip(redraws::Redraws::game_drawn(&known, &run, call, (index, &vertex))).map(|(all, now)| all && now);
            if let Some(by) = wearing.remap(&run, skeleton_at) {
                remapped.entry(call.component).or_default().insert(by);
            }
            if let Skeleton::Mod(name) = &read.0 {
                writers.entry(name.clone()).or_default().insert(writer.unwrap_or_default());
            }
            let slots = Slots { index: known.held(&run, index), position: known.held(&run, vertex[0]) };
            let beside = DrawSource { index: known.beside(&run, index), vertex: vertex.map(|at| known.beside(&run, at)) };
            let rested = known.rested(&run, (entry, call), (index, &vertex), &beside);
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
            redraws.tentative(call, always, out.len()..out.len() + ways.len());
        }
        // Each run's condition is its path through the branches and the case of each binding, so it already lies inside the
        // draw's; and-ing the two again only spells contradictions a condition cannot absorb.
        let split = ways.len() > 1;
        if ways.is_empty() {
            ways.push(Default::default());
        }
        let (last, mut left) = (ways.len() - 1, Some(one));
        for (at, ((source, (skeleton, palettes), shaded), by, slots, (besides, lent))) in ways.into_iter().enumerate() {
            let Some(one) = (if at == last { left.take() } else { left.clone() }) else { break };
            let written_by = written_by(&writers, &skeleton);
            let remapped = skeleton.as_deref().and_then(|name| *through.get(&(name.to_string(), ids(&source)))?);
            let condition = if split { conditions.condition(&either(&by)) } else { one.call.condition.clone() };
            let (beside, lent) = (drawing(settled(besides, conditions), bare), drawing(settled(rest_own(lent, &by), conditions), false));
            let cut = cut(&by, &condition, conditions, host);
            let bound = followed.then(|| bound_of(by, &condition, conditions));
            let call = DrawCall { source, slots, condition, bound, cut, skeleton, palettes, written_by, remapped, shaded, ..one.call };
            out.push(Walked { call, beside, lent, ..one });
        }
    }
    redraws.game_ranges(&mut out);
    (out, redraws.done(), (known.waiting.into_inner(), remapped))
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

struct Ran<'c, 'n> {
    runs: Vec<Run<'c>>,
    read: Vec<Read>,
    sheets: Cow<'n, [Option<u32>]>,
    roles: Cow<'n, [Option<(Role, &'n str)>]>,
    layers: layered::Layers<'c>,
}

const WINDOW: usize = 8;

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
