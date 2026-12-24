// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A value as a function of a program's inputs: a diagram whose leaves are what it comes to -- a
//! number, unknown, or an input as itself -- over the inputs' names.

use std::cell::{Cell, RefCell};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use fx_hash::{FxMap, FxSet};

use super::expr::{apply, unary, Expr, Node, Op, Unary, Value};
use crate::{limited, Compare, Diagram, Reach, STEPS};

mod either;
mod joins;
mod limits;
pub use either::widened;
pub use joins::Joins;
pub use xxmi_expr::Side;

/// What a value comes to at one state.
#[derive(Debug, Clone, Copy)]
pub enum Leaf {
    Num(f64),
    /// What the game or the player decides and no fact states.
    Unknown,
    /// Given up as too much to work out, whatever decides it: unknown, and never taken for the game's.
    Lost,
    /// An input, as itself.
    Input(u32),
    /// The loader's `time`, in seconds, times a number: only scaling keeps it, anything else of it is unknown.
    Clock(f64),
    /// Unknown, as what the game binds that no fact states at every draw: kept through what is worked out of it, so a
    /// run can tell what is written under it; with the number it comes to at the
    /// part's colour pass, NaN where no fact says, which parts the draws under it.
    Sighted(f64),
    /// A side of the picture the draw renders into, read bare: anything worked out of it reads the number the model
    /// holds for it, unknown where that is NaN, so a leaf stays two words.
    Screen(Side, f64),
    /// One of the whole numbers below 64 whose bits it holds, which one no one can tell: unknown, but to a comparison
    /// they all answer alike.
    Either(u64),
}

impl Leaf {
    /// What it comes to where it is worked with rather than kept: a screen's side as the model's number, one of several
    /// numbers as unknown.
    pub fn modelled(self) -> Leaf {
        match self {
            Self::Screen(_, n) if n.is_nan() => Self::Unknown,
            Self::Screen(_, n) => Self::Num(n),
            Self::Either(_) => Self::Unknown,
            other => other,
        }
    }

    /// Whether nothing says what it comes to, given up or not.
    pub fn is_unknown(&self) -> bool {
        matches!(self, Self::Unknown | Self::Lost)
    }
}

impl PartialEq for Leaf {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Num(a), Self::Num(b)) => a.to_bits() == b.to_bits(),
            (Self::Unknown, Self::Unknown) | (Self::Lost, Self::Lost) => true,
            (Self::Input(a), Self::Input(b)) => a == b,
            (Self::Clock(a), Self::Clock(b)) => a.to_bits() == b.to_bits(),
            (Self::Sighted(a), Self::Sighted(b)) => a.to_bits() == b.to_bits(),
            (Self::Screen(a, x), Self::Screen(b, y)) => a == b && x.to_bits() == y.to_bits(),
            (Self::Either(a), Self::Either(b)) => a == b,
            _ => false,
        }
    }
}

impl Eq for Leaf {}

impl Hash for Leaf {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            Self::Num(n) => (0u8, n.to_bits()).hash(state),
            Self::Unknown => 1u8.hash(state),
            Self::Input(slot) => (2u8, *slot).hash(state),
            Self::Clock(scale) => (3u8, scale.to_bits()).hash(state),
            Self::Sighted(colour) => (4u8, colour.to_bits()).hash(state),
            Self::Screen(side, model) => (5u8, *side, model.to_bits()).hash(state),
            Self::Either(values) => (6u8, *values).hash(state),
            Self::Lost => 7u8.hash(state),
        }
    }
}

/// A value as a function of the inputs.
pub type Sym = Diagram<Leaf>;

/// Which of a condition's leaves a region is made of.
#[derive(Clone, Copy, PartialEq)]
pub enum Want {
    /// True, or unknown: where an arm may run.
    Taken,
    /// False, or unknown: where the arms after it may.
    Passed,
}

/// What an input can be, by its slot.
pub type Domain<'a> = &'a dyn Fn(u32) -> Option<&'a [f64]>;

/// One number whatever the inputs are.
pub fn num(n: f64) -> Sym {
    Diagram::leaf(Leaf::Num(n))
}

/// Unknown whatever the inputs are.
pub fn unknown() -> Sym {
    Diagram::leaf(Leaf::Unknown)
}

/// Given up whatever the inputs are.
pub fn lost() -> Sym {
    Diagram::leaf(Leaf::Lost)
}

/// The input in `slot`, as itself.
pub fn input(slot: u32) -> Sym {
    Diagram::leaf(Leaf::Input(slot))
}

/// Unknown as what the game binds that no fact states at every draw, whatever the inputs are: `colour` where the facts
/// say what it reads at the part's colour pass.
pub fn sighted(colour: Option<f64>) -> Sym {
    Diagram::leaf(at_pass(colour.unwrap_or(f64::NAN)))
}

/// The loader's `time` times `scale`.
pub fn clock(scale: f64) -> Sym {
    Diagram::leaf(Leaf::Clock(scale))
}

/// The side `side` of the picture a draw renders into, read as `model` wherever it is worked with.
pub fn screen(side: Side, model: Option<f64>) -> Sym {
    Diagram::leaf(Leaf::Screen(side, model.unwrap_or(f64::NAN)))
}

/// What a loader keyword reads as: `time` the clock, a size keyword (`rt_width`) the screen's side read as `model`
/// once worked with; `None` for another name.
pub fn keyword(name: &str, model: Option<f64>) -> Option<Sym> {
    match name {
        "time" => Some(clock(1.0)),
        _ => xxmi_expr::screen_side(name).map(|side| screen(side, model)),
    }
}

/// `value`, a bare screen side read as its model's number: what a cell no parameter reads keeps.
pub fn worked(value: Sym) -> Sym {
    match value.constant() {
        Some(&bare @ Leaf::Screen(..)) => Diagram::leaf(bare.modelled()),
        _ => value,
    }
}

/// `value` with each input it comes to replaced by the values the input can hold; unknown where those are not known.
pub fn spelled(value: &Sym, domain: Domain, memo: &Memo) -> Sym {
    value.bind(|held| match held {
        Leaf::Input(slot) => over(*slot, domain, memo, num),
        other => Diagram::leaf(*other),
    })
}

fn truth(truth: bool, memo: &Memo) -> Sym {
    memo.num(if truth { 1.0 } else { 0.0 })
}

/// Whether every leaf is true, or every leaf is false.
pub fn decided(value: &Sym) -> Option<bool> {
    let mut leaves = value.leaves().map(|leaf| match leaf.modelled() {
        Leaf::Num(n) => Some(n != 0.0),
        _ => None,
    });
    let first = leaves.next()??;
    leaves.all(|t| t == Some(first)).then_some(first)
}

type Joined = FxMap<(Diagram<bool>, Diagram<bool>), Diagram<bool>>;

/// The names a run's inputs are tested by, the states they reach, and what it has already worked out: a frame at rest
/// repeats the last one, so the frames after the first find their answers here.
pub struct Memo {
    names: Vec<String>,
    reach: Reach,
    numbers: RefCell<FxMap<u64, Sym>>,
    anded: RefCell<Joined>,
    ored: RefCell<Joined>,
    compared: RefCell<FxMap<(Compare, u32, i32), Diagram<bool>>>,
    picked: RefCell<FxMap<(Compare, u32, i32), Sym>>,
    paired: RefCell<FxMap<(Op, Sym, Sym), Option<Sym>>>,
    past: Cell<bool>,
    joined: RefCell<FxMap<joins::Join, Option<Sym>>>,
    regions: RefCell<FxMap<(Sym, bool), Diagram<bool>>>,
    written: RefCell<FxSet<Diagram<bool>>>,
    beside: Option<Arc<joins::Made>>,
}

impl Memo {
    /// The names of its inputs, by slot.
    pub fn into_names(self) -> Vec<String> {
        self.names
    }

    /// A run over inputs named `names`, by slot.
    pub fn new(names: Vec<String>) -> Self {
        Self {
            names,
            reach: Reach::default(),
            numbers: RefCell::default(),
            anded: RefCell::default(),
            ored: RefCell::default(),
            compared: RefCell::default(),
            picked: RefCell::default(),
            paired: RefCell::default(),
            past: Cell::default(),
            joined: RefCell::default(),
            regions: RefCell::default(),
            written: RefCell::default(),
            beside: None,
        }
    }

    /// This run with its inputs held to the states `reach` holds them to, every other free.
    pub fn reaching(self, reach: Reach) -> Self {
        Self { reach, ..self }
    }

    /// This run beside others over inputs of the same names: a join one of them worked out is not worked out again.
    pub fn beside(self, joins: &Joins) -> Self {
        Self { beside: Some(joins.over(&self.names)), ..self }
    }

    /// The one arm of a fork on `condition` under `when` that the states reached take: `true` the taken, `false` the
    /// passed. None where they take both, or where one is never taken whatever its inputs hold.
    pub fn reached_side<'w>(&self, condition: &Sym, when: impl FnOnce() -> &'w Diagram<bool>) -> Option<bool> {
        let taken = self.region(condition, Want::Taken);
        if !self.reach.bears(&taken) {
            return None;
        }
        let when = when();
        let (taken, passed) = (self.and(when, &taken), self.and(when, &self.region(condition, Want::Passed)));
        if taken.is_never() || passed.is_never() {
            return None;
        }
        match (self.reach.never(&taken), self.reach.never(&passed)) {
            (false, true) => Some(true),
            (true, false) => Some(false),
            _ => None,
        }
    }

    /// One more input, named: its slot.
    pub fn name(&mut self, name: String) -> u32 {
        self.beside = None;
        self.names.push(name);
        self.names.len() as u32 - 1
    }

    /// The names its inputs are tested by, by slot.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// One number whatever the inputs are, made once a run.
    pub fn num(&self, n: f64) -> Sym {
        // A whole number's bits lie at the top, which the hash leaves in a few buckets under one tag.
        self.numbers.borrow_mut().entry(n.to_bits().swap_bytes()).or_insert_with(|| num(n)).clone()
    }

    /// Where both hold, looked up where the same two were joined before.
    pub fn and(&self, a: &Diagram<bool>, b: &Diagram<bool>) -> Diagram<bool> {
        if a.constant().is_some() || b.constant().is_some() || a == b {
            return a.and(b);
        }
        self.anded.borrow_mut().entry((a.clone(), b.clone())).or_insert_with(|| a.and(b)).clone()
    }

    /// Where either holds, looked up where the same two were joined before.
    pub fn or(&self, a: &Diagram<bool>, b: &Diagram<bool>) -> Diagram<bool> {
        if a.constant().is_some() || b.constant().is_some() || a == b {
            return a.or(b);
        }
        self.ored.borrow_mut().entry((a.clone(), b.clone())).or_insert_with(|| a.or(b)).clone()
    }

    fn compared(&self, slot: u32, compare: Compare, value: i32) -> Diagram<bool> {
        self.compared.borrow_mut().entry((compare, slot, value)).or_insert_with(|| Diagram::compare(&self.names[slot as usize], compare, value)).clone()
    }

    /// `taken` where `condition` is true, `passed` where it is false, and where it is unknown, what the two agree on
    /// and unknown where they differ, sighted where the condition is and neither is unknown.
    pub fn select(&self, condition: &Sym, taken: &Sym, passed: &Sym) -> Sym {
        self.select_by(condition, taken, passed, false)
    }

    /// [`Memo::select`], one of the two where the condition is unknown: a comparison they answer alike is told.
    pub fn either(&self, condition: &Sym, taken: &Sym, passed: &Sym) -> Sym {
        self.select_by(condition, taken, passed, true)
    }

    fn select_by(&self, condition: &Sym, taken: &Sym, passed: &Sym, sets: bool) -> Sym {
        let agreed = |mark: Leaf| taken.apply(passed, |a, b| match (a, b) {
            _ if a == b => *a,
            _ if [mark, *a, *b].contains(&Leaf::Lost) => Leaf::Lost,
            _ if sets && mark == Leaf::Unknown => either::of(*a, *b),
            (Leaf::Unknown | Leaf::Either(_), _) | (_, Leaf::Unknown | Leaf::Either(_)) => Leaf::Unknown,
            _ => at_colour(mark, *a, *b),
        });
        match condition.constant().map(|leaf| leaf.modelled()).as_ref() {
            _ if taken == passed => return taken.clone(),
            Some(Leaf::Num(n)) => return if *n != 0.0 { taken.clone() } else { passed.clone() },
            Some(&mark @ (Leaf::Unknown | Leaf::Lost | Leaf::Sighted(_))) => return self.within(|| agreed(mark)),
            _ => {}
        }
        let key = (condition.clone(), taken.clone(), passed.clone(), sets);
        if let Some(had) = self.joined.borrow().get(&key) {
            return self.or_lost(had.clone());
        }
        let work = || condition.bind(|leaf| match &leaf.modelled() {
            Leaf::Num(n) if *n != 0.0 => taken.clone(),
            Leaf::Num(_) => passed.clone(),
            Leaf::Unknown | Leaf::Clock(_) | Leaf::Screen(..) | Leaf::Either(_) => agreed(Leaf::Unknown),
            &mark @ (Leaf::Lost | Leaf::Sighted(_)) => agreed(mark),
            Leaf::Input(slot) => self.compared(*slot, Compare::Ne, 0).select(taken, passed),
        });
        let made = limited(STEPS, || match &self.beside {
            Some(beside) => beside.joined(&key, work),
            None => work(),
        });
        self.joined.borrow_mut().insert(key, made.clone());
        self.or_lost(made)
    }

    /// Where a condition's leaves are what `want` asks for: an input where it is not zero for `Taken`, zero for
    /// `Passed`, and unknown either way.
    pub fn region(&self, value: &Sym, want: Want) -> Diagram<bool> {
        let taken = want == Want::Taken;
        let of = |leaf: &Leaf| match &leaf.modelled() {
            Leaf::Num(n) => Diagram::leaf((*n != 0.0) == taken),
            Leaf::Sighted(colour) if !colour.is_nan() => Diagram::leaf((*colour != 0.0) == taken),
            Leaf::Unknown | Leaf::Lost | Leaf::Clock(_) | Leaf::Sighted(_) | Leaf::Screen(..) | Leaf::Either(_) => Diagram::always(),
            Leaf::Input(slot) => self.compared(*slot, if taken { Compare::Ne } else { Compare::Eq }, 0),
        };
        if let Some(leaf) = value.constant() {
            return of(leaf);
        }
        let key = (value.clone(), taken);
        if let Some(had) = self.regions.borrow().get(&key) {
            return had.clone();
        }
        let made = value.bind(of);
        self.regions.borrow_mut().insert(key, made.clone());
        made
    }

    fn picked(&self, compare: Compare, slot: u32, value: i32) -> Sym {
        self.picked
            .borrow_mut()
            .entry((compare, slot, value))
            .or_insert_with(|| self.compared(slot, compare, value).map(|held| Leaf::Num(if *held { 1.0 } else { 0.0 })))
            .clone()
    }
}

/// Evaluate over the inputs, reading variables through `look` and names through `atoms`.
pub fn eval(nodes: &[Node], expr: Expr, look: &dyn Fn(usize) -> Sym, atoms: &[Value], domain: Domain, memo: &Memo) -> Sym {
    eval_named(nodes, expr, look, (atoms, &|_| None), domain, memo)
}

/// [`eval`], a name `named` gives a value read as that rather than through `atoms`: one that turns on the inputs.
pub fn eval_named(nodes: &[Node], expr: Expr, look: &dyn Fn(usize) -> Sym, (atoms, named): (&[Value], &dyn Fn(usize) -> Option<Sym>), domain: Domain, memo: &Memo) -> Sym {
    let eval = |e: Expr| eval_named(nodes, e, look, (atoms, named), domain, memo);
    match nodes[expr.0 as usize] {
        Node::Num(n) => memo.num(n),
        Node::Var(slot) => look(slot as usize),
        Node::Atom(slot) => match (named(slot as usize), atoms[slot as usize]) {
            (Some(value), _) => value,
            (None, Value::Num(n)) => memo.num(n),
            (None, Value::Unknown) => unknown(),
        },
        Node::Not(inner) => pairwise(&eval(inner), &memo.num(0.0), Op::Eq, domain, memo),
        Node::Neg(inner) => pairwise(&memo.num(0.0), &eval(inner), Op::Sub, domain, memo),
        Node::Unary(op, inner) => lifted(&eval(inner), op, domain, memo),
        Node::Binary(op @ (Op::And | Op::Or), l, r) => {
            let left = eval(l);
            if let Some(decided) = decided(&left) {
                if decided == (op == Op::Or) {
                    return truth(decided, memo);
                }
                return truthy(&eval(r), domain, memo);
            }
            let right = truthy(&eval(r), domain, memo);
            if decided(&right) == Some(op == Op::Or) {
                return right;
            }
            match op {
                Op::And => both(&left, &right, memo),
                _ => memo.select(&left, &truth(true, memo), &right),
            }
        }
        Node::Binary(op, l, r) => pairwise(&eval(l), &eval(r), op, domain, memo),
    }
}

/// [`eval`] of a key's `condition`, where a term reading any slot `fallen` names holds rather than being evaluated.
pub fn guard(nodes: &[Node], expr: Expr, look: &dyn Fn(usize) -> Sym, atoms: &[Value], domain: Domain, memo: &Memo, fallen: &dyn Fn(usize) -> bool) -> Sym {
    let guard = |e: Expr| guard(nodes, e, look, atoms, domain, memo, fallen);
    match nodes[expr.0 as usize] {
        Node::Binary(op @ (Op::And | Op::Or), l, r) => {
            let (left, right) = (guard(l), truthy(&guard(r), domain, memo));
            match (decided(&left), op) {
                (Some(true), Op::And) | (Some(false), Op::Or) => right,
                (Some(decided), _) => truth(decided, memo),
                (None, Op::And) => both(&left, &right, memo),
                (None, _) => memo.select(&left, &truth(true, memo), &right),
            }
        }
        _ => {
            let mut slots = Vec::new();
            super::expr::reads(nodes, expr, &mut slots, &mut Vec::new());
            if slots.into_iter().any(fallen) {
                truth(true, memo)
            } else {
                eval(nodes, expr, look, atoms, domain, memo)
            }
        }
    }
}

// A sighting is false at rest, so beside an unknown under `&&` the two are false at rest too: a sighting, unknown at
// the colour pass unless it is false there.
fn both(left: &Sym, right: &Sym, memo: &Memo) -> Sym {
    let sighted = |one: &Sym| one.leaves().any(|leaf| matches!(leaf, Leaf::Sighted(_)));
    if !sighted(left) && !sighted(right) {
        return memo.select(left, right, &truth(false, memo));
    }
    let kept = |by: &Sym, of: &Sym| memo.within(|| by.apply(of, |by, of| match (*by, *of) {
        (Leaf::Sighted(colour), Leaf::Unknown) => at_pass(if colour == 0.0 { 0.0 } else { f64::NAN }),
        _ => *of,
    }));
    memo.select(&kept(right, left), &kept(left, right), &truth(false, memo))
}

fn truthy(value: &Sym, domain: Domain, memo: &Memo) -> Sym {
    match value.leaves().all(|leaf| matches!(leaf, Leaf::Num(n) if n.to_bits() == 0 || *n == 1.0)) {
        true => value.clone(),
        false => pairwise(value, &memo.num(0.0), Op::Ne, domain, memo),
    }
}

fn pairwise(left: &Sym, right: &Sym, op: Op, domain: Domain, memo: &Memo) -> Sym {
    if let (Some(&a), Some(&b)) = (left.constant(), right.constant()) {
        if let Some(told) = either::compared(op, a, b) {
            return memo.num(told);
        }
    }
    match (left.constant().map(|one| one.modelled()).as_ref(), right.constant().map(|one| one.modelled()).as_ref()) {
        (Some(Leaf::Num(x)), Some(Leaf::Num(y))) => return leaf(apply(op, *x, *y)),
        (Some(Leaf::Lost), _) | (_, Some(Leaf::Lost)) => return lost(),
        (Some(Leaf::Unknown), _) if !right.leaves().any(|leaf| *leaf == Leaf::Lost) => return unknown(),
        (_, Some(Leaf::Unknown)) if !left.leaves().any(|leaf| *leaf == Leaf::Lost) => return unknown(),
        (Some(Leaf::Input(slot)), Some(Leaf::Num(y))) => {
            if let (Some(compare), Some(y)) = (comparison(op), whole(*y)) {
                return memo.picked(compare, *slot, y);
            }
        }
        (Some(Leaf::Num(x)), Some(Leaf::Input(slot))) => {
            if let (Some(compare), Some(x)) = (comparison(op), whole(*x)) {
                return memo.picked(flipped(compare), *slot, x);
            }
        }
        _ => {}
    }
    let key = (op, left.clone(), right.clone());
    let had = memo.paired.borrow().get(&key).cloned();
    let made = had.unwrap_or_else(|| {
        let made = limited(STEPS, || left.apply(right, |a, b| (*a, *b)).bind(|(a, b)| combine(op, *a, *b, domain, memo)));
        let kept = made.filter(|made| made.size() <= Sym::BUDGET);
        memo.paired.borrow_mut().insert(key, kept.clone());
        kept
    });
    memo.or_lost(made)
}

fn leaf(value: Value) -> Sym {
    match value {
        Value::Num(n) => num(n),
        Value::Unknown => unknown(),
    }
}

fn lifted(value: &Sym, op: Unary, domain: Domain, memo: &Memo) -> Sym {
    let undecidable = value.leaves().any(|held| match held {
        Leaf::Input(slot) => domain(*slot).is_none_or(|values| values.iter().any(|v| whole(*v).is_none())),
        _ => false,
    });
    if undecidable {
        return unknown();
    }
    memo.within(|| value.bind(|held| match &held.modelled() {
        Leaf::Num(n) => leaf(unary(op, *n)),
        Leaf::Lost => lost(),
        Leaf::Unknown | Leaf::Clock(_) | Leaf::Screen(..) | Leaf::Either(_) => unknown(),
        Leaf::Sighted(colour) => sighted(known(*colour, 0.0, |x, _| unary(op, x))),
        Leaf::Input(slot) => over(*slot, domain, memo, |v| leaf(unary(op, v))),
    }))
}

/// What `slot` reads as each case's value, the last's where it holds none of them.
pub fn among(slot: u32, cases: &[(f64, Sym)], memo: &Memo) -> Sym {
    let values: Vec<f64> = cases.iter().map(|(value, _)| *value).collect();
    over(slot, &|_| Some(&values[..]), memo, |value| cases.iter().find(|(at, _)| *at == value).map_or_else(unknown, |(_, held)| held.clone()))
}

fn over(slot: u32, domain: Domain, memo: &Memo, each: impl Fn(f64) -> Sym) -> Sym {
    let Some(values) = domain(slot) else { return unknown() };
    let mut out: Option<Sym> = None;
    for &v in values.iter().rev() {
        let Some(pinned) = whole(v) else { return unknown() };
        let here = each(v);
        out = Some(match out {
            None => here,
            Some(rest) => memo.compared(slot, Compare::Eq, pinned).select(&here, &rest),
        });
    }
    out.unwrap_or_else(unknown)
}

fn comparison(op: Op) -> Option<Compare> {
    Some(match op {
        Op::Eq => Compare::Eq,
        Op::Ne => Compare::Ne,
        Op::Lt => Compare::Lt,
        Op::Le => Compare::Le,
        Op::Gt => Compare::Gt,
        Op::Ge => Compare::Ge,
        _ => return None,
    })
}

fn flipped(compare: Compare) -> Compare {
    match compare {
        Compare::Lt => Compare::Gt,
        Compare::Gt => Compare::Lt,
        Compare::Le => Compare::Ge,
        Compare::Ge => Compare::Le,
        same => same,
    }
}

fn whole(n: f64) -> Option<i32> {
    (n.fract() == 0.0 && n >= f64::from(i32::MIN) && n <= f64::from(i32::MAX)).then_some(n as i32)
}

fn combine(op: Op, a: Leaf, b: Leaf, domain: Domain, memo: &Memo) -> Sym {
    if let Some(told) = either::compared(op, a, b) {
        return memo.num(told);
    }
    match (a.modelled(), b.modelled()) {
        (Leaf::Num(x), Leaf::Num(y)) => leaf(apply(op, x, y)),
        (Leaf::Lost, _) | (_, Leaf::Lost) => lost(),
        (Leaf::Unknown, _) | (_, Leaf::Unknown) => unknown(),
        (Leaf::Sighted(_), _) | (_, Leaf::Sighted(_)) => sighted(known(colour(a), colour(b), |x, y| apply(op, x, y))),
        (Leaf::Clock(scale), Leaf::Num(by)) | (Leaf::Num(by), Leaf::Clock(scale)) if op == Op::Mul => clock(scale * by),
        (Leaf::Clock(scale), Leaf::Num(by)) if op == Op::Div && by != 0.0 => clock(scale / by),
        (Leaf::Clock(_) | Leaf::Screen(..) | Leaf::Either(_), _) | (_, Leaf::Clock(_) | Leaf::Screen(..) | Leaf::Either(_)) => unknown(),
        (Leaf::Input(slot), Leaf::Num(y)) if comparison(op).is_some() && whole(y).is_some() => {
            memo.picked(comparison(op).expect("a comparison"), slot, whole(y).expect("a whole number"))
        }
        (Leaf::Num(x), Leaf::Input(slot)) if comparison(op).is_some() && whole(x).is_some() => {
            memo.picked(flipped(comparison(op).expect("a comparison")), slot, whole(x).expect("a whole number"))
        }
        (Leaf::Input(slot), other) => over(slot, domain, memo, |v| combine(op, Leaf::Num(v), other, domain, memo)),
        (other, Leaf::Input(slot)) => over(slot, domain, memo, |v| combine(op, other, Leaf::Num(v), domain, memo)),
    }
}

fn colour(leaf: Leaf) -> f64 {
    match leaf.modelled() {
        Leaf::Num(n) | Leaf::Sighted(n) => n,
        _ => f64::NAN,
    }
}

fn at_colour(mark: Leaf, taken: Leaf, passed: Leaf) -> Leaf {
    match mark {
        Leaf::Sighted(held) if !held.is_nan() => at_pass(colour(if held != 0.0 { taken } else { passed })),
        Leaf::Sighted(_) => at_pass(f64::NAN),
        other => other,
    }
}

fn known(x: f64, y: f64, worked: impl Fn(f64, f64) -> Value) -> Option<f64> {
    match (x.is_nan() || y.is_nan(), worked(x, y)) {
        (false, Value::Num(n)) => Some(n),
        _ => None,
    }
}

fn at_pass(colour: f64) -> Leaf {
    Leaf::Sighted(if colour.is_nan() { f64::NAN } else { colour + 0.0 })
}

#[cfg(test)]
mod tests;
