// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The weight a key sends a shape key, the mesh scale or a key of the mod's own pass at each of its values.

use std::collections::BTreeMap;

use xxmi_framework_table::Framework;
use xxmi_program::Program;
use xxmi_host::Scene;
use xxmi_kinds::{Drive, Kind, Variable, Weight};

use super::settle;

type Following = (usize, Vec<usize>);

/// Values past which a key's weights are not worked out: each is two runs of the program.
const WEIGHED: usize = 16;

/// Runs past which the keys a shape key follows are not weighed together: one for each set of their values.
const TOGETHER: usize = 256;

/// Each key's [`Variable::weights`]: for a shape key or the mesh scale a computed variable sends, or a key of the mod's
/// own pass any variable sends, that variable's value at rest with the key pinned
/// at each of its values, where they differ and every one is a number; a value the mod's menu moves and does not save
/// weighs only the keys of its own pass. Keys a shape key follows together each weigh it with the others at rest or
/// where it is lowest, whichever makes the highest of their weights send what the most sets of their values send,
/// first of those where one key moves from rest.
pub fn weights(framework: &Framework, programs: &[&Program], variables: &mut [Variable]) {
    let sources: Vec<(usize, Drive)> = (0..variables.len())
        .filter(|&at| variables[at].kind == Kind::Derived || variables[at].drives.iter().any(|d| matches!(d, Drive::OwnKey(_))))
        .flat_map(|at| variables[at].drives.iter().filter(|d| !matches!(d, Drive::Shader)).map(move |&d| (at, d)))
        .collect();
    if sources.is_empty() {
        return;
    }
    let wanted: Vec<usize> = (0..variables.len()).filter(|&at| weighed(&variables[at], &[Kind::Key, Kind::Menu])).collect();
    let every: Vec<usize> = (0..sources.len()).collect();
    let own: Vec<usize> = every.iter().copied().filter(|&s| matches!(sources[s].1, Drive::OwnKey(_))).collect();
    for at in wanted {
        let key = &variables[at];
        let from = if saved(key) { &every } else { &own };
        let mut sent: Vec<Vec<(f64, f64)>> = vec![Vec::new(); sources.len()];
        for program in programs.iter().filter(|p| p.index.slots.contains_key(&key.name)) {
            let mut here: Vec<usize> = from
                .iter()
                .copied()
                .filter(|&s| program.index.slots.get(&variables[sources[s].0].name).is_some_and(|&slot| program.zero[slot]))
                .filter(|&s| sent[s].is_empty())
                .collect();
            if here.is_empty() {
                continue;
            }
            for &value in &key.values {
                let pinned = BTreeMap::from([(key.name.clone(), value)]);
                let settled = settle(program, &Scene::drawing(framework, program), &pinned);
                here.retain(|&s| {
                    let weight = settled.rests_at(&variables[sources[s].0].name);
                    match weight {
                        Some(weight) => sent[s].push((value, weight)),
                        None => sent[s].clear(),
                    }
                    weight.is_some()
                });
                if here.is_empty() {
                    break;
                }
            }
        }
        let found: Vec<Weight> = sources
            .iter()
            .zip(sent)
            .filter(|(_, at)| at.len() == key.values.len() && varies(at.iter().map(|&(_, w)| w)))
            .map(|(&(_, drive), at)| Weight { drive, at })
            .collect();
        variables[at].weights = found;
    }
    let mut shared: BTreeMap<Following, Vec<(usize, Drive)>> = BTreeMap::new();
    for &(source, drive) in sources.iter().filter(|&&(_, d)| matches!(d, Drive::ShapeKey(_) | Drive::OwnKey(_)) && sources.iter().filter(|s| s.1 == d).count() == 1) {
        let mut keys: Vec<usize> = variables[source]
            .follows
            .iter()
            .filter_map(|k| variables.iter().position(|v| &v.name == k))
            .filter(|&k| weighed(&variables[k], &[Kind::Key, Kind::Menu]) && saved(&variables[k]))
            .collect();
        keys.sort_unstable();
        let name = &variables[source].name;
        let names_in = |p: &Program| p.index.slots.get(name).is_some_and(|&slot| p.zero[slot]) && keys.iter().all(|&k| p.index.slots.contains_key(&variables[k].name));
        if let Some(program) = programs.iter().position(|p| names_in(p)).filter(|_| keys.len() >= 2) {
            shared.entry((program, keys)).or_default().push((source, drive));
        }
    }
    for ((program, keys), sources) in shared {
        together(framework, programs[program], variables, &keys, &sources);
    }
}

fn weighed(v: &Variable, kinds: &[Kind]) -> bool {
    kinds.contains(&v.kind) && v.drives.is_empty() && (2..=WEIGHED).contains(&v.values.len())
}

fn saved(v: &Variable) -> bool {
    v.kind == Kind::Key || v.persist
}

fn varies(mut weights: impl Iterator<Item = f64>) -> bool {
    let first = weights.next();
    weights.any(|w| Some(w) != first)
}

fn together(framework: &Framework, program: &Program, variables: &mut [Variable], keys: &[usize], sources: &[(usize, Drive)]) {
    let values: Vec<Vec<f64>> = keys.iter().map(|&k| variables[k].values.clone()).collect();
    let Some(sets) = values.iter().try_fold(1usize, |n, v| n.checked_mul(v.len())).filter(|&n| n <= TOGETHER) else { return };
    let at = |set: usize| -> Vec<usize> {
        let mut rest = set;
        values.iter().map(|v| { let i = rest % v.len(); rest /= v.len(); i }).collect()
    };
    let set_of = |picks: &[usize]| picks.iter().zip(&values).rev().fold(0, |n, (&i, v)| n * v.len() + i);
    let rest = set_of(&keys.iter().zip(&values).map(|(&k, v)| v.iter().position(|&x| x == variables[k].default).unwrap_or(0)).collect::<Vec<_>>());
    let scene = Scene::drawing(framework, program);
    let mut sent: Vec<Vec<Option<f64>>> = vec![Vec::with_capacity(sets); sources.len()];
    for set in 0..sets {
        let pinned: BTreeMap<String, f64> = at(set).iter().enumerate().map(|(k, &i)| (variables[keys[k]].name.clone(), values[k][i])).collect();
        let settled = settle(program, &scene, &pinned);
        for (s, &(source, _)) in sources.iter().enumerate() {
            sent[s].push(settled.rests_at(&variables[source].name));
        }
    }
    for (sent, &(_, drive)) in sent.into_iter().zip(sources) {
        let Some(sent) = sent.into_iter().collect::<Option<Vec<f64>>>() else { continue };
        let lowest = sent.iter().copied().fold(f64::INFINITY, f64::min);
        let from_floor = |floor: usize| -> Vec<Vec<f64>> {
            let base = at(floor);
            (0..keys.len())
                .map(|k| (0..values[k].len()).map(|i| { let mut picks = base.clone(); picks[k] = i; sent[set_of(&picks)] }).collect())
                .collect()
        };
        let highest = |each: &[Vec<f64>], set: usize| at(set).iter().enumerate().map(|(k, &i)| each[k][i]).fold(f64::NEG_INFINITY, f64::max);
        let near = |s: usize| at(s).iter().zip(at(rest)).filter(|(a, b)| **a != *b).count() <= 1;
        let wrong = |each: &Vec<Vec<f64>>| {
            let wrong: Vec<usize> = (0..sets).filter(|&s| highest(each, s) != sent[s]).collect();
            (wrong.iter().filter(|&&s| near(s)).count(), wrong.len())
        };
        let floors = (0..sets).filter(|&s| sent[s] == lowest && s != rest).map(from_floor).filter(|each| highest(each, rest) == sent[rest]);
        let Some(each) = std::iter::once(from_floor(rest)).chain(floors).min_by_key(wrong) else { continue };
        for (&k, weights) in keys.iter().zip(each) {
            let key = &mut variables[k];
            key.weights.retain(|w| w.drive != drive);
            if varies(weights.iter().copied()) {
                key.weights.push(Weight { drive, at: key.values.iter().copied().zip(weights).collect() });
            }
        }
    }
}
