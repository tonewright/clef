// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeMap, BTreeSet};

use xxmi_eval::{conditions, Binding, Conditions, Run};
use xxmi_program::{identity, Index, Program, Stmt};
use xxmi_framework_table::{Framework, Writes};
use xxmi_host::{Host, Scene};
use xxmi_given::Inputs;
use xxmi_kinds::{inputs, kinds};
use xxmi_syntax::{Register, Stage};

use super::{settle_drawn, Bound, Settled};

pub mod random;

fn ids(body: &[Stmt], draws: bool, out: &mut BTreeSet<usize>) {
    for stmt in body {
        match stmt {
            Stmt::If(arms) => arms.iter().for_each(|(_, body)| ids(body, draws, out)),
            Stmt::Line { id, draws: true, .. } => _ = out.insert(*id),
            Stmt::Line { id, .. } | Stmt::Set { id, .. } | Stmt::Run { id, .. } if !draws => _ = out.insert(*id),
            _ => {}
        }
    }
}

fn checked_slots(program: &Program) -> BTreeSet<u32> {
    fn walk(body: &[Stmt], targets: &mut BTreeSet<u32>, copies: &mut Vec<(u32, u32)>) {
        for stmt in body {
            match stmt {
                Stmt::If(arms) => arms.iter().for_each(|(_, body)| walk(body, targets, copies)),
                Stmt::Check { target, .. } => _ = targets.insert(*target),
                Stmt::Bind { to, from: xxmi_program::Source::Binding(from), .. } => copies.push((*to, *from)),
                _ => {}
            }
        }
    }
    let (mut targets, mut copies) = (BTreeSet::new(), Vec::new());
    program.sections.iter().for_each(|section| walk(&section.body, &mut targets, &mut copies));
    while let Some(from) = copies.iter().find(|(to, from)| targets.contains(to) && !targets.contains(from)).map(|&(_, from)| from) {
        targets.insert(from);
    }
    targets.into_iter().filter(|&at| program.index.bindings.get(at as usize).is_some_and(|name| xxmi_program::reset_on_entry(name))).collect()
}

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

const EITHER: [f64; 2] = [0.0, 1.0];

fn free<'a>(program: &'a Program, inputs: &Inputs, host: &dyn Host) -> Vec<&'a str> {
    let free = program.index.names.iter().enumerate().filter(|(slot, name)| {
        !program.zero[*slot] && !inputs.values.contains_key(*name) && !inputs.hosted.contains(name.as_str()) && host.variable(name).is_none()
    });
    free.map(|(_, name)| name.as_str()).collect()
}

/// Up to `at_most` states of `program`'s variables, every one of them where they are that few.
pub fn states(program: &Program, inputs: &Inputs, host: &dyn Host, at_most: usize) -> Vec<BTreeMap<String, f64>> {
    let named: Vec<f64> = (0..=program.checks.named().len()).map(|identity| identity as f64).collect();
    let checked: Vec<String> = match program.checks.is_empty() {
        true => Vec::new(),
        false => checked_slots(program).into_iter().map(|at| xxmi_program::identity(&program.index.bindings[at as usize])).collect(),
    };
    let pressed = |of: &str| -> Vec<f64> { program.keys().iter().flat_map(|key| program.key_lists(key)).filter(|(name, _)| name.eq_ignore_ascii_case(of)).flat_map(|(_, list)| list.iter().copied()).collect() };
    let held: Vec<(&str, Vec<f64>)> = inputs.values.iter().filter(|(name, values)| !values.is_empty() && !inputs.hosted.contains(name.as_str())).map(|(name, values)| {
        let mut values: Vec<f64> = values.iter().copied().chain(pressed(name)).collect();
        values.sort_by(f64::total_cmp);
        values.dedup();
        (name.as_str(), values)
    }).collect();
    let mut steps: Vec<(&str, &[f64])> = held.iter().map(|(name, values)| (*name, values.as_slice())).collect();
    steps.sort_unstable_by_key(|(name, _)| *name);
    steps.extend(free(program, inputs, host).into_iter().map(|name| (name, &EITHER[..])));
    steps.extend(checked.iter().map(|name| (name.as_str(), named.as_slice())));
    let product = steps.iter().try_fold(1usize, |all, (_, values)| all.checked_mul(values.len()));
    let mut random = Random(0x2545_f491_4f6c_dd1d);
    let count = product.map_or(at_most, |p| p.min(at_most));
    (0..count)
        .map(|n| {
            let mut left = n;
            steps
                .iter()
                .map(|(name, values)| {
                    let pick = match product.is_some_and(|p| p <= at_most) {
                        true => {
                            let pick = left % values.len();
                            left /= values.len();
                            pick
                        }
                        false => random.below(values.len()),
                    };
                    (name.to_string(), values[pick])
                })
                .collect()
        })
        .collect()
}

/// What each draw of `source` under `framework` binds by one of a symbolic run and a concrete run and not by the other, at
/// up to `at_most` states. Where either gave a value up the symbolic run may say more, never less.
pub fn disagreements(framework: &Framework, source: &str, at_most: usize) -> Vec<String> {
    let program = Program::read(source);
    let inputs = inputs(&kinds(framework, &[&program]), &Scene::at_rest(framework));
    let host = Scene::drawing(framework, &program);
    let symbolic = conditions(&program, &host, &inputs);
    let index = &program.index;
    let lines_of = |found: &BTreeSet<usize>| -> Vec<usize> { index.lines.iter().enumerate().filter(|(_, id)| found.contains(&(**id as usize))).map(|(line, _)| line).collect() };
    let mut drawing = BTreeSet::new();
    program.sections.iter().for_each(|section| ids(&section.body, true, &mut drawing));
    let lines = lines_of(&drawing);
    let entries: Vec<(&str, Vec<usize>)> = program
        .overrides()
        .map(|(_, section)| {
            let mut own = BTreeSet::new();
            ids(&section.body, false, &mut own);
            (section.name.as_str(), lines_of(&own))
        })
        .collect();
    let mut out = Vec::new();
    let free = free(&program, &inputs, &host);
    let mut fractional: Vec<(&String, &Vec<f64>)> = inputs.values.iter().filter(|(_, values)| values.iter().any(|v| v.fract() != 0.0)).collect();
    fractional.sort_unstable_by_key(|(name, _)| *name);
    let told = symbolic.given_up().is_empty() && index.atoms.iter().all(|atom| host.atom(atom).is_some()) && program.overrides().all(|(_, section)| host.drawn(&section.name, section.shows).is_some());
    for state in states(&program, &inputs, &host, at_most) {
        let plain = settle_drawn(&program, &host, &state);
        let exact = told && plain.steady;
        let played = |world: &dyn Host| {
            let bare: BTreeMap<String, f64> = state.iter().filter(|(name, _)| !free.contains(&name.as_str())).map(|(name, value)| (name.clone(), *value)).collect();
            let mut all = vec![settle_drawn(&program, world, &bare)];
            let mut each = vec![state.clone()];
            for (name, values) in &fractional {
                each = each.iter().flat_map(|s| values.iter().map(|v| s.iter().map(|(n, x)| (n.clone(), if n == *name { *v } else { *x })).collect())).take(16).collect();
            }
            all.extend(each.iter().map(|s| settle_drawn(&program, world, s)));
            all
        };
        let unpinned = std::cell::OnceCell::new();
        let at: BTreeMap<String, i64> = state.iter().map(|(name, value)| (name.to_ascii_lowercase(), *value as i64)).collect();
        let holding = |when: &xxmi_logic::Diagram<bool>, untold: bool| {
            when.paths().iter().any(|(steps, leaf)| **leaf && steps.iter().all(|(var, from, to)| at.get(*var).map_or(untold, |v| from <= v && v < to)))
        };
        let worlds: Vec<(World, Settled)> = (0..WORLDS).map(|seed| World { host: &host, seed }).map(|world| (world, settle_drawn(&program, &world, &state))).collect();
        let runs_of = |entry: &str, line: usize| -> Vec<Run> { symbolic.runs(symbolic.entry(entry), line).into_iter().filter(|run| holding(&run.when, true)).collect() };
        for (entry, own) in &entries {
            for &line in &lines {
                let runs = runs_of(entry, line);
                let held: Vec<_> = runs.iter().map(|run| at_state(&symbolic, run, &state, index)).collect();
                // A slot no table of its own holds reads every identity as unnamed.
                let unnamed = || {
                    let tabled: BTreeSet<String> = runs.iter().flat_map(|run| run.swaps.iter().map(|&(slot, _)| identity(&index.bindings[slot as usize]))).collect();
                    let read: BTreeMap<String, f64> = state.iter().map(|(name, &value)| (name.clone(), if xxmi_program::is_identity(name) && !tabled.contains(name) { 0.0 } else { value })).collect();
                    (!program.checks.is_empty() && read != state).then_some(read)
                };
                // Which of two sheets the game's own state leaves a slot, the symbolic run answers by the way that wrote it.
                let open: BTreeSet<&str> = plain.drawn(entry, line).into_iter().flatten().filter(|(_, bound)| *bound == Bound::Unknown).map(|(slot, _)| slot).collect();
                let mut check = |settled: &Settled, world: &dyn Host, exact: bool| {
                    let mut ran = untold(settled.drawn(entry, line), &open);
                    let mut said = against(&ran, &held, exact, index);
                    let reread;
                    if let Some(read) = (!said.is_empty()).then(unnamed).flatten() {
                        reread = settle_drawn(&program, world, &read);
                        ran = untold(reread.drawn(entry, line), &open);
                        said = against(&ran, &held, exact, index);
                    }
                    if exact && !said.is_empty() {
                        ran.extend(unpinned.get_or_init(|| played(world)).iter().flat_map(|s| s.drawn(entry, line)));
                        said = against(&ran, &held, exact, index);
                    }
                    out.extend(said.into_iter().map(|said| format!("{entry} line {line} at {state:?}: {said}")));
                };
                if exact && own.iter().any(|&line| plain.ran(entry, line)) {
                    check(&plain, &host, runs.iter().all(|run| holding(&run.when, false)));
                }
                for (world, settled) in &worlds {
                    if settled.draws().contains(&(entry.to_ascii_lowercase().as_str(), line, true)) {
                        check(settled, world, false);
                    }
                }
            }
        }
    }
    out
}

type Ways<'a> = Vec<Vec<(&'a str, Bound)>>;

fn untold<'a>(mut ways: Ways<'a>, open: &BTreeSet<&str>) -> Ways<'a> {
    ways.iter_mut().flatten().filter(|(slot, _)| open.contains(slot)).for_each(|(_, bound)| *bound = Bound::Unknown);
    ways
}

const WORLDS: u64 = 3;

#[derive(Clone, Copy)]
struct World<'h> {
    host: &'h dyn Host,
    seed: u64,
}

impl World<'_> {
    fn told(&self, name: &str) -> u64 {
        name.bytes().fold(self.seed + 1, |all, byte| (all ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)) >> 7
    }
}

impl Host for World<'_> {
    fn framework(&self) -> &Framework {
        self.host.framework()
    }

    fn variable(&self, name: &str) -> Option<f64> {
        self.host.variable(name)
    }

    fn atom(&self, name: &str) -> Option<f64> {
        self.host.atom(name).or_else(|| Some((self.told(name) % 4) as f64))
    }

    fn drawn(&self, section: &str, shows: bool) -> Option<bool> {
        self.host.drawn(section, shows).or_else(|| self.told(section).is_multiple_of(2).then_some(false))
    }

    fn raises_first(&self) -> bool {
        self.host.raises_first()
    }

    fn writes(&self, name: &str) -> Option<Writes> {
        self.host.writes(name)
    }

    fn weighs(&self, section: &str, name: &str) -> Option<u32> {
        self.host.weighs(section, name)
    }
}

fn at_state<'a>(symbolic: &'a Conditions, run: &Run<'a>, state: &BTreeMap<String, f64>, index: &Index) -> Vec<(u32, Binding<'a>)> {
    let held = |slot: u32, held: Binding<'a>| {
        let Some(swap) = run.swaps.iter().find(|(at, _)| *at == slot).and_then(|&(_, table)| symbolic.swap(table)) else { return held };
        let named = state.get(&identity(&index.bindings[slot as usize])).map_or(0, |&at| at as usize);
        named.checked_sub(1).and_then(|at| swap.named.get(at)).map_or(swap.otherwise, |&(_, held)| held)
    };
    run.bound.iter().map(|&(slot, bound)| (slot, held(slot, bound))).collect()
}

fn against(ran: &[Vec<(&str, Bound)>], held: &[Vec<(u32, Binding)>], exact: bool, index: &Index) -> Vec<String> {
    if ran.is_empty() && !exact {
        return Vec::new();
    }
    if ran.is_empty() != held.is_empty() {
        return vec![format!("concretely {} ways, symbolically {}", ran.len(), held.len())];
    }
    let drawn = |slot: &str| matches!(xxmi_syntax::slot(slot), Some((Register::Texture(Stage::Pixel) | Register::Vertex | Register::Index, _)));
    let mut out = Vec::new();
    for run in held {
        for (slot, binding) in run {
            let Binding::Resource(name) = binding else { continue };
            let slot = index.bindings[*slot as usize].as_str();
            if !drawn(slot) || !exact {
                continue;
            }
            let bound = |b: &Bound| *b == Bound::Unknown || matches!(b, Bound::Resource(r) if index.bindings[*r as usize] == *name);
            if !ran.iter().any(|way| way.iter().any(|(s, b)| *s == slot && bound(b))) {
                out.push(format!("{slot} = {name} symbolically, not concretely"));
            }
        }
    }
    for (slot, bound) in ran.iter().flatten() {
        let Bound::Resource(r) = bound else { continue };
        let name = index.bindings[*r as usize].as_str();
        let said = |b: &Binding| *b == Binding::Unknown || *b == Binding::Resource(name);
        if drawn(slot) && !held.iter().any(|run| run.iter().any(|(s, b)| index.bindings[*s as usize] == *slot && said(b))) {
            out.push(format!("{slot} = {name} concretely, not symbolically"));
        }
    }
    out
}

#[cfg(test)]
mod beside_tests;
#[cfg(test)]
mod random_tests;
#[cfg(test)]
mod tests;
