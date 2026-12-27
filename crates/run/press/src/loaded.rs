// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeMap, BTreeSet};

use key_chord::{named, Key};
use xxmi_eval::Taken;
use xxmi_program::ToggleKind;
use xxmi_cycle::{step, Stepping};

use super::{fired, fires, order, Fit, Ini};

/// The state the loader holds between presses: each ini's own copy of the mod's variables by lowercased name, spelt as
/// their classes, one namespaced variable the same in every copy, where each key section stands, and what a toggle puts back on its next press, both by ini and
/// section.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Loaded {
    pub values: Vec<BTreeMap<String, f64>>,
    pub at: BTreeMap<(usize, String), usize>,
    pub kept: BTreeMap<(usize, String), Vec<(String, f64)>>,
    /// How many key sections the last press stepped each variable it wrote with.
    pub stepped: BTreeMap<String, usize>,
    moved: Vec<BTreeSet<String>>,
}

impl Loaded {
    /// The mod before any press: each variable its keys name, and each `taken` says their run lists write or read to
    /// write, at the value its inis declare, a pulse where `[Present]` puts it back.
    pub fn declared(inis: &[Ini], taken: &[&BTreeMap<String, Vec<Taken>>]) -> Self {
        let mut moved = Vec::new();
        let mut own: Vec<BTreeMap<String, f64>> = Vec::new();
        let programs: Vec<_> = inis.iter().map(|ini| ini.program).collect();
        let across = xxmi_program::declared(&programs);
        for (ini, taken) in inis.iter().zip(taken) {
            let listed = || ini.program.keys().iter().flat_map(|k| ini.program.key_lists(k));
            let pieces = || taken.values().flatten().flat_map(|t| &t.groups).flatten();
            let written: BTreeSet<String> = pieces().flat_map(|(_, sets)| sets).map(|(name, _)| name.to_ascii_lowercase()).collect();
            let read = pieces().flat_map(|(when, _)| when.meaning().support()).map(str::to_ascii_lowercase);
            let ran: BTreeSet<String> = read.chain(written.iter().cloned()).collect();
            let declared = |name: &str| ini.program.declared(name).or_else(|| across.get(name).copied());
            let mut mine: BTreeMap<String, f64> = ran.into_iter().filter_map(|name| declared(&name).map(|at| (name, at))).collect();
            let pulses = ini.program.pulses();
            let put_back = |name: &str| pulses.iter().find(|(slot, _)| ini.program.index.names[*slot].eq_ignore_ascii_case(name)).map(|(_, at)| *at);
            mine.extend(listed().map(|(name, values)| (name.to_ascii_lowercase(), put_back(name).or_else(|| declared(&name.to_ascii_lowercase())).unwrap_or(values[0]))));
            moved.push(listed().map(|(name, _)| name.to_ascii_lowercase()).chain(written).collect());
            own.push(mine);
        }
        let every: BTreeMap<String, f64> = own.iter().flatten().map(|(k, v)| (k.clone(), *v)).collect();
        let values = own.into_iter().map(|own| every.iter().map(|(k, v)| (k.clone(), *v)).chain(own).collect()).collect();
        Self { values, moved, ..Self::default() }
    }

    /// Each variable, as the copy of the first ini whose keys move it holds it, and the declared value elsewhere.
    pub fn held(&self) -> BTreeMap<String, f64> {
        let mut out = self.values.first().cloned().unwrap_or_default();
        for (moved, values) in self.moved.iter().zip(&self.values).rev() {
            out.extend(moved.iter().filter_map(|name| Some((name.clone(), *values.get(name)?))));
        }
        out
    }
}

/// `chord` pressed on the inis' sections it fires, in registration order, each
/// from what the ones before wrote; `taken` holds each section's positions, `open` the guard variables that may be any.
pub fn pressed(inis: &[Ini], taken: &[&BTreeMap<String, Vec<Taken>>], chord: Key, now: &mut Loaded, open: &dyn Fn(&str) -> bool) {
    now.stepped.clear();
    let keys: Vec<(usize, &xxmi_program::Key)> = order(inis).into_iter().map(|(i, k)| (i, &inis[i].program.keys()[k])).collect();
    for (i, key) in keys {
        let Some(back) = firing(key, chord, key.kind == ToggleKind::Hold) else { continue };
        let forward = !back;
        let lists = inis[i].program.key_lists(key);
        let n = lists.iter().map(|(_, values)| values.len()).max().unwrap_or(0);
        let positions = taken[i].get(&key.section).map_or(&[][..], Vec::as_slice);
        let place = (i, key.section.clone());
        let mine = &now.values[i];
        let value = |list: &[f64], p: usize| list[p.min(list.len() - 1)];
        let stands = |p: usize| lists.iter().all(|(name, list)| mine.get(&name.to_ascii_lowercase()) == Some(&value(list, p)));
        let cycle = Stepping { positions: n.max(1), smart: key.smart, wrap: key.wrap };
        let to = match key.kind {
            ToggleKind::Cycle => step(cycle, now.at.get(&place).copied(), stands, !forward).to,
            _ => Some(0),
        };
        let Some(to) = to else { continue };
        let ints: BTreeMap<String, i32> = mine.iter().map(|(name, v)| (name.clone(), *v as i32)).collect();
        let at = positions.get(to);
        if at.is_some_and(|t| !guarded(&t.guard, mine, open)) {
            if key.kind == ToggleKind::Cycle {
                now.at.insert(place, to);
            }
            continue;
        }
        let writes: Vec<(String, f64)> = match (key.kind, now.kept.remove(&place)) {
            (ToggleKind::Toggle, Some(back)) => back,
            _ => {
                let pieces = at.into_iter().flat_map(|t| &t.groups).filter_map(|group| group.iter().find(|(when, _)| when.holds(&ints)));
                lists.iter().map(|(name, list)| (name.to_string(), value(list, to))).chain(pieces.flat_map(|(_, sets)| sets.iter().cloned())).collect()
            }
        };
        if key.kind == ToggleKind::Toggle && now.at.get(&place) != Some(&0) {
            now.kept.insert(place.clone(), writes.iter().map(|(name, _)| (name.clone(), mine.get(&name.to_ascii_lowercase()).copied().unwrap_or(0.0))).collect());
        }
        let toggled_back = key.kind == ToggleKind::Toggle && now.at.get(&place) == Some(&0);
        for (name, v) in writes {
            let name = name.to_ascii_lowercase();
            *now.stepped.entry(name.clone()).or_default() += 1;
            match name.starts_with('\\') {
                true => now.values.iter_mut().for_each(|copy| _ = copy.insert(name.clone(), v)),
                false => _ = now.values[i].insert(name, v),
            }
        }
        match toggled_back {
            true => now.at.remove(&place),
            false => now.at.insert(place, to),
        };
    }
}

fn guarded(guard: &xxmi_logic::Condition, mine: &BTreeMap<String, f64>, open: &dyn Fn(&str) -> bool) -> bool {
    let known = guard.meaning().support().into_iter().filter(|v| !open(v)).filter_map(|v| mine.get(v).map(|n| (v.to_string(), *n as i32))).collect::<Vec<_>>();
    !known.iter().fold(guard.meaning().clone(), |d, (v, n)| d.fixed(v, *n)).is_never()
}

#[cfg(test)]
mod tests;

/// The `[Key*]` sections of `program` a click of the left mouse button fires forward, by their place among its keys: a
/// held one too, as a click holds the button down.
pub fn clicked(program: &xxmi_program::Program) -> Vec<usize> {
    let click = Key::bare(named("LBUTTON").expect("the loader names the left mouse button"));
    program.keys().iter().enumerate().filter(|(_, key)| firing(key, click, false) == Some(false)).map(|(at, _)| at).collect()
}

fn firing(key: &xxmi_program::Key, chord: Key, held: bool) -> Option<bool> {
    let fits = |specs: &[String]| specs.iter().any(|spec| fires(spec, chord));
    fired(Fit { forward: fits(&key.keys), back: fits(&key.back), held })
}
