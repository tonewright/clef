// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! One draw read by itself: the ways to it, what each draws from and wears, and what it says to the draws around it.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use fx_hash::FxMap;
use xxmi_eval::{Binding, Run};
use xxmi_logic::{symbolic::Memo, Diagram};
use xxmi_program::{PictureFilter, Role, Target};
use xxmi_remaps::Reading;
use xxmi_shaded::Beside;
use xxmi_syntax::Register;

use super::super::ini::Ini;
use super::super::walked::{self, Entered, Walked};
use super::super::{Bound, Buffer, Condition, DrawCall, DrawSource, Shaded, Skeleton, Slot, Slots, STREAMS};
use super::super::buffers::Buffers;
use super::{alike::{Alike, Held}, gathered::Gathered, layered, pictured, redraws, slots::{Known, Streams}, stood, swapped, Palettes, Read, Registers, Roles, Sheets, Worn};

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
    pub(super) ways: Vec<Share>,
    pub(super) redrawn: Vec<redraws::Pending>,
    pub(super) remapped: BTreeSet<usize>,
    pub(super) game: Option<bool>,
    pub(super) alone: bool,
}

pub(super) struct Share {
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

impl Share {
    pub(super) fn of(self, one: Walked) -> Walked {
        let Share { source, slots, condition, bound, cut, skeleton, palettes, written_by, remapped, shaded, beside, lent } = self;
        let condition = condition.unwrap_or_else(|| one.call.condition.clone());
        let call = DrawCall { source, slots, condition, bound, cut, skeleton, palettes, written_by, remapped, shaded, ..one.call };
        Walked { call, beside, lent, ..one }
    }
}

enum Found {
    Elsewhere,
    Redrawn(redraws::Pending),
    Drawn(Drawn),
}

struct Drawn {
    way: usize,
    game: bool,
    empty: bool,
    buffers: usize,
    lent: Option<usize>,
    own: bool,
}

struct Buffered {
    streams: Streams,
    beside: usize,
    sources: [(usize, Option<usize>); 2],
}

#[derive(Default)]
struct Skeletons {
    writers: BTreeMap<String, BTreeSet<String>>,
    through: BTreeMap<(String, Option<String>), Option<bool>>,
}

struct Ran<'c, 'n> {
    runs: Vec<Run<'c>>,
    read: Vec<Read>,
    sheets: Cow<'n, [Option<u32>]>,
    roles: Cow<'n, [Option<(Role, &'n str)>]>,
    layers: layered::Layers<'c>,
}

type Folding = (Vec<Option<u32>>, Option<(bool, (u32, u32))>, Option<super::super::Fade>);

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
            let handed = |run: &Run| filed.is_none_or(|filed| run.drew() == Some(drew) && run.filed() == filed) && (one.composited || xxmi_eval::fade(&run.shaders) == one.call.fade);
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
            let folding = (sheets.to_vec(), filed.map(|filed| (filed, drew)), one.call.fade);
            if folded.as_ref().is_none_or(|(had, _)| *had != folding) {
                folded = Some((folding, layered::folded(every, &sheets, conditions)));
            }
            let layers = folded.as_ref().map(|(_, layers)| layers.clone()).unwrap_or_default();
            let read = super::reads(&runs, (self.skeleton_at, before), &self.palettes_at, (self.buffers, self.wearing), conditions);
            self.told(one, Ran { runs, read, sheets, roles, layers }, &memo)
        };
        group.iter().enumerate().map(ran).collect()
    }

    fn told<'c>(&self, one: &Walked, Ran { runs, read, sheets, roles, layers }: Ran<'c, '_>, memo: &Memo) -> Told {
        let Ini { conditions, host, .. } = self.ini;
        let (known, wearing, index, vertex, skeleton_at) = (&self.known, self.wearing, self.index, &self.vertex, self.skeleton_at);
        let (call, entry) = (&one.call, one.entered.entry);
        let mut told = Told { into: conditions.target_of(&runs), ..Told::default() };
        let mut gathered = Gathered::default();
        let Skeletons { mut writers, mut through } = Skeletons::default();
        let always = |run: &Run| conditions.condition(&run.when).is_always();
        let mut sheets_read: FxMap<(u32, &str), bool> = FxMap::default();
        let mut sheet = |slot: u32, held: &Binding<'c>| {
            let (Some(Some(_)), Binding::Resource(name)) = (sheets.get(slot as usize), held) else { return false };
            *sheets_read.entry((slot, name)).or_insert_with(|| conditions.named(slot).is_some_and(|register| xxmi_shaded::unread_sheet(register, held, host, (self.shading, &self.skins))))
        };
        let stream = |slot: u32| Some(slot) == index || vertex.contains(&Some(slot));
        let follows = |slot: u32| sheets.get(slot as usize).is_some_and(Option::is_some) || roles.get(slot as usize).is_some_and(Option::is_some) || self.pictures.get(slot as usize).is_some_and(Option::is_some);
        let (mut found, mut buffers, mut shades, mut worn) = (Alike::new(), Alike::new(), Alike::new(), Alike::new());
        let followed = !runs.is_empty();
        let (mut bare, mut into_own, mut game) = (false, false, Some(true));
        for (run, (read, writer)) in runs.iter().zip(read) {
            let at = found.once(Held::whole(run, &mut sheet), || {
                let own = told.into.is_none() && xxmi_shaded::lands_elsewhere(run, conditions);
                into_own |= own;
                if own && !xxmi_shaded::apart(run, conditions) {
                    return Found::Elsewhere;
                }
                let at = buffers.once(Held::streams(run, &stream), || self.buffers_of(run, &mut gathered));
                let Buffered { streams, sources, .. } = &buffers[at];
                if let Some(redrawn) = redraws::read(known, run, call, (entry, index, streams)) {
                    return Found::Redrawn(redrawn);
                }
                told.remapped.extend(wearing.remap(run, skeleton_at));
                if let Skeleton::Mod(name) = &read.0 {
                    writers.entry(name.clone()).or_default().insert(writer.unwrap_or_default());
                }
                let shade = shades.once(Held::shaded(run, &stream, &mut sheet), || {
                    let shaded = xxmi_shaded::shaded(run, conditions, host, self.shading, (&self.skins, &sheets), layered::of(&layers, run));
                    (shaded.as_ref().is_some_and(Shaded::ships), gathered.shade(shaded))
                });
                let (own, shade) = shades[shade];
                let (source, lent) = sources[usize::from(own)];
                if let Skeleton::Mod(name) = &read.0 {
                    wearing.through(run, skeleton_at, through.entry((name.clone(), self.ids(gathered.source(source)))));
                }
                let slots = Slots { index: streams.index.clone(), position: streams.vertex[0].clone() };
                let fills = |slot: &Slot| !matches!(slot, Slot::Nothing | Slot::Unread);
                let empty = !fills(&slots.index) || !fills(&slots.position) || matches!(slots.index, Slot::Computed(_));
                let way = gathered.way(source, read, shade);
                slots.add_to(&mut gathered.at(way).slots);
                Found::Drawn(Drawn { way, game: redraws::game_drawn(run, call, (index, streams)), empty, buffers: at, lent, own })
            });
            let drawn = match &found[at] {
                Found::Elsewhere => continue,
                Found::Redrawn(redrawn) => {
                    told.redrawn.push(redrawn.under(|| always(run)));
                    continue;
                }
                Found::Drawn(drawn) => drawn,
            };
            let Buffered { streams, beside, .. } = &buffers[drawn.buffers];
            game = game.filter(|_| drawn.game).map(|all| all && always(run));
            let rested = match streams.computed() {
                true => known.rested(run, (entry, call), (index, vertex), &streams.beside, memo).map(|ways| ways.into_iter().map(|(beside, when)| (gathered.placed(beside), when)).collect()),
                false => Some(vec![(*beside, run.when.clone().into_owned())]),
            };
            let rested: Vec<(usize, Diagram<bool>)> = rested.filter(|_| !drawn.empty).unwrap_or_else(|| {
                bare = true;
                Vec::new()
            });
            let wears = worn.once(Held::worn(run, &follows, drawn.own), || gathered.worn(self.worn(run, drawn.own, (&sheets, &roles))));
            let way = gathered.at(drawn.way);
            way.only &= run.tested;
            rested.into_iter().for_each(|(beside, when)| way.besides.add(beside, &when));
            if let Some(lent) = drawn.lent {
                way.lent.add(lent, &run.when);
            }
            way.worn.add(worn[wears], &run.when);
        }
        let mut ways = gathered.ways();
        told.alone = ways.is_empty();
        if told.alone && (into_own || !told.redrawn.is_empty()) {
            return told;
        }
        super::shaded_alike(&mut ways);
        told.game = game.filter(|_| followed && !told.alone);
        let skeletons = Skeletons { writers, through };
        told.ways = self.shares(ways, call, (&skeletons, bare, followed));
        told
    }

    fn shares(&self, mut ways: super::Ways, call: &DrawCall, (skeletons, bare, followed): (&Skeletons, bool, bool)) -> Vec<Share> {
        let Ini { conditions, host, .. } = self.ini;
        // Each run's condition is its path through the branches and the case of each binding, so it already lies inside the
        // draw's; and-ing the two again only spells contradictions a condition cannot absorb.
        let split = ways.len() > 1;
        if ways.is_empty() {
            ways.push(Default::default());
        }
        let share = |((source, (skeleton, palettes), shaded), by, slots, (besides, lent)): super::One| {
            let written_by = super::written_by(&skeletons.writers, &skeleton);
            let remapped = skeleton.as_deref().and_then(|name| *skeletons.through.get(&(name.to_string(), self.ids(&source)))?);
            let own = split.then(|| conditions.condition(&super::either(&by)));
            let condition = own.as_ref().unwrap_or(&call.condition);
            let (beside, lent) = (super::drawing(super::settled(besides, conditions), bare), super::drawing(super::settled(super::rest_own(lent, &by), conditions), false));
            let cut = super::cut(&by, condition, conditions, host);
            let bound = followed.then(|| super::bound_of(by, condition, conditions));
            Share { source, slots, condition: own, bound, cut, skeleton, palettes, written_by, remapped, shaded, beside, lent }
        };
        ways.into_iter().map(share).collect()
    }

    fn ids(&self, source: &DrawSource) -> Option<String> {
        source.vertex.get(self.wearing.ids? as usize)?.as_ref().map(|blend| blend.file.clone())
    }

    fn buffers_of(&self, run: &Run, gathered: &mut Gathered) -> Buffered {
        let streams = self.known.streams(run, self.index, &self.vertex);
        let source = |own: bool| DrawSource { index: self.file(run, self.index, own), vertex: self.vertex.map(|at| self.file(run, at, own)) };
        let (mods, beside) = (source(false), &streams.beside);
        let lent = DrawSource { index: beside.index.clone().filter(|_| mods.index.is_none()), vertex: std::array::from_fn(|at| beside.vertex[at].clone().filter(|_| mods.vertex[at].is_none())) };
        let lent = (lent != DrawSource::default()).then(|| gathered.placed(lent));
        Buffered { beside: gathered.placed(beside.clone()), sources: [(gathered.placed(mods), lent), (gathered.placed(source(true)), None)], streams }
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
