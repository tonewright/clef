// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! One draw read by itself: the ways to it, what each draws from and wears, and what it says to the draws around it.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use xxmi_eval::{Binding, Run};
use xxmi_logic::symbolic::Memo;
use xxmi_program::{PictureFilter, Role, Target};
use xxmi_remaps::Reading;
use xxmi_shaded::Beside;
use xxmi_syntax::Register;

use super::super::ini::Ini;
use super::super::walked::{self, Entered, Walked};
use super::super::{Bound, Buffer, Condition, DrawCall, DrawSource, Shaded, Skeleton, Slot, Slots, STREAMS};
use super::super::buffers::Buffers;
use super::{gathered::Gathered, layered, pictured, redraws, slots::Known, stood, swapped, Palettes, Read, Registers, Roles, Sheets, Worn};

pub(super) struct Reader<'a> {
    ini: Ini<'a>,
    buffers: &'a Buffers,
    wearing: Reading<'a>,
    shading: &'a Beside<'a>,
    known: Known<'a>,
    index: Option<u32>,
    vertex: [Option<u32>; STREAMS],
    pub(super) skeleton_at: Option<u32>,
    palettes_at: Vec<(&'a str, Option<u32>)>,
    named: Vec<Option<u32>>,
    roled: Vec<Option<(Role, &'a str)>>,
    pictures: Vec<Option<&'a PictureFilter>>,
    skins: BTreeSet<String>,
}

#[derive(Default)]
pub(super) struct Told {
    pub(super) into: Option<Target>,
    pub(super) ways: Vec<Way>,
    pub(super) redrawn: Vec<redraws::Pending>,
    pub(super) remapped: BTreeSet<usize>,
    pub(super) game: Option<bool>,
    pub(super) alone: bool,
}

pub(super) struct Way {
    source: DrawSource,
    slots: Vec<Slots>,
    condition: Option<Condition>,
    bound: Option<Vec<Bound>>,
    cut: Option<Condition>,
    skeleton: Skeleton,
    palettes: Palettes,
    written_by: Option<String>,
    remapped: Option<bool>,
    shaded: Option<Shaded>,
    beside: Option<walked::Besides>,
    lent: Option<walked::Besides>,
}

impl Way {
    pub(super) fn of(self, one: Walked) -> Walked {
        let Way { source, slots, condition, bound, cut, skeleton, palettes, written_by, remapped, shaded, beside, lent } = self;
        let condition = condition.unwrap_or_else(|| one.call.condition.clone());
        let call = DrawCall { source, slots, condition, bound, cut, skeleton, palettes, written_by, remapped, shaded, ..one.call };
        Walked { call, beside, lent, ..one }
    }
}

struct Ran<'c, 'n> {
    runs: Vec<Run<'c>>,
    read: Vec<Read>,
    sheets: Cow<'n, [Option<u32>]>,
    roles: Cow<'n, [Option<(Role, &'n str)>]>,
    layers: layered::Layers<'c>,
}

type Folding = (Vec<Option<u32>>, Option<(bool, (u32, u32))>);

impl<'a> Reader<'a> {
    pub(super) fn new(ini: Ini<'a>, buffers: &'a Buffers, wearing: Reading<'a>, shading: &'a Beside<'a>) -> Self {
        let Ini { conditions, host, .. } = ini;
        let vertex: [Option<u32>; STREAMS] = std::array::from_fn(|at| conditions.slot(&Register::Vertex.name(at as u32)));
        let merger = host.framework().merger.as_ref();
        let role = |(namespace, spelled, own)| Some((host.framework().role_of(namespace, spelled)?, own));
        Reader {
            ini,
            buffers,
            wearing,
            shading,
            known: Known::new(ini, buffers, vertex[0]),
            index: conditions.slot(Register::Index.prefix()),
            vertex,
            skeleton_at: merger.and_then(|merger| conditions.slot(merger.palettes().0)),
            palettes_at: merger.into_iter().flat_map(|merger| merger.palettes().1).map(|at| (at, conditions.slot(at))).collect(),
            named: conditions.sheet_registers(),
            roled: conditions.sheet_roles().into_iter().map(|said| said.and_then(role)).collect(),
            pictures: conditions.sheet_pictures(),
            skins: ini.skins(),
        }
    }

    pub(super) fn waiting(self) -> BTreeSet<String> {
        self.known.waiting()
    }

    pub(super) fn read(&self, group: &[Walked], left: &BTreeMap<usize, Skeleton>) -> Vec<Told> {
        let conditions = self.ini.conditions;
        let Entered { entry, line, beside, .. } = group[0].entered;
        let overlaid = conditions.shaders_at(entry, line, beside).into_iter().any(xxmi_shaded::overlays);
        let mut base = Some(conditions.runs_beside(entry, line, beside));
        let mut read: Option<(Vec<Option<u32>>, Vec<Run>)> = None;
        let mut folded: Option<(Folding, layered::Layers)> = None;
        let before = entry.and_then(|entry| left.get(&entry)).unwrap_or(&Skeleton::Game);
        let memo = Memo::new(Vec::new());
        let ran = |(k, one): (usize, &Walked)| {
            let (filed, drew) = (one.entered.filed, (one.call.count, one.call.first_index));
            let handed = |run: &Run| filed.is_none_or(|filed| run.drew() == Some(drew) && run.filed() == filed);
            let all: Vec<Run> = shared(&mut base, k + 1 == group.len(), &handed);
            let shaders = super::buffered(&all, self.shading);
            let (sheets, roles) = (super::unbuffered(&self.named, &shaders), super::unbuffered(&self.roled, &shaders));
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
            let read = super::reads(&runs, (self.skeleton_at, before), &self.palettes_at, (self.buffers, self.wearing), conditions);
            self.told(one, Ran { runs, read, sheets, roles, layers }, &memo)
        };
        group.iter().enumerate().map(ran).collect()
    }

    fn told(&self, one: &Walked, Ran { runs, read, sheets, roles, layers }: Ran, memo: &Memo) -> Told {
        let Ini { conditions, host, .. } = self.ini;
        let (known, wearing, index, vertex, skeleton_at) = (&self.known, self.wearing, self.index, &self.vertex, self.skeleton_at);
        let (call, entry) = (&one.call, one.entered.entry);
        let mut told = Told { into: conditions.target_of(&runs), ..Told::default() };
        let mut gathered = Gathered::default();
        let mut only: Vec<bool> = Vec::new();
        let mut writers: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut through: BTreeMap<(String, Option<String>), Option<bool>> = BTreeMap::new();
        let ids = |source: &DrawSource| source.vertex.get(wearing.ids? as usize)?.as_ref().map(|blend| blend.file.clone());
        let followed = !runs.is_empty();
        let (mut bare, mut into_own, mut game) = (false, false, Some(true));
        for (run, (read, writer)) in runs.into_iter().zip(read) {
            let own = told.into.is_none() && xxmi_shaded::lands_elsewhere(&run, conditions);
            into_own |= own;
            if own && !xxmi_shaded::apart(&run, conditions) {
                continue;
            }
            if let Some(redrawn) = redraws::read(known, &run, call, (entry, index, vertex)) {
                told.redrawn.push(redrawn);
                continue;
            }
            game = game.zip(redraws::game_drawn(known, &run, call, (index, vertex))).map(|(all, now)| all && now);
            told.remapped.extend(wearing.remap(&run, skeleton_at));
            if let Skeleton::Mod(name) = &read.0 {
                writers.entry(name.clone()).or_default().insert(writer.unwrap_or_default());
            }
            let slots = Slots { index: known.held(&run, index), position: known.held(&run, vertex[0]) };
            let beside = DrawSource { index: known.beside(&run, index), vertex: vertex.map(|at| known.beside(&run, at)) };
            let rested = known.rested(&run, (entry, call), (index, vertex), &beside, memo);
            let fills = |slot: &Slot| !matches!(slot, Slot::Nothing | Slot::Unread);
            let empty = !fills(&slots.index) || !fills(&slots.position) || matches!(slots.index, Slot::Computed(_)) || rested.is_none();
            bare |= empty;
            let shaded = xxmi_shaded::shaded(&run, conditions, host, self.shading, (&self.skins, &sheets), layered::of(&layers, &run));
            let own = shaded.as_ref().is_some_and(Shaded::ships);
            let source = (DrawSource { index: self.file(&run, index, own), vertex: vertex.map(|at| self.file(&run, at, own)) }, read, shaded);
            if let Skeleton::Mod(name) = &source.1 .0 {
                wearing.through(&run, skeleton_at, through.entry((name.clone(), ids(&source.0))));
            }
            let registers = self.worn(&run, own, (&sheets, &roles));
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
        told.alone = ways.is_empty();
        if told.alone && (into_own || !told.redrawn.is_empty()) {
            return told;
        }
        ways.iter_mut().zip(&only).for_each(|(((_, _, shaded), ..), only)| shaded.iter_mut().filter(|shaded| shaded.ships()).for_each(|shaded| shaded.only = *only));
        super::shaded_alike(&mut ways);
        told.game = game.filter(|_| followed && !told.alone);
        // Each run's condition is its path through the branches and the case of each binding, so it already lies inside the
        // draw's; and-ing the two again only spells contradictions a condition cannot absorb.
        let split = ways.len() > 1;
        if ways.is_empty() {
            ways.push(Default::default());
        }
        let way = |((source, (skeleton, palettes), shaded), by, slots, (besides, lent)): super::One| {
            let written_by = super::written_by(&writers, &skeleton);
            let remapped = skeleton.as_deref().and_then(|name| *through.get(&(name.to_string(), ids(&source)))?);
            let own = split.then(|| conditions.condition(&super::either(&by)));
            let condition = own.as_ref().unwrap_or(&call.condition);
            let (beside, lent) = (super::drawing(super::settled(besides, conditions), bare), super::drawing(super::settled(super::rest_own(lent, &by), conditions), false));
            let cut = super::cut(&by, condition, conditions, host);
            let bound = followed.then(|| super::bound_of(by, condition, conditions));
            Way { source, slots, condition: own, bound, cut, skeleton, palettes, written_by, remapped, shaded, beside, lent }
        };
        told.ways = ways.into_iter().map(way).collect();
        told
    }

    fn file(&self, run: &Run, slot: Option<u32>, own_shader: bool) -> Option<Buffer> {
        let slot = slot?;
        run.bound.iter().find(|(had, _)| *had == slot).and_then(|(_, held)| match held {
            Binding::Resource(name) if own_shader => self.known.file_named(name),
            Binding::Resource(name) => self.buffers.buffer(name).or_else(|| self.known.copied_by_pass(name)),
            _ => None,
        })
    }

    fn worn(&self, run: &Run, own_shader: bool, (sheets, roles): Sheets) -> Worn {
        let Reader { ini, buffers, .. } = *self;
        if !self.binds_sheets() {
            return (Vec::new(), Vec::new(), Vec::new(), Vec::new(), stood::worn(run, buffers, ini));
        }
        let mut registers: Registers = run
            .bound
            .iter()
            .filter_map(|(slot, held)| {
                let register = sheets.get(*slot as usize).copied().flatten()?;
                match held {
                    Binding::Resource(name) => Some((register, Some(name.to_string()))),
                    Binding::Null => (!own_shader).then(|| (register, Some(String::from(super::super::texture::NULL)))),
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
        (registers, set, pictured::worn(run, &self.pictures), swapped::worn(run, sheets, ini.conditions), stood::worn(run, buffers, ini))
    }

    fn binds_sheets(&self) -> bool {
        self.named.iter().any(Option::is_some) || self.roled.iter().any(Option::is_some) || self.pictures.iter().any(Option::is_some)
    }
}

fn shared<'c>(base: &mut Option<Vec<Run<'c>>>, last: bool, handed: &dyn Fn(&Run) -> bool) -> Vec<Run<'c>> {
    match last {
        true => base.take().unwrap_or_default().into_iter().filter(|run| handed(run)).collect(),
        false => base.iter().flatten().filter(|run| handed(run)).cloned().collect(),
    }
}
