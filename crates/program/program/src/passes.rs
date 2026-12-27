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
            let leaves = walk.run(&mut sections[at].body, &inherited[at]);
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
        walk.run(&mut section.body, &inherited[at]);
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
            walk.run(&mut sections[at].body, &inherited[at]);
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

mod walk;
use walk::*;

#[cfg(test)]
mod tests;
