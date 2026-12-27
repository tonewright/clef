// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a custom shader of the mod's own writes as it runs: at each draw and
//! dispatch it reaches, the resources bound at the slots that work writes, as a run binds them, a slot a list's caller
//! bound counting as bound at the run. A compute pass's writes hold, once it has run, what they held marked as that
//! run's, a line of their own after the run (LOADER §6.5), which every copy taken of them carries. A run of another
//! ini's section is what the ini hands it, and a section such a run may enter says which slots it binds anew on the
//! way to each pass, which `Writes` joins across a load set.

use std::sync::Arc;

use xxmi_syntax::statement::{self, Hands, List, Statement};
use xxmi_syntax::{SectionKind, Span, Work};

use crate::names::Namer;
use crate::program::{Lowered, Source, Stmt};
pub use xxmi_answer::shaded::Target;

/// A custom shader of the mod's own that draws or dispatches, as what it writes.
#[derive(Debug, Clone, PartialEq)]
pub struct Pass {
    /// Its section's position.
    pub section: usize,
    /// Whether it draws or dispatches: a section doing both is two passes.
    pub work: Work,
    /// Each resource bound at a slot its work writes as it draws or dispatches, in any arm of an `if` and through the
    /// lists it runs: the slot's binding, then the resource's, in the order first bound. A resource is the mod's own
    /// where `xxmi_syntax::is_resource` holds of its name, else one of the game's, as `bb`.
    pub writes: Vec<(u32, u32)>,
    /// Each resource a `copy_desc` line of its section shapes: the resource's binding, then the slot's it copies.
    pub described: Vec<(u32, u32)>,
    /// Each `clear` line of its section.
    pub cleared: Vec<Cleared>,
    /// Each section a `run` of another ini may enter that reaches its work, and each slot that section binds anew on
    /// every way there: what a caller entering one bound at any other slot its work writes, it writes (`Writes`).
    pub anew: Vec<(usize, Vec<u32>)>,
}

/// A `clear` line: the binding it clears and the values it writes, as many as the line gives.
#[derive(Debug, Clone, PartialEq)]
pub struct Cleared {
    /// The binding cleared.
    pub binding: u32,
    /// The values in the line's order: a colour's channels, or a depth and a stencil.
    pub values: Vec<f32>,
}

/// A `run` of a section another ini holds, as what the ini hands that section to write.
#[derive(Debug, Clone, PartialEq)]
pub struct Handed {
    /// The run's statement.
    pub run: usize,
    /// Each resource bound at a slot a draw or a dispatch writes, on any way to the run: the slot's binding, then the
    /// resource's.
    pub bound: Vec<(u32, u32)>,
    /// As [`Pass::anew`], for a caller in another ini of a section the run is reached from.
    pub anew: Vec<(usize, Vec<u32>)>,
}

impl crate::Index {
    /// The target bound as `name`, lowercased, as the draw pass writing it binds and clears it; `None` where no draw pass
    /// writes it at `o0` or it is not cleared there, as only a target cleared at each use, the first, is drawn.
    pub fn target(&self, name: &str) -> Option<Target> {
        let at = self.bindings.iter().position(|had| had == name)? as u32;
        let named = |at: u32| self.bindings.get(at as usize).map(String::as_str);
        let pass = self.passes.iter().filter(|pass| pass.work == Work::Draw).find(|pass| pass.writes.iter().any(|&(slot, held)| held == at && named(slot) == Some("o0")))?;
        let cleared = |at: u32| pass.cleared.iter().find(|one| one.binding == at).map(|one| one.values.as_slice());
        let colour = cleared(at)?;
        let depth = pass.writes.iter().find(|&&(slot, held)| named(slot) == Some("od") && named(held).is_some_and(xxmi_syntax::is_resource)).map(|&(_, held)| held);
        let channel = |n: usize| colour.get(n).copied().unwrap_or(0.0);
        let spelled = self.spelled.get(name).map_or(name, String::as_str);
        Some(Target { name: xxmi_syntax::SectionKind::split(spelled).1.to_string(), depth: depth.is_some(), colour: std::array::from_fn(channel), cleared: depth.and_then(cleared).and_then(|values| values.first().copied()).unwrap_or(0.0) })
    }
}

impl crate::Index {
    /// Each resource a dispatch of the mod's own writes, by its binding's name: what its custom shaders and the runs it
    /// makes of another ini's are bound to at the slots they write, `handed` giving a run's those it hands
    /// ([`crate::Runs::run`]).
    pub fn dispatched<'a>(&'a self, handed: &dyn Fn(usize) -> &'a [String]) -> Vec<&'a str> {
        let named = |at: u32| self.bindings.get(at as usize).map_or("", String::as_str);
        let own = self.passes.iter().filter(|pass| pass.work == Work::Dispatch).flat_map(|pass| &pass.writes);
        let ran = self.handed.iter().flat_map(|ran| ran.bound.iter().filter(move |&&(slot, _)| handed(ran.run).iter().any(|had| had == named(slot))));
        own.chain(ran).map(|&(_, resource)| named(resource)).collect()
    }

    /// Each slot the draw pass `section`, lowercased, writes but a target, as a binding names it: what the pass, drawn
    /// into its targets alone, would leave unwritten.
    pub fn drawn_beside(&self, section: &str) -> Vec<&str> {
        let named = |at: u32| self.bindings.get(at as usize).map_or("", String::as_str);
        let Some(&at) = self.sections.get(section) else { return Vec::new() };
        let pass = self.passes.iter().find(|pass| pass.section == at && pass.work == Work::Draw);
        let target = |slot: &str| matches!(xxmi_syntax::slot(slot), Some((xxmi_syntax::Register::Output, _)));
        let mut out: Vec<&str> = Vec::new();
        for slot in pass.into_iter().flat_map(|pass| &pass.writes).map(|&(slot, _)| named(slot)).filter(|slot| !target(slot)) {
            if !out.contains(&slot) {
                out.push(slot);
            }
        }
        out
    }
}

type Bound = Vec<(u32, u32)>;

const ROUNDS: usize = 16;

/// Whether a run reaches a dispatch, from whether its section of the ini dispatches or else the name of its target in
/// another: a `[CustomShader*]` does; `None` where it is a list the ini cannot see into.
pub fn dispatches(own: Option<bool>, target: Option<&str>) -> Option<bool> {
    match (own, target) {
        (Some(own), _) => Some(own),
        (None, Some(target)) if SectionKind::of(target.as_bytes()) == SectionKind::CustomShader => Some(true),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Held {
    Written { draw: bool, dispatch: bool },
    Resource,
    Other,
}

#[derive(Clone, Default)]
struct Reached {
    marked: Bound,
    drawn: Bound,
    through: Vec<u32>,
    draws: bool,
    entered: Entered,
    leaves: [Left; 2],
}

// What a list has bound anew, and the slots it has closed, once its lines have run and once its `post` lines have.
#[derive(Clone, Default, PartialEq)]
struct Left {
    binds: Bound,
    closed: u64,
}

pub(crate) fn read(program: &mut Lowered) {
    let Lowered { sections, index, elsewhere, .. } = program;
    let held: Vec<Held> = index.bindings.iter().map(|name| match xxmi_syntax::slot(name) {
        None => Held::Resource,
        Some((register, _)) if register.writes() => Held::Written { draw: register.written_by(Work::Draw), dispatch: register.written_by(Work::Dispatch) },
        Some(_) => Held::Other,
    }).collect();
    let kinds: Vec<SectionKind> = sections.iter().map(|section| section.kind).collect();
    let custom: Vec<bool> = kinds.iter().map(|&kind| kind == SectionKind::CustomShader).collect();
    let runnable: Vec<bool> = kinds.iter().map(|&kind| matches!(kind, SectionKind::CommandList | SectionKind::CustomShader)).collect();
    let written = |dispatch: bool| held.iter().any(|held| matches!(held, Held::Written { dispatch: d, .. } if *d || !dispatch));
    if !written(true) && !custom.contains(&true) && (elsewhere.is_empty() || !written(false)) {
        return;
    }
    let callees: Vec<Vec<usize>> = sections.iter().map(|section| {
        let mut to = Vec::new();
        Stmt::each(&section.body, &mut |stmt| if let Stmt::Run { to: Some(at), .. } = stmt {
            if !to.contains(at) {
                to.push(*at);
            }
        });
        to
    }).collect();
    let (order, cycled) = callees_first(&callees);
    let local: Vec<bool> = sections.iter().map(|section| section.computes).collect();
    let computes = |to: Option<usize>, id: usize| dispatches(to.map(|at| local[at]), elsewhere.get(&id).map(String::as_str)).unwrap_or(false);
    let away = |id: usize| elsewhere.contains_key(&id);
    let open: Vec<u32> = (0..held.len() as u32).filter(|&at| matches!(held[at as usize], Held::Written { .. })).collect();
    let seen = Seen { computes: &computes, away: &away, held: &held, custom: &custom, open: &open, all: u64::MAX.checked_shr(64 - open.len().min(64) as u32).unwrap_or(0), drawing: custom.contains(&true) };
    let (mut inherited, mut reached) = (vec![Bound::new(); sections.len()], vec![Reached::default(); sections.len()]);
    for _ in 0..ROUNDS {
        let mut changed = false;
        for &at in &order {
            let mut walk = Walk::new(&seen, &reached, (at, false, false));
            let leaves = walk.run(&mut sections[at].body, seen.entering(&inherited[at]));
            let Walk { calls, marked, own, through, draws, .. } = walk;
            for (to, bound) in calls {
                changed |= union(&mut inherited[to], bound);
            }
            let reach = &mut reached[at];
            changed |= reach.leaves != leaves;
            reach.leaves = leaves;
            changed |= union(&mut reach.marked, marked) | union(&mut reach.drawn, own) | (draws && !reach.draws);
            for slot in through {
                if !reach.through.contains(&slot) {
                    reach.through.push(slot);
                    changed = true;
                }
            }
            reach.draws |= draws;
        }
        if !changed {
            break;
        }
    }
    let (mut passes, mut ran) = (Vec::new(), vec![Vec::new(); sections.len()]);
    for &at in &order {
        let section = &mut sections[at];
        let mut walk = Walk::new(&seen, &reached, (at, true, runnable[at]));
        walk.run(&mut section.body, seen.entering(&inherited[at]));
        let Walk { entered, handed, dispatched, draws, drawn, .. } = walk;
        (reached[at].entered, ran[at]) = (entered, handed);
        let shaped = |work: Work, writes: Bound| Pass { section: at, work, writes, described: section.described.clone(), cleared: section.cleared.clone(), anew: Vec::new() };
        if custom[at] && section.computes {
            passes.push(shaped(Work::Dispatch, dispatched));
        }
        if custom[at] && draws {
            passes.push(shaped(Work::Draw, drawn));
        }
    }
    for _ in 0..if cycled { ROUNDS } else { 0 } {
        let mut changed = false;
        for &at in order.iter().filter(|&&at| runnable[at]) {
            let mut walk = Walk::new(&seen, &reached, (at, false, true));
            walk.run(&mut sections[at].body, seen.entering(&inherited[at]));
            for (owner, closed) in walk.entered {
                changed |= enter(&mut reached[at].entered, owner, closed);
            }
        }
        if !changed {
            break;
        }
    }
    passes.sort_by_key(|pass| pass.section);
    let mut handed = Vec::<Handed>::new();
    for (run, bound) in ran.into_iter().flatten() {
        match handed.iter_mut().find(|had| had.run == run) {
            Some(had) => drop(union(&mut had.bound, bound)),
            None => handed.push(Handed { run, bound, anew: Vec::new() }),
        }
    }
    for (from, reach) in reached.iter().enumerate() {
        for (owner, closed) in &reach.entered {
            let entered = match *owner {
                Owner::Pass(section, work) => passes.iter_mut().find(|pass: &&mut Pass| pass.section == section && pass.work == work).map(|pass| &mut pass.anew),
                Owner::Draw if custom[from] => passes.iter_mut().find(|pass: &&mut Pass| pass.section == from && pass.work == Work::Draw).map(|pass| &mut pass.anew),
                Owner::Draw => None,
                Owner::Handed(run) => Some(match handed.iter().position(|had| had.run == run) {
                    Some(at) => &mut handed[at].anew,
                    None => {
                        handed.push(Handed { run, bound: Vec::new(), anew: Vec::new() });
                        &mut handed.last_mut().expect("just pushed").anew
                    }
                }),
            };
            entered.into_iter().for_each(|entered| entered.push((from, seen.slots(*closed))));
        }
    }
    handed.sort_by_key(|had| had.run);
    let index = Arc::make_mut(index);
    (index.passes, index.handed) = (passes, handed);
}

// The loader looks a setting up by its key and finds the first (LOADER §4, §9).
pub(crate) fn shading<'a>(list: &List, text: &dyn Fn(Span) -> &'a str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in &list.lines {
        let Statement::Setting { key, value } = line.statement else { continue };
        let key = text(key).trim().to_ascii_lowercase();
        if !out.iter().any(|(had, _)| *had == key) {
            out.push((key, text(value).trim().to_string()));
        }
    }
    out
}

pub(crate) fn shaped_and_cleared<'s>(list: &List, text: &dyn Fn(Span) -> &'s str, namer: &mut Namer) -> (Vec<(u32, u32)>, Vec<Cleared>) {
    let mut binding = |span: Span| {
        let written = text(span).trim();
        namer.binding(&crate::names::plain(written, xxmi_syntax::slot(written)))
    };
    let (mut described, mut cleared) = (Vec::new(), Vec::new());
    for line in &list.lines {
        match line.statement {
            Statement::Copy { destination, source, options } if statement::hands(options) == Hands::Description => described.push((binding(destination), binding(source))),
            Statement::Clear { target, values, count } => cleared.push(Cleared { binding: binding(target), values: values[..count as usize].to_vec() }),
            _ => {}
        }
    }
    (described, cleared)
}

fn union(into: &mut Bound, more: Bound) -> bool {
    let before = into.len();
    for one in more {
        if !into.contains(&one) {
            into.push(one);
        }
    }
    into.len() != before
}

fn callees_first(callees: &[Vec<usize>]) -> (Vec<usize>, bool) {
    let (mut state, mut order, mut cycled) = (vec![0u8; callees.len()], Vec::with_capacity(callees.len()), false);
    for root in 0..callees.len() {
        if state[root] != 0 {
            continue;
        }
        state[root] = 1;
        let mut stack = vec![(root, 0)];
        while let Some(&(at, next)) = stack.last() {
            let Some(&to) = callees[at].get(next) else {
                state[at] = 2;
                order.push(at);
                stack.pop();
                continue;
            };
            stack.last_mut().expect("a section on the stack").1 += 1;
            match state[to] {
                0 => {
                    state[to] = 1;
                    stack.push((to, 0));
                }
                1 => cycled = true,
                _ => {}
            }
        }
    }
    (order, cycled)
}

#[derive(Clone, Copy, PartialEq)]
enum Owner {
    Pass(usize, Work),
    Draw,
    Handed(usize),
}

type Entered = Vec<(Owner, u64)>;

fn enter(into: &mut Entered, owner: Owner, closed: u64) -> bool {
    match into.iter_mut().find(|(had, _)| *had == owner) {
        Some((_, had)) => {
            let changed = *had & closed != *had;
            *had &= closed;
            changed
        }
        None => {
            into.push((owner, closed));
            true
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Bind {
    slot: u32,
    resource: u32,
    called: bool,
}

#[derive(Clone)]
struct Way {
    binds: Vec<Bind>,
    open: u64,
}

struct Seen<'a> {
    computes: &'a dyn Fn(Option<usize>, usize) -> bool,
    away: &'a dyn Fn(usize) -> bool,
    held: &'a [Held],
    custom: &'a [bool],
    open: &'a [u32],
    all: u64,
    drawing: bool,
}

impl Seen<'_> {
    fn writes(&self, slot: u32, work: Work) -> bool {
        match self.held.get(slot as usize) {
            Some(Held::Written { draw, dispatch }) => if work == Work::Draw { *draw } else { *dispatch },
            _ => false,
        }
    }

    fn written(&self, bound: &[Bind], work: Work) -> Bound {
        bound.iter().filter(|bind| self.writes(bind.slot, work)).map(|bind| (bind.slot, bind.resource)).collect()
    }

    fn slot(&self, at: u32) -> bool {
        matches!(self.held.get(at as usize), Some(Held::Written { .. }))
    }

    fn resource(&self, at: u32) -> bool {
        self.held.get(at as usize) == Some(&Held::Resource)
    }

    fn entering(&self, inherited: &Bound) -> Way {
        let binds = inherited.iter().map(|&(slot, resource)| Bind { slot, resource, called: true }).collect();
        Way { binds, open: self.all }
    }

    fn left(&self, way: &Way) -> Left {
        Left { binds: way.binds.iter().filter(|bind| !bind.called).map(|bind| (bind.slot, bind.resource)).collect(), closed: self.closed(way) }
    }

    fn bit(&self, slot: u32) -> u64 {
        self.open.iter().position(|&open| open == slot).filter(|&at| at < 64).map_or(0, |at| 1 << at)
    }

    fn closed(&self, way: &Way) -> u64 {
        self.all & !way.open
    }

    fn slots(&self, closed: u64) -> Vec<u32> {
        self.open.iter().take(64).enumerate().filter(|&(at, _)| closed & (1 << at) != 0).map(|(_, &slot)| slot).collect()
    }
}

struct Walk<'a> {
    seen: &'a Seen<'a>,
    reached: &'a [Reached],
    at: usize,
    insert: bool,
    track: bool,
    post: bool,
    calls: Vec<(usize, Bound)>,
    marked: Bound,
    drawn: Bound,
    own: Bound,
    through: Vec<u32>,
    dispatched: Bound,
    draws: bool,
    entered: Entered,
    handed: Vec<(usize, Bound)>,
}

impl<'a> Walk<'a> {
    fn new(seen: &'a Seen<'a>, reached: &'a [Reached], (at, insert, track): (usize, bool, bool)) -> Self {
        let (marked, drawn, own, dispatched) = (Bound::new(), Bound::new(), Bound::new(), Bound::new());
        Walk { seen, reached, at, insert, track, post: false, calls: Vec::new(), marked, drawn, own, through: Vec::new(), dispatched, draws: false, entered: Vec::new(), handed: Vec::new() }
    }

    fn run(&mut self, body: &mut Vec<Stmt>, mut bound: Way) -> [Left; 2] {
        [false, true].map(|post| {
            self.post = post;
            self.walk(body, &mut bound);
            self.seen.left(&bound)
        })
    }

    fn walk(&mut self, body: &mut Vec<Stmt>, bound: &mut Way) {
        if !self.insert {
            body.iter_mut().for_each(|stmt| drop(self.step(stmt, bound)));
            return;
        }
        let mut out = Vec::with_capacity(body.len());
        for mut stmt in std::mem::take(body) {
            let ran = self.step(&mut stmt, bound);
            out.push(stmt);
            if let Some((run, post, written)) = ran {
                out.extend(written.into_iter().map(|(register, resource)| Stmt::Bind { to: resource, from: Source::Written { run: run as u32, at: register }, unless_null: false, post }));
            }
        }
        *body = out;
    }

    fn drew(&mut self, bind: Bind) {
        union(&mut self.drawn, vec![(bind.slot, bind.resource)]);
        match bind.called {
            true if !self.through.contains(&bind.slot) => self.through.push(bind.slot),
            true => {}
            false => drop(union(&mut self.own, vec![(bind.slot, bind.resource)])),
        }
    }

    fn enter(&mut self, owner: Owner, bound: &Way) {
        if self.track {
            enter(&mut self.entered, owner, self.seen.closed(bound));
        }
    }

    fn ran(&mut self, to: Option<usize>, id: usize, bound: &Way) {
        match to {
            Some(to) => {
                let Some(list) = self.reached.get(to).filter(|list| self.track && !list.entered.is_empty()) else { return };
                let closed = self.seen.closed(bound);
                for &(owner, inner) in &list.entered {
                    let owner = if owner == Owner::Draw && self.seen.custom[to] { Owner::Pass(to, Work::Draw) } else { owner };
                    enter(&mut self.entered, owner, closed | inner);
                }
            }
            None if (self.seen.away)(id) => {
                self.enter(Owner::Handed(id), bound);
                if self.insert {
                    self.handed.push((id, bound.binds.iter().map(|bind| (bind.slot, bind.resource)).collect()));
                }
            }
            None => {}
        }
    }

    // A view another list left bound says nothing of what a pass writes, as no shader need declare it; one a pass's own
    // section runs a list to bind does.
    fn left(&self, to: usize, phase: usize, bound: &mut Way) {
        let Some(list) = self.reached.get(to).filter(|_| self.seen.custom[self.at] && !self.seen.custom[to]) else { return };
        let left = &list.leaves[phase];
        bound.binds.retain(|bind| self.seen.bit(bind.slot) & left.closed == 0);
        bound.open &= !left.closed;
        for &(slot, resource) in &left.binds {
            let bind = Bind { slot, resource, called: false };
            if !bound.binds.contains(&bind) {
                bound.binds.push(bind);
            }
        }
    }

    fn step(&mut self, stmt: &mut Stmt, bound: &mut Way) -> Option<(usize, bool, Bound)> {
        let post = match stmt {
            Stmt::If(_) => self.post,
            Stmt::Run { to: Some(to), split: true, post: false, .. } if self.post => {
                self.left(*to, 1, bound);
                return None;
            }
            Stmt::Bind { post, .. } | Stmt::Line { post, .. } | Stmt::Run { post, .. } | Stmt::Dispatch { post, .. } | Stmt::Set { post, .. } | Stmt::Check { post, .. } | Stmt::Picture { post, .. } | Stmt::Snapshot { post, .. } => *post,
        };
        if post != self.post {
            return None;
        }
        let ran = match stmt {
            Stmt::If(arms) => {
                let mut after = match arms.last().is_some_and(|(when, _)| when.is_none()) {
                    true => Way { binds: Vec::new(), open: 0 },
                    false => bound.clone(),
                };
                for (_, arm) in arms.iter_mut() {
                    let mut ends = bound.clone();
                    self.walk(arm, &mut ends);
                    ends.binds.into_iter().for_each(|bind| if !after.binds.contains(&bind) { after.binds.push(bind) });
                    after.open |= ends.open;
                }
                *bound = after;
                None
            }
            Stmt::Bind { to, from, .. } if self.seen.slot(*to) => {
                let held: Vec<u32> = match from {
                    Source::Binding(from) if self.seen.resource(*from) => vec![*from],
                    Source::Binding(from) => bound.binds.iter().filter(|bind| bind.slot == *from).map(|bind| bind.resource).collect(),
                    _ => Vec::new(),
                };
                bound.binds.retain(|bind| bind.slot != *to);
                bound.open &= !self.seen.bit(*to);
                bound.binds.extend(held.into_iter().map(|resource| Bind { slot: *to, resource, called: false }));
                None
            }
            Stmt::Line { draws: true, .. } => {
                self.draws = true;
                for bind in bound.binds.iter().copied().filter(|bind| self.seen.writes(bind.slot, Work::Draw)).collect::<Vec<_>>() {
                    self.drew(bind);
                }
                if self.seen.drawing {
                    self.enter(Owner::Draw, bound);
                }
                None
            }
            Stmt::Run { to, id, post, split } => {
                let split = *split;
                self.calls.extend(to.map(|to| (to, bound.binds.iter().map(|bind| (bind.slot, bind.resource)).collect())));
                self.ran(*to, *id, bound);
                if let Some(list) = to.filter(|to| !self.seen.custom[*to]).and_then(|to| self.reached.get(to)) {
                    self.draws |= list.draws;
                    for &(slot, resource) in &list.drawn {
                        self.drew(Bind { slot, resource, called: false });
                    }
                    for bind in bound.binds.iter().copied().filter(|bind| list.through.contains(&bind.slot)).collect::<Vec<_>>() {
                        self.drew(bind);
                    }
                }
                let ran = (self.seen.computes)(*to, *id).then(|| {
                    let mut written = self.seen.written(&bound.binds, Work::Dispatch);
                    union(&mut written, to.and_then(|to| self.reached.get(to)).map(|reached| reached.marked.clone()).unwrap_or_default());
                    (*id, *post, written)
                });
                if let Some(to) = *to {
                    self.left(to, usize::from(!split), bound);
                }
                ran
            }
            Stmt::Dispatch { id, post } => {
                let written = self.seen.written(&bound.binds, Work::Dispatch);
                union(&mut self.dispatched, written.clone());
                self.enter(Owner::Pass(self.at, Work::Dispatch), bound);
                Some((*id, *post, written))
            }
            _ => None,
        };
        if let Some((_, _, written)) = &ran {
            union(&mut self.marked, written.clone());
        }
        ran
    }
}

#[cfg(test)]
mod tests;
