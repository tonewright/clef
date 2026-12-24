// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeMap, BTreeSet};

use xxmi_eval::{conditions, identity, Binding, Conditions, Framework, Host, Index, Inputs, Program, Run, Scene, Stmt};
use xxmi_kinds::{inputs, kinds};
use xxmi_syntax::{Register, Stage};

use super::{settle_drawn, Bound};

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
                Stmt::Bind { to, from: xxmi_eval::Source::Binding(from), .. } => copies.push((*to, *from)),
                _ => {}
            }
        }
    }
    let (mut targets, mut copies) = (BTreeSet::new(), Vec::new());
    program.sections.iter().for_each(|section| walk(&section.body, &mut targets, &mut copies));
    while let Some(from) = copies.iter().find(|(to, from)| targets.contains(to) && !targets.contains(from)).map(|&(_, from)| from) {
        targets.insert(from);
    }
    targets.into_iter().filter(|&at| program.index.bindings.get(at as usize).is_some_and(|name| xxmi_eval::reset_on_entry(name))).collect()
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

fn states(program: &Program, inputs: &Inputs, host: &dyn Host, at_most: usize) -> Vec<BTreeMap<String, f64>> {
    let named: Vec<f64> = (0..=program.checks.named().len()).map(|identity| identity as f64).collect();
    let checked: Vec<String> = match program.checks.is_empty() {
        true => Vec::new(),
        false => checked_slots(program).into_iter().map(|at| xxmi_eval::identity(&program.index.bindings[at as usize])).collect(),
    };
    let mut steps: Vec<(&str, &[f64])> = inputs.values.iter().filter(|(name, values)| !values.is_empty() && !inputs.hosted.contains(name.as_str())).map(|(name, values)| (name.as_str(), values.as_slice())).collect();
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

/// What a symbolic run of `source` under `framework` says each draw binds and a concrete run does not, at up to `at_most` states.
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
    for state in states(&program, &inputs, &host, at_most) {
        let concrete = settle_drawn(&program, &host, &state);
        let untold = || {
            let bare: BTreeMap<String, f64> = state.iter().filter(|(name, _)| !free.contains(&name.as_str())).map(|(name, value)| (name.clone(), *value)).collect();
            let mut all = vec![settle_drawn(&program, &host, &bare)];
            let mut each = vec![state.clone()];
            for (name, values) in &fractional {
                each = each.iter().flat_map(|s| values.iter().map(|v| s.iter().map(|(n, x)| (n.clone(), if n == *name { *v } else { *x })).collect())).take(16).collect();
            }
            all.extend(each.iter().map(|s| settle_drawn(&program, &host, s)));
            all
        };
        let unpinned = std::cell::OnceCell::new();
        let at: BTreeMap<String, i64> = state.iter().map(|(name, value)| (name.to_ascii_lowercase(), *value as i64)).collect();
        let possible = |when: &xxmi_logic::Diagram<bool>| {
            when.paths().iter().any(|(steps, leaf)| **leaf && steps.iter().all(|(var, from, to)| at.get(*var).is_none_or(|v| from <= v && v < to)))
        };
        for (entry, own) in &entries {
            if !own.iter().any(|&line| concrete.ran(entry, line)) {
                continue;
            }
            for &line in &lines {
                let reread;
                let mut ran = concrete.drawn(entry, line);
                let runs: Vec<Run> = symbolic.runs(symbolic.entry(entry), line).into_iter().filter(|run| possible(&run.when)).collect();
                let held: Vec<_> = runs.iter().map(|run| at_state(&symbolic, run, &state, index)).collect();
                let mut said = against(&ran, &held, index);
                // A slot no table of its own holds reads every identity as unnamed.
                if !said.is_empty() && !program.checks.is_empty() {
                    let tabled: BTreeSet<String> = runs.iter().flat_map(|run| run.swaps.iter().map(|&(slot, _)| identity(&index.bindings[slot as usize]))).collect();
                    let read: BTreeMap<String, f64> = state.iter().map(|(name, &value)| (name.clone(), if xxmi_eval::is_identity(name) && !tabled.contains(name) { 0.0 } else { value })).collect();
                    if read != state {
                        reread = settle_drawn(&program, &host, &read);
                        ran = reread.drawn(entry, line);
                        said = against(&ran, &held, index);
                    }
                }
                if !said.is_empty() {
                    ran.extend(unpinned.get_or_init(untold).iter().flat_map(|s| s.drawn(entry, line)));
                    said = against(&ran, &held, index);
                }
                out.extend(said.into_iter().map(|said| format!("{entry} line {line} at {state:?}: {said}")));
            }
        }
    }
    out
}

fn at_state<'a>(symbolic: &'a Conditions, run: &Run<'a>, state: &BTreeMap<String, f64>, index: &Index) -> Vec<(u32, Binding<'a>)> {
    let held = |slot: u32, held: Binding<'a>| {
        let Some(swap) = run.swaps.iter().find(|(at, _)| *at == slot).and_then(|&(_, table)| symbolic.swap(table)) else { return held };
        let named = state.get(&identity(&index.bindings[slot as usize])).map_or(0, |&at| at as usize);
        named.checked_sub(1).and_then(|at| swap.named.get(at)).map_or(swap.otherwise, |&(_, held)| held)
    };
    run.bound.iter().map(|&(slot, bound)| (slot, held(slot, bound))).collect()
}

fn against(ran: &[Vec<(&str, Bound)>], held: &[Vec<(u32, Binding)>], index: &Index) -> Vec<String> {
    if ran.is_empty() != held.is_empty() {
        return vec![format!("concretely {} ways, symbolically {}", ran.len(), held.len())];
    }
    let drawn = |slot: &str| matches!(xxmi_syntax::slot(slot), Some((Register::Texture(Stage::Pixel) | Register::Vertex | Register::Index, _)));
    let mut out = Vec::new();
    for run in held {
        for (slot, binding) in run {
            let Binding::Resource(name) = binding else { continue };
            let slot = index.bindings[*slot as usize].as_str();
            if !drawn(slot) {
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
mod tests;
