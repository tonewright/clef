// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use xxmi_framework_table::Framework;
use xxmi_host::{Host, Scene};
use xxmi_logic::expr::{self, Value};
use xxmi_program::{Program, Stmt};

use crate::concrete::{self, pressing::{Guarding, Keys}, Column, Wired};

/// What each ini of a load set holds, by variable name.
pub type Named = Vec<BTreeMap<String, Value>>;

/// A click of a mod's own menu: what holds while its inis come to rest, and the places clicked in turn.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Click<'a> {
    pub pinned: &'a BTreeMap<String, f64>,
    pub places: &'a [(f64, f64)],
}

/// A `[Key*]` section a press fires: its ini and its place among the ini's keys, forward or back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fired {
    pub ini: usize,
    pub key: usize,
    pub back: bool,
}

/// Each of `clicks` taken as the loader takes one: the mod's inis run to rest with the
/// cursor off the window and the click's `pinned` held, but what a key `fired` writes, then at each of its places the
/// cursor at rest there for a frame, each `[Key*]` section `fired` pressed in that order, one frame more and a held key let
/// go. What each ini's variables hold before the last place's click and after it, by name; `None` where the inis never
/// come to rest.
pub fn clicked(programs: &[&Program], hosts: &[&dyn Host], fired: &[Fired], clicks: &[Click]) -> Vec<Option<[Named; 2]>> {
    let wired = concrete::clicking(programs);
    let columns = columns(programs, hosts);
    let placed = |at: (f64, f64)| -> Vec<Column> { columns.iter().zip(programs).zip(hosts).map(|((column, program), host)| cursor(column, (program, *host), at)).collect() };
    let away = placed(AWAY);
    let written: Vec<&str> = fired.iter().flat_map(|fired| {
        let program = programs[fired.ini];
        program.keys()[fired.key].lists.iter().map(|(slot, _)| program.index.names[*slot].as_str())
    }).collect();
    clicks
        .iter()
        .map(|click| {
            let places: Vec<Vec<Column>> = click.places.iter().map(|&at| placed(at)).collect();
            let pinned: BTreeMap<String, f64> = click.pinned.iter().filter(|(name, _)| !written.iter().any(|w| w.eq_ignore_ascii_case(name))).map(|(name, value)| (name.clone(), *value)).collect();
            concrete::pressing::clicked((&wired, &away), &places, (programs, hosts), &pinned, fired).map(|sides| sides.map(|values| named(programs, &wired, &values)))
        })
        .collect()
}

/// A mod's inis at rest with the model drawn and the cursor off the window, to press its keys on.
pub struct Pressing<'a> {
    programs: Vec<&'a Program>,
    wired: Wired,
    columns: Vec<Column>,
    blank: Vec<Column>,
    fallback: Vec<Value>,
    sections: Vec<(usize, usize, bool)>,
}

/// What the loader holds between two presses.
#[derive(Debug, Clone)]
pub struct Stood {
    values: Vec<Option<Value>>,
    bound: Vec<Option<Value>>,
    keys: Keys,
    wrote: BTreeSet<(usize, (usize, usize))>,
}

impl<'a> Pressing<'a> {
    /// `programs` in the order the loader loads them, and what they hold at rest. A number that never rests, such as a
    /// count of frames, is unknown.
    pub fn start(framework: &Framework, programs: Vec<&'a Program>) -> (Self, Stood) {
        let scenes: Vec<Scene> = programs.iter().map(|program| Scene::drawing(framework, program)).collect();
        let hosts: Vec<&dyn Host> = scenes.iter().map(|scene| scene as &dyn Host).collect();
        let wired = concrete::clicking(&programs);
        let columns: Vec<Column> = columns(&programs, &hosts).iter().zip(&programs).zip(&hosts).map(|((column, program), host)| cursor(column, (program, *host), AWAY)).collect();
        let blank = columns.iter().map(|column| column.iter().map(|sets| sets.iter().map(|set| vec![Value::Unknown; set.len()]).collect()).collect()).collect();
        let sections = xxmi_host::order(&programs, &hosts, false);
        let (values, bound) = concrete::pressing::rested((&wired, &columns), (&programs, &hosts), &sections);
        let fallback = concrete::fallbacks(&wired, &programs, &hosts);
        (Self { programs, wired, columns, blank, fallback, sections }, Stood { values, bound, keys: Keys::default(), wrote: BTreeSet::new() })
    }

    /// `fired` pressed in that order in one frame and let go in the next, then the inis at rest again. A `condition` is
    /// asked of the variables `guarding` alone: one that hangs on anything else is met.
    pub fn press(&self, stood: &mut Stood, fired: &[Fired], guarding: &BTreeSet<String>) {
        let held: BTreeSet<usize> = self.programs.iter().zip(&self.wired.map).flat_map(|(program, map)| {
            program.index.names.iter().zip(map).filter(|(name, _)| guarding.contains(&name.to_ascii_lowercase())).map(|(_, &gid)| gid)
        }).collect();
        let guarding = Guarding { held: &held, blank: &self.blank };
        let Stood { values, bound, keys, wrote } = stood;
        *wrote = concrete::pressing::pressed((&self.wired, &self.columns), (&self.programs, &self.fallback), &self.sections, ((values, bound), keys), (fired, &guarding));
    }

    /// What the ini at `ini` holds in its variable `name`: unknown where nothing here writes it, none where it names none so.
    pub fn value(&self, stood: &Stood, ini: usize, name: &str) -> Option<Value> {
        self.cell(ini, name).map(|cell| stood.values[cell].unwrap_or(self.fallback[cell]))
    }

    /// How many of the sections the last press fired wrote the variable `name` of the ini at `ini`.
    pub fn wrote(&self, stood: &Stood, ini: usize, name: &str) -> usize {
        self.cell(ini, name).map_or(0, |cell| stood.wrote.iter().filter(|(had, _)| *had == cell).count())
    }

    /// Each variable the `[Key*]` sections of the ini at `ini` write, `true`, or read to decide what they write: the ini
    /// that names it, one whose list they run among them, and its name there.
    pub fn moves(&self, ini: usize) -> Vec<(usize, &str, bool)> {
        let program = self.programs[ini];
        let mut found: Vec<(usize, usize, bool)> = Vec::new();
        let mut open: Vec<(usize, usize)> = Vec::new();
        let read = |at: usize, value: expr::Expr, found: &mut Vec<(usize, usize, bool)>| {
            let mut slots = Vec::new();
            expr::reads(&self.programs[at].nodes, value, &mut slots, &mut Vec::new());
            found.extend(slots.into_iter().map(|slot| (at, slot, false)));
        };
        for (k, key) in program.keys().iter().enumerate() {
            found.extend(key.lists.iter().map(|(slot, _)| (ini, *slot, true)));
            key.conditions.iter().flatten().for_each(|condition| read(ini, *condition, &mut found));
            open.extend((0..key.positions()).filter_map(|at| self.wired.elsewhere[ini].key(ini, (k, key), at)));
        }
        let mut entered = BTreeSet::new();
        while let Some((q, at)) = open.pop() {
            if !entered.insert((q, at)) {
                continue;
            }
            let section = &self.programs[q].sections[at];
            Stmt::each(&section.body, &mut |stmt| match stmt {
                Stmt::Set { slot, value, .. } if !section.locals.contains(slot) => {
                    found.push((q, *slot, true));
                    value.iter().for_each(|value| read(q, *value, &mut found));
                }
                Stmt::If(arms) => arms.iter().filter_map(|(condition, _)| *condition).for_each(|condition| read(q, condition, &mut found)),
                Stmt::Run { to, id, .. } => open.extend(self.wired.elsewhere[q].run(q, *to, *id)),
                _ => {}
            });
        }
        found.sort_unstable_by_key(|&(q, slot, wrote)| (q != ini, q, slot, !wrote));
        found.dedup_by_key(|&mut (q, slot, _)| (q, slot));
        let local = |q: usize, slot: usize| xxmi_program::is_local(&self.programs[q].index.names[slot]);
        found.into_iter().filter(|&(q, slot, _)| !local(q, slot)).map(|(q, slot, wrote)| (q, self.programs[q].index.names[slot].as_str(), wrote)).collect()
    }

    fn cell(&self, ini: usize, name: &str) -> Option<usize> {
        self.programs[ini].index.slots.get(name).map(|&slot| self.wired.map[ini][slot])
    }
}

const AWAY: (f64, f64) = (-1.0, -1.0);

fn columns(programs: &[&Program], hosts: &[&dyn Host]) -> Vec<Column> {
    programs.iter().zip(hosts).map(|(program, host)| concrete::column(programs, program, *host)).collect()
}

fn named(programs: &[&Program], wired: &Wired, values: &[Option<Value>]) -> Named {
    programs.iter().zip(&wired.map).map(|(program, map)| program.index.names.iter().zip(map).filter_map(|(name, &gid)| Some((name.clone(), values[gid]?))).collect()).collect()
}

fn cursor(column: &Column, (program, host): (&Program, &dyn Host), at: (f64, f64)) -> Column {
    let window = ["window_width", "window_height"].map(|name| host.atom(name));
    let mut out = column.clone();
    for (slot, name) in program.index.atoms.iter().enumerate() {
        let Some((axis, across)) = xxmi_host::cursor_axis(name, window) else { continue };
        let value = Value::Num([at.0, at.1][axis] * across);
        out.iter_mut().flatten().filter_map(|set| set.get_mut(slot)).for_each(|held| *held = value);
    }
    out
}

#[cfg(test)]
mod tests;
