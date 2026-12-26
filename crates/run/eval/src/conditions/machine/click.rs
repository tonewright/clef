// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A click read from the state at rest: a frame with the cursor come to rest over a
//! button, then the frame after it, and for a key a click presses its press between the two. The cursor is two
//! inputs, one an axis, over the places a first frame finds its tests turn at, so a hit test is exactly what the ini
//! computes there and two buttons are never under it at once.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use fx_hash::FxMap;

use super::super::super::expr::Value;
use super::super::super::symbolic::{input, num, Leaf, Sym, Want};
use xxmi_menu::{Found, Page};
use super::super::{Button, Clicks, Press, When};
use super::laps::{Aside, Laps};
use super::saved::Saver;
use super::{Machine, Phase};
use xxmi_logic::Diagram;

mod places;

// Each name of the cursor's place: its axis, and whether it counts the window's pixels rather than its share. The
// screen's are read as the window's: a window at the screen's corner, as a game played full screen is.
const AXES: [(&str, usize, bool); 6] =
    [("cursor_x", 0, false), ("cursor_y", 1, false), ("cursor_window_x", 0, true), ("cursor_window_y", 1, true), ("cursor_screen_x", 0, true), ("cursor_screen_y", 1, true)];
const NAMES: [&str; 2] = ["\\click\\x", "\\click\\y"];

/// The axis a name of the cursor reads, across 0 or down 1, and what it reads a share of the window as: its pixels
/// in a window `window` pixels across. `None` for a name that is not the cursor's, or counts pixels of an unknown window.
pub fn cursor_axis(name: &str, window: [Option<f64>; 2]) -> Option<(usize, f64)> {
    let (_, axis, pixels) = AXES.into_iter().find(|(named, ..)| *named == name)?;
    Some((axis, if pixels { window[axis]? } else { 1.0 }))
}

type Axes = Vec<(usize, usize, f64)>;

type Writes = Vec<(usize, Sym)>;

type Spread = Rc<Vec<Vec<Sym>>>;

type Held = Vec<(usize, f64)>;

type Turn = (Held, Press);

pub(super) struct Click<'a> {
    tables: &'a [Clicks],
    pub(super) home: usize,
    pub(super) hover: bool,
    press: bool,
    over: bool,
    axes: Vec<Axes>,
    pub(super) cuts: [Vec<f64>; 2],
    pub(super) laps: Option<Box<Laps<'a>>>,
    placed: Vec<usize>,
    pins: FxMap<usize, f64>,
    places: [Vec<f64>; 2],
    ready: bool,
    first: usize,
    points: RefCell<FxMap<(usize, u64), Sym>>,
    spreads: RefCell<FxMap<Sym, Spread>>,
    turned: Vec<(usize, f64)>,
    placing: Vec<usize>,
    dragged: Vec<usize>,
}

impl Click<'_> {
    pub(super) fn sets(&self, program: usize, statement: usize) -> bool {
        self.press || (!self.hover && self.tables.get(program).is_some_and(|table| table.writes.contains(&statement)))
    }

    fn hold(&mut self, cells: &[usize]) {
        for cell in cells {
            if !self.placed.contains(cell) {
                self.placed.push(*cell);
            }
        }
    }
}

pub(super) type ClickedAt<'a> = (&'a [Clicks], usize, &'a Page);

pub(in super::super) struct AtRest {
    values: Vec<Option<Sym>>,
    savers: Vec<Option<Saver>>,
    aside: Aside,
    given_up: Vec<bool>,
    wide: BTreeSet<String>,
    away: Vec<(usize, usize)>,
}

fn unknown(value: &Sym) -> bool {
    value.leaves().any(|leaf| leaf.is_unknown() || matches!(leaf, Leaf::Sighted(_)))
}

impl<'a> Machine<'a> {
    pub(super) fn at_rest(&self) -> AtRest {
        AtRest { values: self.values.clone(), savers: self.savers.clone(), aside: self.aside.clone(), given_up: self.given_up.clone(), wide: self.work.wide.clone(), away: self.passes_wrote.away.clone() }
    }

    pub(super) fn rests_at(&mut self, rest: &AtRest) {
        self.values.clone_from(&rest.values);
        self.savers.clone_from(&rest.savers);
        self.aside.clone_from(&rest.aside);
        self.given_up.clone_from(&rest.given_up);
        self.work.wide.clone_from(&rest.wide);
        self.passes_wrote.away.clone_from(&rest.away);
    }

    pub(super) fn clicked(mut self, host: &dyn crate::Host, (tables, home, page): ClickedAt<'a>, sections: &[(usize, bool)]) -> Option<Found> {
        self.between();
        self.shown(host);
        self.clicks(tables, (home, page), sections, ["window_width", "window_height"].map(|name| host.atom(name)))
    }

    fn shown(&mut self, host: &dyn crate::Host) {
        for (cell, name) in self.memo.names().iter().enumerate() {
            if xxmi_program::presence(name) {
                self.fallback[cell] = input(cell as u32);
                self.domains[cell] = Some([0.0, 1.0].into());
            } else if host.enabled(name) {
                self.fallback[cell] = num(1.0);
            } else {
                continue;
            }
            self.held[cell] = true;
            self.values[cell] = None;
        }
        self.memo.holding(&self.domains);
    }

    fn clicks(mut self, tables: &'a [Clicks], (home, page): (usize, &Page), sections: &[(usize, bool)], window: [Option<f64>; 2]) -> Option<Found> {
        let (within, program) = (self.at, self.program);
        let axes = (0..tables.len()).map(|q| self.axes(q, home, window)).collect();
        self.click = Some(Box::new(Click { tables, home, hover: true, press: false, over: false, axes, cuts: Default::default(), laps: None, placed: Vec::new(), pins: FxMap::default(), places: Default::default(), ready: false, first: self.values.len(), points: RefCell::default(), spreads: RefCell::default(), turned: Vec::new(), placing: Vec::new(), dragged: Vec::new() }));
        self.hovering(tables, home);
        let (first, waits) = (self.initial(), self.among(tables, |table| &table.waits));
        self.state().dragged = self.among(tables, |table| &table.drags);
        let (mut turned, mut opens): (Vec<(usize, f64)>, FxMap<usize, f64>) = Default::default();
        for (&cell, &at) in &first {
            let rest = self.resolved(cell as u32, &self.values[cell]);
            let open = match rest.constant() {
                Some(Leaf::Num(at)) => Some(*at),
                _ if unknown(&rest) => Some(at),
                _ => None,
            };
            let Some(at) = page.held.iter().find(|(held, _)| *held == cell).map(|(_, at)| *at).or(open) else { continue };
            self.values[cell] = Some(num(at));
            if let Some(open) = open.filter(|_| waits.contains(&cell)) {
                turned.push((cell, at));
                opens.insert(cell, open);
            }
        }
        turned.sort_by_key(|(cell, _)| *cell);
        self.state().turned = turned;
        self.pressing = true;
        let table = tables.get(home);
        let latches = table.into_iter().flat_map(|table| &table.latches).filter(|&&k| program.keys()[k].lists.iter().any(|(slot, _)| !self.held[*slot]));
        let mut pressed: Vec<usize> = table.into_iter().flat_map(|table| &table.keys).chain(latches).copied().collect();
        pressed.sort_unstable();
        let (mut out, mut turns) = (Vec::new(), Vec::new());
        if self.placed(sections, &pressed, within, &first) {
            self.frame(sections);
            let hovered = self.values.clone();
            self.state().hover = false;
            self.frame(sections);
            if page.held.iter().any(|&(cell, at)| self.spread(&self.resolved(cell as u32, &self.values[cell]))[0][0].constant() != Some(&Leaf::Num(at))) {
                self.pressing = false;
                self.click = None;
                return Some(Found::default());
            }
            out = self.buttons(None, &Diagram::always(), &[], None, &mut turns);
            let alone = self.values.clone();
            for k in pressed {
                let key = &program.keys()[k];
                for at in 0..key.positions() {
                    self.values.clone_from(&hovered);
                    let guard = match crate::entry_at(&key.conditions, at).flatten() {
                        Some(condition) => self.memo.region(&self.eval(condition), Want::Taken),
                        None => Diagram::always(),
                    };
                    let own = self.press(within, k, at);
                    self.frame(sections);
                    let held = if key.kind == crate::ToggleKind::Hold { &own[..] } else { &[] };
                    out.extend(self.buttons(Some((key.section.clone(), at)), &guard, held, Some(&alone), &mut turns));
                }
            }
        }
        self.pressing = false;
        let click = self.click.take().expect("a click being read");
        let turns = turns.into_iter().map(|(turn, press)| {
            let kept = page.held.iter().filter(|(had, _)| turn.iter().all(|(cell, _)| cell != had));
            let mut held: Vec<(usize, f64)> = kept.chain(&turn).copied().filter(|(cell, at)| opens.get(cell) != Some(at)).collect();
            held.sort_by_key(|(cell, _)| *cell);
            Page { held, through: page.through.iter().cloned().chain([press]).collect() }
        });
        let given_up = self.given_up();
        (!click.over).then(|| Found { buttons: out, turns: turns.collect(), places: click.places[0].len() * click.places[1].len(), given_up })
    }

    fn among(&mut self, tables: &[Clicks], slots: fn(&Clicks) -> &[usize]) -> Vec<usize> {
        let (home, mut out) = (self.at, Vec::new());
        let own = self.state().home;
        for (q, table) in tables.iter().enumerate() {
            let read = match &self.beside {
                Some(beside) => beside.cells.get(q).is_some_and(|cells| !cells.is_empty()),
                None => q == own,
            };
            if read {
                self.at = if self.beside.is_some() { q } else { home };
                out.extend(slots(table).iter().map(|&slot| self.cell(slot)));
            }
        }
        self.at = home;
        out
    }

    fn press(&mut self, within: usize, k: usize, at: usize) -> Vec<usize> {
        let (key, list) = (&self.program.keys()[k], self.ran(within, k, at));
        self.state().press = true;
        self.journal.clear();
        if let Some(to) = list {
            self.list(to, Phase::Pre, true);
        }
        let mut own = Vec::new();
        for (slot, values) in &key.lists {
            if let Some(value) = crate::entry_at(values, at) {
                self.assign(*slot, Some(num(value)));
                own.push(*slot);
            }
        }
        if let Some(to) = list {
            self.list(to, Phase::Post, false);
        }
        self.state().press = false;
        own
    }

    pub(super) fn state(&mut self) -> &mut Click<'a> {
        self.click.as_mut().expect("a click being read")
    }

    pub(super) fn running(&self) -> usize {
        match &self.click {
            Some(click) if self.home() => click.home,
            _ => self.at,
        }
    }

    fn axes(&self, q: usize, home: usize, window: [Option<f64>; 2]) -> Axes {
        let program = match &self.beside {
            _ if q == home => Some(self.program),
            Some(beside) => beside.programs.get(q).copied(),
            None => None,
        };
        let axes = program.into_iter().flat_map(|program| program.index.atoms.iter().enumerate()).filter_map(|(at, name)| cursor_axis(name, window).map(|(axis, across)| (at, axis, across)));
        axes.collect()
    }

    fn hovering(&mut self, tables: &[Clicks], home: usize) {
        for (q, table) in tables.iter().enumerate() {
            let sets = match &mut self.beside {
                _ if q == home => Some(&mut self.atom_sets),
                Some(beside) => beside.atoms.get_mut(q),
                None => None,
            };
            for set in sets.into_iter().flatten() {
                for &atom in &table.atoms {
                    if let Some(held) = set.get_mut(atom) {
                        *held = Value::Unknown;
                    }
                }
            }
        }
    }

    fn spread<T: Clone + Eq + std::hash::Hash>(&self, value: &Diagram<T>) -> Vec<Vec<Diagram<T>>> {
        let places = &self.click.as_ref().expect("a click being read").places;
        let mut down: FxMap<Diagram<T>, Vec<Diagram<T>>> = FxMap::default();
        (0..places[0].len())
            .map(|x| {
                let here = value.fixed(NAMES[0], x as i32);
                down.entry(here.clone()).or_insert_with(|| (0..places[1].len()).map(|y| here.fixed(NAMES[1], y as i32)).collect()).clone()
            })
            .collect()
    }

    fn spread_once(&self, value: &Sym) -> Spread {
        let click = self.click.as_ref().expect("a click being read");
        if let Some(had) = click.spreads.borrow().get(value) {
            return had.clone();
        }
        let spread = Rc::new(self.spread(value));
        click.spreads.borrow_mut().insert(value.clone(), spread.clone());
        spread
    }

    fn buttons(&self, key: Option<(String, usize)>, guard: &When, own: &[usize], alone: Option<&[Option<Sym>]>, turns: &mut Vec<Turn>) -> Vec<Button> {
        let click = self.click.as_ref().expect("a click being read");
        let (names, places) = (self.memo.names(), &click.places);
        let moved = |cell: &usize| self.held[*cell] && !names[*cell].is_empty() && !own.contains(cell) && !click.placed.contains(cell);
        let changed: Vec<(usize, Spread, Sym)> = (0..click.first)
            .filter(moved)
            .filter_map(|cell| Some((cell, self.values[cell].as_ref().filter(|value| **value != self.fallback[cell])?)))
            .map(|(cell, value)| (cell, self.spread_once(value), self.fallback[cell].clone()))
            .collect();
        let lone: Option<Vec<Spread>> = alone.map(|alone| changed.iter().map(|(cell, ..)| self.spread_once(&self.resolved(*cell as u32, &alone[*cell]))).collect());
        let guards = self.spread(guard);
        let outside = !guards[0][0].is_never();
        let pages: Vec<(usize, f64, Spread)> = click
            .turned
            .iter()
            .filter(|(cell, at)| !click.placing.contains(cell) && self.values[*cell].as_ref().is_some_and(|value| value.constant() != Some(&Leaf::Num(*at))))
            .map(|&(cell, at)| (cell, at, self.spread_once(&self.resolved(cell as u32, &self.values[cell]))))
            .collect();
        let mut found: Vec<(When, Writes, [usize; 2])> = Vec::new();
        let mut seen: FxMap<(When, Writes), ()> = FxMap::default();
        for (x, y) in (0..places[0].len()).flat_map(|x| (0..places[1].len()).map(move |y| (x, y))) {
            let writes: Writes = changed
                .iter()
                .enumerate()
                .filter(|(n, (_, at, itself))| at[x][y] != *itself && !(outside && at[x][y] == at[0][0]) && lone.as_ref().is_none_or(|lone| lone[*n][x][y] != at[x][y]))
                .map(|(_, (cell, at, _))| (*cell, at[x][y].clone()))
                .collect();
            if guards[x][y].is_never() {
                continue;
            }
            let (mut together, mut apart): (Held, Vec<Held>) = Default::default();
            for (cell, now, at) in pages.iter().filter(|(_, _, at)| at[x][y] != at[0][0]) {
                let mut to = at[x][y].leaves().filter_map(|leaf| match leaf {
                    Leaf::Num(to) if to != now => Some((*cell, *to)),
                    _ => None,
                });
                together.extend(to.next());
                apart.extend(to.map(|other| vec![other]));
            }
            let turning = !together.is_empty();
            for turn in std::iter::once(together).filter(|_| turning).chain(apart) {
                if !turns.iter().any(|(had, _)| *had == turn) {
                    turns.push((turn, Press { key: key.clone(), at: (places[0][x], places[1][y]) }));
                }
            }
            let writes: Writes = writes.into_iter().filter(|(_, value)| !(turning && unknown(value))).collect();
            if writes.is_empty() {
                continue;
            }
            if seen.insert((guards[x][y].clone(), writes.clone()), ()).is_none() {
                found.push((guards[x][y].clone(), writes, [x, y]));
            }
        }
        let held: Vec<(String, f64)> = click.placed.iter().filter_map(|cell| Some((names[*cell].clone(), *click.pins.get(cell)?))).collect();
        let cell_of = |name: &str| self.program.index.slots.get(name).copied().or_else(|| names.iter().position(|had| had == name));
        let domain = |name: &str| cell_of(name).and_then(|cell| self.domains[cell].as_deref());
        let moving: Vec<(usize, Spread)> = (0..click.first).filter(|&cell| !names[cell].is_empty()).filter(|&cell| !self.scratch[cell]).filter_map(|cell| Some((cell, self.values[cell].as_ref().filter(|value| value.constant().is_none())?))).map(|(cell, value)| (cell, self.spread_once(value))).collect();
        let slots = |x: usize, y: usize| -> Vec<(String, f64)> {
            let at = |spread: &Spread| {
                let numbers = |value: &Sym| -> Vec<f64> { value.leaves().filter_map(|leaf| if let Leaf::Num(n) = leaf { Some(*n) } else { None }).collect() };
                let outside = numbers(&spread[0][0]);
                let mut here: Vec<f64> = numbers(&spread[x][y]).into_iter().filter(|n| !outside.contains(n)).collect();
                here.sort_unstable_by(f64::total_cmp);
                here.dedup();
                match here[..] {
                    [one] => Some(one),
                    _ => None,
                }
            };
            moving.iter().filter_map(|(cell, spread)| Some((names[*cell].clone(), at(spread)?))).collect()
        };
        found
            .into_iter()
            .map(|(guard, writes, [x, y])| {
                let writes: Vec<(String, Sym)> = writes.into_iter().map(|(cell, value)| (names[cell].clone(), value)).collect();
                let (groups, unsaid) = xxmi_pieces::pieces(names, &domain, (&writes, &[], &[]));
                Button { press: Press { key: key.clone(), at: (places[0][x], places[1][y]) }, held: held.clone(), guard, groups, unsaid, through: Vec::new(), slots: slots(x, y) }
            })
            .collect()
    }
}
