// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use fx_hash::{FxMap, FxSet};
use xxmi_logic::expr::Expr;
use xxmi_program::{Program, Reach, Stmt};

use crate::unsure::{entered, Entered};
use crate::Unsure;

/// What a run says, and does not, of the draws it passed by in the lists of other inis. A `run` line of its own is
/// named by its entry's row and its statement.
#[derive(Debug, Clone, Default)]
pub struct Untold {
    unsure: Unsure,
    /// The `run` lines that went into another ini's list, and the program they are of.
    went: FxMap<usize, usize>,
    /// Each draw reached that no way was kept of, or that may have been: its `run` line, its program and its own line.
    reached: FxSet<(usize, u32, u32)>,
    /// What a `run` line may have come to, had a test it met been of what the run knows.
    open: FxSet<(usize, Entered)>,
    /// The cells the entry has written from what it knows since it began.
    known: FxSet<usize>,
    /// Each change of them that a way not yet joined made, with what it was before.
    changed: Vec<(usize, bool)>,
    ways: Vec<Way>,
    /// How many tests of what it does not know the run is under.
    under: u32,
}

#[derive(Debug, Clone)]
struct Way {
    mark: usize,
    taken: Vec<(usize, bool)>,
}

impl Untold {
    /// A run that may not know what `unsure` finds.
    pub fn of(unsure: Unsure) -> Self {
        Self { unsure, ..Self::default() }
    }

    /// An entry begins: what the last one wrote may be written over before it.
    pub fn begin(&mut self) {
        self.known.clear();
        self.changed.clear();
    }

    /// The `run` line went into another ini's list, from a line of `program`.
    pub fn went(&mut self, run: usize, program: usize) {
        self.went.insert(run, program);
    }

    /// A draw the `run` line reached, which no way was kept of.
    pub fn reached(&mut self, run: usize, program: u32, draw: u32) {
        self.reached.insert((run, program, draw));
    }

    /// The run goes on in the first of two ways, then after [`Untold::other_way`] in the second, until [`Untold::joined`].
    pub fn parted(&mut self) {
        self.ways.push(Way { mark: self.changed.len(), taken: Vec::new() });
    }

    /// The second way begins from what was known before the first.
    pub fn other_way(&mut self) {
        let Some(mark) = self.ways.last().map(|way| way.mark) else { return };
        let taken = self.back(mark);
        self.ways.last_mut().expect("it was there").taken = taken;
    }

    /// The two ways are one again: a cell is known where it is at the end of each.
    pub fn joined(&mut self) {
        let Some(Way { mark, taken }) = self.ways.pop() else { return };
        let (taken, passed): (FxMap<_, _>, FxMap<_, _>) = (taken.into_iter().collect(), self.back(mark).into_iter().collect());
        for &cell in taken.keys().chain(passed.keys()) {
            let at_end = |way: &FxMap<usize, bool>| way.get(&cell).copied().unwrap_or_else(|| self.known.contains(&cell));
            if !(at_end(&taken) && at_end(&passed)) {
                self.set(cell, false);
            }
        }
        taken.iter().filter(|(cell, knows)| **knows && passed.get(cell) == Some(&true)).for_each(|(&cell, _)| self.set(cell, true));
    }

    /// `cell` is written from what `value`, an expression of `program`, reads.
    pub fn wrote(&mut self, cell: usize, (program, value): (usize, Option<Expr>)) {
        let knows = value.is_none_or(|value| self.unsure.read(program, value).iter().all(|read| self.known.contains(read)));
        self.stands(cell, knows);
    }

    /// `cell` is bound to what the cell `from` holds, or to what the run knows; not `bound`, it holds what it did, where
    /// that `from` was null is known.
    pub fn bound(&mut self, cell: usize, from: Option<usize>, bound: bool) {
        let knows = from.is_none_or(|from| !self.unsure.holds(from) || self.known.contains(&from));
        if bound || !knows {
            self.stands(cell, knows);
        }
    }

    /// How many tests of what it does not know the run is under, for [`Untold::out_to`] once it is past the one it meets.
    pub fn under(&self) -> u32 {
        self.under
    }

    /// The run is past every test it met since it was `under` as many.
    pub fn out_to(&mut self, under: u32) {
        self.under = under;
    }

    /// The `run` line met a test of `program`: where it reads what the run does not know, what it may have come to is
    /// open, and what it may have written, or writes under it, is not known.
    pub fn tested(&mut self, (program, test): (usize, Expr), run: usize) {
        let Some(met) = self.unsure.test(program, test).filter(|met| !met.reads.iter().all(|read| self.known.contains(read))).cloned() else { return };
        self.open.extend(met.enters.iter().map(|&at| (run, at)));
        self.under += 1;
        match &met.writes {
            Some(writes) => writes.iter().for_each(|&cell| self.set(cell, false)),
            None => self.known.clone().into_iter().for_each(|cell| self.set(cell, false)),
        }
    }

    /// A texture's identity is checked: what the sections another ini holds for one write is not known.
    pub fn checked(&mut self) {
        let cells: Vec<usize> = self.known.iter().copied().filter(|&cell| self.unsure.checked(cell)).collect();
        cells.into_iter().for_each(|cell| self.set(cell, false));
    }

    /// The run is over: every draw a `run` line may have come to is one it does not tell. `lines` holds the line of each
    /// program's statements.
    pub fn over(&mut self, programs: &[&Program], reach: &[Reach], lines: &[Vec<usize>]) {
        let mut left: Vec<(usize, Entered)> = self.open.iter().copied().collect();
        while let Some((run, at)) = left.pop() {
            match at {
                Entered::Draw(program, id) => _ = lines[program].get(id).map(|&line| self.reached.insert((run, program as u32, line as u32))),
                Entered::Section(program, at) => Stmt::each(&programs[program].sections[at].body, &mut |stmt| {
                    left.extend(entered(reach, program, stmt).map(|at| (run, at)).filter(|&at| self.open.insert(at)));
                }),
            }
        }
        (self.open, self.unsure) = Default::default();
    }

    /// Whether the `run` line never draws `draw` of `beside`, by its place and its line, though it went into another
    /// ini's lists.
    pub fn passed_by(&self, run: usize, (beside, draw): (usize, usize)) -> bool {
        let went = self.went.get(&run).is_some_and(|&program| program != beside);
        went && !self.reached.contains(&(run, beside as u32, draw as u32))
    }

    /// The same, each program's place moved by `at`.
    pub fn moved(&mut self, at: impl Fn(usize) -> usize) {
        self.went.values_mut().for_each(|program| *program = at(*program));
        self.reached = self.reached.iter().map(|&(run, program, draw)| (run, at(program as usize) as u32, draw)).collect();
    }

    fn set(&mut self, cell: usize, knows: bool) {
        let had = if knows { !self.known.insert(cell) } else { self.known.remove(&cell) };
        if had != knows && !self.ways.is_empty() {
            self.changed.push((cell, had));
        }
    }

    fn stands(&mut self, cell: usize, knows: bool) {
        if self.unsure.holds(cell) {
            self.set(cell, knows && self.under == 0);
        }
    }

    // Every change since `mark` taken back, with what each cell so changed was before it.
    fn back(&mut self, mark: usize) -> Vec<(usize, bool)> {
        let mut last = FxMap::default();
        for (cell, had) in self.changed.drain(mark..).rev() {
            last.entry(cell).or_insert_with(|| self.known.contains(&cell));
            if had { self.known.insert(cell) } else { self.known.remove(&cell) };
        }
        last.into_iter().collect()
    }
}
