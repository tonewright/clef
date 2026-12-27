// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use fx_hash::FxMap;
use xxmi_program::{Key, ToggleKind};
use xxmi_cycle::{entry_at, step};

use super::*;

type Kept = Vec<(usize, Option<Value>)>;
type Held = Vec<(usize, usize, Kept)>;

#[derive(Default)]
struct Keys {
    at: FxMap<(usize, usize), usize>,
    kept: FxMap<(usize, usize), Kept>,
}

pub(crate) fn clicked<'a>(wiring: (&'a Wired, &[&'a Column]), places: &[Vec<&'a Column>], programs: &'a [&'a Program], hosts: &[&dyn Host], pinned: &BTreeMap<String, f64>, pressed: &[Vec<usize>]) -> Option<[Vec<Values>; 2]> {
    let mut machine = start(wiring, programs, hosts, &vec![pinned; programs.len()]);
    let sections = xxmi_host::order(programs, hosts, false);
    let present = present(programs, &sections);
    if machine.rest(&sections, present).is_err() {
        return None;
    }
    let mut keys = Keys::default();
    let mut before = machine.values.clone();
    for place in places {
        before.clone_from(&machine.values);
        machine.atoms = atoms_of(place, programs.len());
        machine.frame(&sections, present);
        let held = machine.press(pressed, &mut keys);
        machine.frame(&sections, present);
        machine.release(held);
    }
    let named = |values: &[Option<Value>]| (0..programs.len()).map(|p| if machine.together { machine.map[p].iter().map(|&gid| values[gid]).collect() } else { values.to_vec() }).collect();
    Some([named(&before), named(&machine.values)])
}

impl Machine<'_> {
    fn press(&mut self, pressed: &[Vec<usize>], keys: &mut Keys) -> Held {
        let mut held = Vec::new();
        self.pressing = true;
        for (p, sections) in pressed.iter().enumerate() {
            for &k in sections {
                (self.home, self.at, self.set) = (p, p, 0);
                let program = self.programs[p];
                if let Some(back) = self.fire(&program.keys()[k], (p, k), keys) {
                    held.push((p, k, back));
                }
            }
        }
        self.pressing = false;
        held
    }

    fn fire(&mut self, key: &Key, place: (usize, usize), keys: &mut Keys) -> Option<Vec<(usize, Option<Value>)>> {
        let at = match key.kind {
            ToggleKind::Cycle => {
                let to = step(key.stepping(), keys.at.get(&place).copied(), |at| self.stands(key, at), false).to?;
                keys.at.insert(place, to);
                to
            }
            _ => 0,
        };
        if entry_at(&key.conditions, at).flatten().is_some_and(|condition| self.eval(condition).truth() != Some(true)) {
            return None;
        }
        if let Some(back) = keys.kept.remove(&place).filter(|_| key.kind == ToggleKind::Toggle) {
            back.into_iter().for_each(|(gid, value)| self.put(gid, value));
            return None;
        }
        let run = self.elsewhere[place.0].key(place.0, (place.1, key), at);
        self.listed(run, Phase::Pre);
        let mut back = Vec::new();
        for (slot, values) in &key.lists {
            let Some(value) = entry_at(values, at) else { continue };
            let gid = self.gid(*slot);
            back.push((gid, self.values[gid]));
            self.held[gid] = false;
            self.put(gid, Some(Value::Num(value)));
        }
        if key.kind == ToggleKind::Hold {
            return Some(back);
        }
        if key.kind == ToggleKind::Toggle {
            keys.kept.insert(place, back);
        }
        self.listed(run, Phase::Post);
        None
    }

    fn listed(&mut self, run: Option<(usize, usize)>, phase: Phase) {
        let Some((q, to)) = run else { return };
        let home = std::mem::replace(&mut self.at, q);
        self.part(to, phase, 0);
        self.at = home;
    }

    fn release(&mut self, held: Held) {
        for (p, k, back) in held.into_iter().rev() {
            (self.home, self.at, self.set) = (p, p, 0);
            back.into_iter().rev().for_each(|(gid, value)| self.put(gid, value));
            self.listed(self.elsewhere[p].key(p, (k, &self.programs[p].keys()[k]), 0), Phase::Post);
        }
    }

    fn stands(&self, key: &Key, at: usize) -> bool {
        key.lists.iter().all(|(slot, values)| entry_at(values, at).map(Value::Num) == self.values[self.gid(*slot)])
    }
}

#[cfg(test)]
mod tests;
