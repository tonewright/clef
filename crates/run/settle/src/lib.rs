// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A mod's inis run concretely to rest at one set of values: `[Constants]` once, then every override the game draws
//! and `[Present]`, frame after frame until nothing they hold changes, over the [`Program`] `xxmi-program` lowers. Says
//! which lines ran, what each draw bound, and what the variables hold at rest; the checks hold a description to it.

#[cfg(any(test, feature = "agreement"))]
pub mod agreement;
mod concrete;
mod flow;
mod lanes;
mod rest;
mod sighted;
mod weights;

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Serialize;
use xxmi_host::Host;
use xxmi_program::{Index, Program};
use xxmi_logic::expr::Value;

pub use lanes::{Lane, Replayed, Replays};
pub use rest::at_rest;
pub use weights::weights;

/// What a slot holds at a draw, run concretely.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Bound {
    /// What the game bound, which no line replaced.
    Game,
    Null,
    /// The `[Resource*]` at this position among the program's bindings.
    Resource(u32),
    Unknown,
}

#[derive(Debug)]
struct Rests {
    values: Vec<Option<Value>>,
    felt: Vec<Option<Value>>,
}

impl Rests {
    fn of(&self, map: &[usize]) -> Self {
        let mine = |all: &[Option<Value>]| map.iter().map(|&gid| all[gid]).collect();
        Self { values: mine(&self.values), felt: mine(&self.felt) }
    }
}

/// Where a program came to rest.
#[derive(Debug)]
pub struct Settled {
    /// Whether it came to rest: a frame that changes nothing, or a short cycle
    /// of them. ModManagerAGL flips `$state_id` every frame, which is rest too.
    pub steady: bool,
    /// Whether running the overrides in the opposite order draws differently.
    ///
    /// Draws and textures rather than values: every WWMI export passes
    /// `$merge_status_id` from component to component, so the last one written
    /// always depends on the order and says nothing about what is drawn.
    pub order_dependent: bool,
    /// Whether a draw or a texture ran only on one way through something unknown.
    ///
    /// Not every unknown: every WWMI export merges its skeleton behind
    /// `vs-cb4 == 3381.7777`, unknown where it marks no bone buffer of the
    /// framework's, and that decides nothing anybody sees.
    pub guessed: bool,
    values: Vec<Option<Value>>,
    /// Where it never came to rest: what stays at rest whatever the variables still moving come to.
    rests: Option<Rests>,
    felt: Vec<Option<Value>>,
    felt_back: Vec<Option<Value>>,
    /// One bit per entry section and statement: ran on every way through the last frame.
    sure: Vec<u64>,
    /// And ran on some way through it.
    seen: Vec<u64>,
    drawn: BTreeMap<usize, Vec<Vec<(u32, Bound)>>>,
    crossed: Vec<(usize, usize, usize, bool)>,
    index: Arc<Index>,
}

impl Settled {
    /// What a variable holds after the last frame run: its value at rest where `steady`, else [`Self::rests_at`] says.
    pub fn value(&self, name: &str) -> Value {
        self.index
            .slots
            .get(name)
            .and_then(|&slot| self.values[slot])
            .unwrap_or(Value::Unknown)
    }

    /// The number a variable holds in every later frame: of a program that came to rest, or of one that never does, as
    /// where it counts frames, if nothing still moving decides it.
    pub fn rests_at(&self, name: &str) -> Option<f64> {
        let values = if self.steady { &self.values } else { &self.rests.as_ref()?.values };
        match values[*self.index.slots.get(name)?] {
            Some(Value::Num(n)) => Some(n),
            _ => None,
        }
    }

    /// [`Self::rests_at`] as the draws of a frame see it, alike in either order of the overrides: once they and the
    /// `[Present]` lines have run and the `post` lines have not, which put some variables back.
    pub fn felt_at_rest(&self, name: &str) -> Option<f64> {
        let slot = *self.index.slots.get(name)?;
        let felt = if self.steady { self.felt[slot] } else { self.rests.as_ref()?.felt[slot] };
        match felt {
            Some(Value::Num(n)) if self.felt_back.get(slot) == Some(&felt) => Some(n),
            _ => None,
        }
    }

    /// Every way the draw on `line` ran at rest, reached from the section `entry`: what each slot bound since the
    /// entry held, by its name lowercased. None unless settled by [`settle_drawn`].
    pub fn drawn(&self, entry: &str, line: usize) -> Vec<Vec<(&str, Bound)>> {
        let ways = self.at(entry, line).and_then(|at| self.drawn.get(&at)).map(Vec::as_slice).unwrap_or_default();
        ways.iter().map(|way| way.iter().map(|(slot, bound)| (self.index.bindings[*slot as usize].as_str(), *bound)).collect()).collect()
    }

    /// Every draw that ran at rest: the section the loader entered, lowercased, the line, and whether it ran on every
    /// way through the frame. None unless settled by [`settle_drawn`].
    pub fn draws(&self) -> Vec<(&str, usize, bool)> {
        let (entered, index) = (self.entered(), &self.index);
        let mut lines = vec![usize::MAX; index.statements];
        for (line, &id) in index.lines.iter().enumerate().rev() {
            if id != u32::MAX {
                lines[id as usize] = line;
            }
        }
        let told = |&at: &usize| {
            let (row, id) = index.recorded(at);
            (entered[row], lines[id], bit(&self.sure, at))
        };
        self.drawn.keys().map(told).collect()
    }

    /// Every draw a list another ini holds made at rest from this one, by [`settle_together`]: the section entered here,
    /// that ini's position, its line there, and whether it ran on every way through the frame.
    pub fn crossed(&self) -> Vec<(&str, usize, usize, bool)> {
        let entered = self.entered();
        self.crossed.iter().map(|&(row, program, line, sure)| (entered[row], program, line, sure)).collect()
    }

    fn entered(&self) -> Vec<&str> {
        let mut entered = vec![""; self.index.rows];
        for (name, &section) in &self.index.sections {
            if let Some(row) = self.index.entries[section] {
                entered[row] = name;
            }
        }
        entered
    }

    /// Whether `line` may have run, reached from the section `entry`.
    ///
    /// `entry` is the section the loader ran — an override or `[Present]` — and a
    /// line in a command list it `run`s counts as reached from it. A line on
    /// either way through something unknown counts.
    pub fn ran(&self, entry: &str, line: usize) -> bool {
        self.at(entry, line).is_some_and(|at| bit(&self.seen, at))
    }

    #[cfg(test)]
    fn surely(&self, entry: &str, line: usize) -> bool {
        self.at(entry, line).is_some_and(|at| bit(&self.sure, at))
    }

    fn at(&self, entry: &str, line: usize) -> Option<usize> {
        let section = *self.index.sections.get(&entry.to_ascii_lowercase())?;
        let row = self.index.entries[section]?;
        let id = *self.index.lines.get(line).filter(|&&id| id != u32::MAX)?;
        Some(self.index.record(row, id as usize))
    }
}

fn bit(bits: &[u64], at: usize) -> bool {
    bits[at / 64] & (1 << (at % 64)) != 0
}

/// Run `program` to rest, the overrides drawn as `host` says, `pinned` held where somebody set it.
pub fn settle(program: &Program, host: &dyn Host, pinned: &BTreeMap<String, f64>) -> Settled {
    settled(program, host, pinned, false)
}

/// [`settle`], keeping what each draw bound for [`Settled::drawn`].
pub fn settle_drawn(program: &Program, host: &dyn Host, pinned: &BTreeMap<String, f64>) -> Settled {
    settled(program, host, pinned, true)
}

/// A mod's inis run to rest as one load set, each overridden as its own host says and pinned as its own `pinned`
/// says: a namespaced variable is one variable across them, and a `run` of a list another of them holds runs it.
pub fn settle_together(programs: &[&Program], hosts: &[&dyn Host], pinned: &[&BTreeMap<String, f64>]) -> Vec<Settled> {
    let wired = concrete::wired(programs, true);
    let columns: Vec<concrete::Column> = programs.iter().zip(hosts).map(|(program, host)| concrete::column(programs, program, *host)).collect();
    settle_columns((&wired, &columns.iter().collect::<Vec<_>>()), programs, hosts, pinned)
}

/// What each ini of a load set holds, by variable name.
pub type Named = Vec<BTreeMap<String, Value>>;

/// A click of a mod's own menu: what holds while its inis come to rest, and the places clicked in turn.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Click<'a> {
    pub pinned: &'a BTreeMap<String, f64>,
    pub places: &'a [(f64, f64)],
}

/// Each of `clicks` taken as the loader takes one: the mod's inis run to rest with the
/// cursor off the window and the click's `pinned` held, but what a key `pressed` writes, then at each of its places the
/// cursor at rest there for a frame, each ini's `[Key*]` sections `pressed` pressed, one frame more and a held key let
/// go. What each ini's variables hold before the last place's click and after it, by name; `None` where the inis never
/// come to rest.
pub fn clicked(programs: &[&Program], hosts: &[&dyn Host], pressed: &[Vec<usize>], clicks: &[Click]) -> Vec<Option<[Named; 2]>> {
    let wired = concrete::clicking(programs);
    let columns: Vec<concrete::Column> = programs.iter().zip(hosts).map(|(program, host)| concrete::column(programs, program, *host)).collect();
    let placed = |at: (f64, f64)| -> Vec<concrete::Column> { columns.iter().zip(programs).zip(hosts).map(|((column, program), host)| cursor(column, (program, *host), at)).collect() };
    let away = placed(AWAY);
    let away: Vec<&concrete::Column> = away.iter().collect();
    let written: Vec<&str> = pressed.iter().zip(programs).flat_map(|(keys, program)| keys.iter().flat_map(|&k| &program.keys()[k].lists).map(|(slot, _)| program.index.names[*slot].as_str())).collect();
    let named = |values: Vec<Vec<Option<Value>>>| programs.iter().zip(values).map(|(program, values)| program.index.names.iter().zip(values).filter_map(|(name, value)| Some((name.clone(), value?))).collect()).collect();
    clicks
        .iter()
        .map(|click| {
            let places: Vec<Vec<concrete::Column>> = click.places.iter().map(|&at| placed(at)).collect();
            let places: Vec<Vec<&concrete::Column>> = places.iter().map(|columns| columns.iter().collect()).collect();
            let pinned: BTreeMap<String, f64> = click.pinned.iter().filter(|(name, _)| !written.iter().any(|w| w.eq_ignore_ascii_case(name))).map(|(name, value)| (name.clone(), *value)).collect();
            let [before, after] = concrete::clicked((&wired, &away), &places, programs, hosts, &pinned, pressed)?;
            Some([named(before), named(after)])
        })
        .collect()
}

const AWAY: (f64, f64) = (-1.0, -1.0);

fn cursor(column: &concrete::Column, (program, host): (&Program, &dyn Host), at: (f64, f64)) -> concrete::Column {
    let window = ["window_width", "window_height"].map(|name| host.atom(name));
    let mut out = column.clone();
    for (slot, name) in program.index.atoms.iter().enumerate() {
        let Some((axis, across)) = xxmi_host::cursor_axis(name, window) else { continue };
        let value = Value::Num([at.0, at.1][axis] * across);
        out.iter_mut().flatten().filter_map(|set| set.get_mut(slot)).for_each(|held| *held = value);
    }
    out
}

pub(crate) fn settle_columns(wired: (&concrete::Wired, &[&concrete::Column]), programs: &[&Program], hosts: &[&dyn Host], pinned: &[&BTreeMap<String, f64>]) -> Vec<Settled> {
    let forward = concrete::run_wired(wired, programs, hosts, pinned, false);
    let backward = concrete::run_wired(wired, programs, hosts, pinned, true);
    programs.iter().zip(forward).zip(backward).map(|((program, forward), backward)| compared(program, forward, backward)).collect()
}

fn settled(program: &Program, host: &dyn Host, pinned: &BTreeMap<String, f64>, record: bool) -> Settled {
    let (wired, column) = (concrete::wired(&[program], record), concrete::column(&[program], program, host));
    let once = |reversed| concrete::run_wired((&wired, &[&column]), &[program], &[host], &[pinned], reversed).pop().expect("one program settles once");
    compared(program, once(false), once(true))
}

fn compared(program: &Program, forward: Settled, backward: Settled) -> Settled {
    let mask = &program.index.mask;
    let differ = |a: &[u64], b: &[u64]| a.iter().zip(b).zip(mask).any(|((a, b), m)| (a ^ b) & m != 0);
    let order_dependent = differ(&forward.seen, &backward.seen) || differ(&forward.sure, &backward.sure);
    let guessed = |s: &Settled| differ(&s.seen, &s.sure);
    let guessed = guessed(&forward) || guessed(&backward);
    let felt_back = if backward.steady { backward.felt } else { backward.rests.map(|rests| rests.felt).unwrap_or_default() };
    Settled {
        order_dependent,
        felt_back,
        guessed,
        ..forward
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod agree_tests;

#[cfg(test)]
mod checks_tests;

#[cfg(test)]
mod filters_tests;
#[cfg(test)]
mod pictures_tests;
#[cfg(test)]
mod lanes_tests;
#[cfg(test)]
mod weights_tests;
