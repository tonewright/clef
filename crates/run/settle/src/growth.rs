// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether a law read off a few frames holds for the frames to come: what grows with time is followed through every
//! line and condition that leads to a parameter, and one that would meet a bound it is compared with soon says no.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use fx_hash::FxMap;
use xxmi_logic::expr::{Expr, Node, Op, Unary};
use xxmi_program::Stmt;
use xxmi_syntax::SectionKind;

use super::flow::{Flow, Inis};

// A mod folds its clocks back after an hour of play or so, to keep their precision, and the one jump is not seen: a
// bound no nearer than this, in seconds, is as good as none.
const HORIZON: f64 = 600.0;
// The most a player draws: a count of frames meets its bound no sooner than at this.
pub(super) const FRAMES_A_SECOND: f64 = 240.0;

// Two rates a replay read of one clock differ by their rounding, which is less than this.
const STILL: f64 = 1e-5;
// A rate worked out of several such is as far off as this; no two laws a mod states lie so near.
const ALIKE: f64 = 1e-3;

// The longest frame a replay reads a law over.
pub(super) const LONGEST: f64 = 8.0 / 256.0;
// The most lines and terms looked at for one question: some twenty times what the busiest mod read so far takes.
const FOLLOWED: usize = 1 << 26;

const UNKNOWN: Grows = Grows { value: None, rate: None };

/// What a number holds at the end of a replay, and how fast it moves, by the second; none where no one can tell.
#[derive(Debug, Clone, Copy)]
pub(super) struct Grows {
    pub(super) value: Option<f64>,
    pub(super) rate: Option<f64>,
}

impl Grows {
    pub(super) fn still(value: Option<f64>) -> Self {
        Self { value, rate: Some(0.0) }
    }

    fn is_still(self) -> bool {
        self.rate == Some(0.0)
    }

    // Whether one line of a frame set what another did: a line that adds to what it sets is a frame on.
    fn is(self, other: Self) -> bool {
        let both = |a: Option<f64>, b: Option<f64>, apart: f64| a.zip(b).is_some_and(|(a, b)| (a - b).abs() <= apart + ALIKE * (1.0 + b.abs()));
        both(self.rate, other.rate, 0.0) && both(self.value, other.value, other.rate.unwrap_or_default().abs() * LONGEST)
    }

    fn with(self, other: Self, value: impl Fn(f64, f64) -> f64, rate: impl Fn(f64, f64) -> f64) -> Self {
        let both = |a: Option<f64>, b: Option<f64>| Some((a?, b?));
        let settled = |rate: f64| if rate.abs() < STILL { 0.0 } else { rate };
        Self { value: both(self.value, other.value).map(|(a, b)| value(a, b)), rate: both(self.rate, other.rate).map(|(a, b)| settled(rate(a, b))) }
    }

    fn times(self, other: Self) -> Self {
        let value = self.value.zip(other.value).map(|(a, b)| a * b);
        let rate = match (self.is_still(), other.is_still()) {
            (true, true) => Some(0.0),
            (true, false) => self.value.zip(other.rate).map(|(by, rate)| by * rate),
            (false, true) => other.value.zip(self.rate).map(|(by, rate)| by * rate),
            (false, false) => None,
        };
        Self { value, rate }
    }

    // The seconds until it is 0, where it ever will be.
    fn meets(self) -> Option<f64> {
        match (self.value, self.rate) {
            (_, Some(0.0)) => None,
            (Some(value), Some(rate)) => Some(-value / rate).filter(|at| *at >= 0.0),
            _ => Some(0.0),
        }
    }
}

// A condition a line stands under, whether it holds there, and the one that one stands under: an `else` stands under
// each before it that does not hold.
struct Under {
    condition: Expr,
    holds: bool,
    above: Option<u32>,
}

// One line that sets a variable or a parameter, or runs a section.
struct Line {
    program: usize,
    to: u32,
    sets: Option<Option<Expr>>,
    under: Option<u32>,
    // Whether frames run it, and not the load or a key alone.
    framed: bool,
}

/// Every line of a load set that leads to a variable, a parameter or a section.
pub(super) struct Lines<'a> {
    inis: Inis<'a>,
    flow: &'a Flow,
    lines: Vec<Line>,
    unders: Vec<Under>,
    // By node, the lines that lead to it.
    into: Vec<Vec<u32>>,
    met: RefCell<Vec<bool>>,
    left: Cell<usize>,
}

/// What each line says as every variable moves by `at` once the clock is at `now`, each looked at once.
pub(super) struct Reading<'a> {
    lines: &'a Lines<'a>,
    at: &'a BTreeMap<u32, Grows>,
    now: f64,
    // What one variable held when a line before the last that sets it had run.
    instead: Option<(u32, Grows)>,
    soon: bool,
    under: FxMap<u32, Stands>,
    said: FxMap<u32, Said>,
    // By line, and a variable with what it holds instead, in bits: whether the line goes on so.
    goes: FxMap<(u32, u32, [u64; 2]), bool>,
}

// Whether the conditions a line stands under may hold, and whether one of them soon turns.
#[derive(Clone, Copy)]
struct Stands {
    runs: bool,
    soon: bool,
}

#[derive(Clone, Copy)]
struct Said {
    runs: bool,
    sets: Option<Grows>,
    soon: bool,
}

impl Reading<'_> {
    fn meets(&mut self, apart: Grows, holds: impl Fn(f64) -> bool) -> Grows {
        self.soon |= apart.meets().is_some_and(|at| at < HORIZON);
        Grows::still(apart.rate.and(apart.value).map(|value| f64::from(u8::from(holds(value)))))
    }

    fn stands(&mut self, program: usize, under: Option<u32>) -> Stands {
        let (mut above, mut left) = (under, Vec::new());
        let mut stands = Stands { runs: true, soon: false };
        while let Some(at) = above {
            if let Some(&known) = self.under.get(&at).filter(|_| self.instead.is_none()) {
                stands = known;
                break;
            }
            left.push(at);
            above = self.lines.unders[at as usize].above;
        }
        for at in left.into_iter().rev() {
            let Under { condition, holds, .. } = self.lines.unders[at as usize];
            let condition = self.of(program, condition);
            stands.runs &= self.meets(condition, |value| value != 0.0).value != Some(f64::from(u8::from(!holds)));
            stands.soon |= std::mem::take(&mut self.soon);
            if self.instead.is_none() {
                self.under.insert(at, stands);
            }
        }
        stands
    }

    // Whether `line` may run as its conditions stand, what it sets, and whether any of that soon turns.
    fn line(&mut self, line: u32) -> Said {
        if let Some(&said) = self.said.get(&line).filter(|_| self.instead.is_none()) {
            return said;
        }
        let of = &self.lines.lines[line as usize];
        let Stands { runs, soon } = self.stands(of.program, of.under);
        let sets = of.sets.map(|value| value.map_or(UNKNOWN, |value| self.of(of.program, value)));
        // A variable moved steadily in the replay, and a line that sets it does not say it goes on.
        let stops = runs && sets.is_some_and(|sets| sets.rate.is_none()) && self.at.get(&of.to).is_some_and(|moves| moves.rate.is_some());
        let said = Said { runs, sets, soon: soon | stops | std::mem::take(&mut self.soon) };
        if self.instead.is_none() {
            self.said.insert(line, said);
        }
        said
    }

    // Whether `line` goes on where it reads `name` as `held`.
    fn goes(&mut self, line: u32, name: u32, held: Grows) -> bool {
        let key = (line, name, [held.value, held.rate].map(|n| n.unwrap_or(f64::NAN).to_bits()));
        if let Some(&goes) = self.goes.get(&key) {
            return goes;
        }
        self.instead = Some((name, held));
        let goes = !self.line(line).soon;
        self.instead = None;
        self.goes.insert(key, goes);
        goes
    }

    /// Whether some line that sets `name` sets what `law` says it holds, and nothing leading to it meets soon what it is
    /// compared with.
    pub(super) fn hold(&mut self, name: u32, law: Grows) -> bool {
        let lines = self.lines.behind(name);
        let mut stated = false;
        let mut written: BTreeMap<u32, Vec<Grows>> = BTreeMap::new();
        for &line in &lines {
            let Said { runs, sets, soon } = self.line(line);
            if soon {
                return false;
            }
            let of = &self.lines.lines[line as usize];
            let Some(sets) = sets else { continue };
            stated |= of.to == name && sets.rate.zip(law.rate).is_some_and(|(a, b)| near(a, b));
            if runs && of.framed {
                written.entry(of.to).or_default().push(sets);
            }
        }
        stated && self.reused(&lines, written)
    }

    // Whether all of `lines` go on so where one reads a variable before the last line of a frame that sets it has run:
    // `written` is what each line of a frame sets each variable to.
    fn reused(&mut self, lines: &[u32], mut written: BTreeMap<u32, Vec<Grows>>) -> bool {
        let Lines { flow, lines: all, .. } = self.lines;
        written.retain(|_, sets| sets.len() > 1);
        let several: BTreeSet<u32> = written.keys().copied().collect();
        written.retain(|name, sets| {
            let last = self.at.get(name).copied();
            sets.retain(|&sets| last.is_some_and(|last| !sets.is(last)));
            !sets.is_empty()
        });
        // One worked out from another that moves holds more than the lines that set it say by themselves.
        self.lines.took(lines.len() * (1 + written.len()));
        let moving: Vec<u32> = written.iter().filter(|(name, sets)| !self.at[name].is_still() || sets.iter().any(|sets| !sets.is_still())).map(|(&name, _)| name).collect();
        let sets = |line: &Line| line.framed && line.sets.is_some() && several.contains(&line.to);
        if lines.iter().map(|&line| &all[line as usize]).any(|line| sets(line) && moving.iter().any(|&name| flow.leads(name, line.to))) {
            return false;
        }
        written.iter().all(|(&name, held)| {
            let reading: Vec<u32> = lines.iter().copied().filter(|&line| flow.leads(name, all[line as usize].to)).collect();
            held.iter().all(|&held| reading.iter().all(|&line| self.goes(line, name, held)))
        })
    }

    fn holds(&self, name: u32) -> Option<Grows> {
        self.instead.filter(|&(instead, _)| instead == name).map(|(_, held)| held).or_else(|| self.at.get(&name).copied())
    }

    fn of(&mut self, p: usize, expr: Expr) -> Grows {
        self.lines.took(1);
        if self.lines.left.get() == 0 {
            self.soon = true;
            return UNKNOWN;
        }
        let Lines { inis, flow, .. } = *self.lines;
        let program = inis.programs[p];
        match program.nodes[expr.0 as usize] {
            Node::Num(n) => Grows::still(Some(n)),
            Node::Var(slot) => self.holds(flow.slot((p, slot as usize))).unwrap_or(UNKNOWN),
            Node::Atom(atom) if program.index.atoms[atom as usize] == "time" => Grows { value: Some(self.now), rate: Some(1.0) },
            Node::Atom(atom) => flow.parameter((p, atom as usize)).map_or(Grows::still(None), |name| self.holds(name).unwrap_or(UNKNOWN)),
            Node::Not(inner) => {
                let inner = self.of(p, inner);
                self.meets(inner, |value| value == 0.0)
            }
            Node::Unary(op, inner) => {
                let inner = self.of(p, inner);
                match op {
                    Unary::Plus => inner,
                    Unary::Minus => inner.times(Grows::still(Some(-1.0))),
                    _ if inner.is_still() => Grows::still(None),
                    _ => UNKNOWN,
                }
            }
            Node::Binary(op, left, right) => {
                let (left, right) = (self.of(p, left), self.of(p, right));
                let apart = left.with(right, |a, b| a - b, |a, b| a - b);
                match op {
                    Op::Add => left.with(right, |a, b| a + b, |a, b| a + b),
                    Op::Sub => apart,
                    Op::Mul => left.times(right),
                    Op::Div if right.is_still() => left.times(Grows::still(right.value.map(|by| 1.0 / by))),
                    Op::Lt => self.meets(apart, |apart| apart < 0.0),
                    Op::Le => self.meets(apart, |apart| apart <= 0.0),
                    Op::Gt => self.meets(apart, |apart| apart > 0.0),
                    Op::Ge => self.meets(apart, |apart| apart >= 0.0),
                    Op::Eq | Op::Same => self.meets(apart, |apart| apart == 0.0),
                    Op::Ne | Op::NotSame => self.meets(apart, |apart| apart != 0.0),
                    Op::And | Op::Or => {
                        let decides = f64::from(u8::from(matches!(op, Op::Or)));
                        let sides = [left, right].map(|side| self.meets(side, |value| value != 0.0).value);
                        Grows::still(if sides.contains(&Some(decides)) { Some(decides) } else { sides[0].and(sides[1]) })
                    }
                    _ if left.is_still() && right.is_still() => Grows::still(None),
                    Op::Rem if right.is_still() => {
                        // Its sign is the value's, so one within a length of 0 goes on past it and wraps a length later.
                        self.turns(left, right, |value, by, rate| match value * rate < 0.0 && value.abs() >= by.abs() {
                            true => (value % by).abs(),
                            false => by.abs() - (value % by) * rate.signum(),
                        });
                        Grows { value: left.value.zip(right.value).map(|(value, by)| value % by), rate: left.rate }
                    }
                    Op::FloorDiv if right.is_still() => {
                        self.turns(left, right, |value, by, rate| if rate > 0.0 { by.abs() - value.rem_euclid(by) } else { value.rem_euclid(by) });
                        Grows::still(left.value.zip(right.value).map(|(value, by)| (value / by).floor()))
                    }
                    _ => UNKNOWN,
                }
            }
        }
    }

    // What `left` divided by `right` leaves or comes to jumps once `left` has moved on by `far`.
    fn turns(&mut self, left: Grows, right: Grows, far: impl Fn(f64, f64, f64) -> f64) {
        let far = left.value.zip(right.value).zip(left.rate).map(|((value, by), rate)| far(value, by, rate));
        self.meets(Grows { value: far, rate: left.rate.map(|rate| -rate.abs()) }, |_| true);
    }
}

impl<'a> Lines<'a> {
    pub(super) fn of(inis: Inis<'a>, flow: &'a Flow) -> Self {
        let mut out = Lines { inis, flow, lines: Vec::new(), unders: Vec::new(), into: vec![Vec::new(); flow.nodes()], met: RefCell::new(vec![false; flow.nodes()]), left: Cell::new(FOLLOWED) };
        for (p, program) in inis.programs.iter().enumerate() {
            for section in &program.sections {
                let framed = !matches!(section.kind, SectionKind::Constants | SectionKind::Key | SectionKind::Preset);
                out.body((p, framed), &section.body, None);
            }
        }
        out
    }

    fn body(&mut self, (program, framed): (usize, bool), stmts: &[Stmt], under: Option<u32>) {
        for stmt in stmts {
            let (to, sets) = match stmt {
                Stmt::If(arms) => {
                    let mut above = under;
                    for (condition, body) in arms {
                        let Some(condition) = *condition else {
                            self.body((program, framed), body, above);
                            continue;
                        };
                        let [held, past] = [true, false].map(|holds| {
                            self.unders.push(Under { condition, holds, above });
                            Some(self.unders.len() as u32 - 1)
                        });
                        self.body((program, framed), body, held);
                        above = past;
                    }
                    continue;
                }
                Stmt::Set { slot, value, .. } => (Some(self.flow.slot((program, *slot))), Some(*value)),
                Stmt::Run { to, id, .. } => (self.inis.reach[program].run(program, *to, *id).map(|there| self.flow.section(there)), None),
                _ => continue,
            };
            let Some(to) = to else { continue };
            self.into[to as usize].push(self.lines.len() as u32);
            self.lines.push(Line { program, to, sets, under, framed });
        }
    }

    fn took(&self, work: usize) {
        self.left.set(self.left.get().saturating_sub(work));
    }

    fn behind(&self, name: u32) -> Vec<u32> {
        let nodes = self.flow.behind(name, &mut self.met.borrow_mut());
        let lines: Vec<u32> = nodes.iter().flat_map(|&node| &self.into[node as usize]).copied().collect();
        self.took(nodes.len() + lines.len());
        lines
    }

    pub(super) fn reading<'r>(&'r self, at: &'r BTreeMap<u32, Grows>, now: f64) -> Reading<'r> {
        Reading { lines: self, at, now, instead: None, soon: false, under: FxMap::default(), said: FxMap::default(), goes: FxMap::default() }
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= ALIKE * (1.0 + b.abs())
}
