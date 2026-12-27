// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeMap, BTreeSet};

use fx_hash::{FxMap, FxSet};
use xxmi_cycle::{entry_at, step};
use xxmi_program::{Key, ToggleKind};

use super::*;
use crate::Fired;

type Place = (usize, usize);
type Lands = BTreeMap<usize, Option<Value>>;

#[derive(Debug, Default, Clone)]
pub(crate) struct Keys {
    at: FxMap<Place, usize>,
    lost: FxSet<Place>,
    kept: FxMap<Place, Vec<(usize, Option<Value>)>>,
    saved: FxMap<usize, (Option<Value>, usize)>,
}

pub(crate) struct Guarding<'a> {
    pub(crate) held: &'a BTreeSet<usize>,
    pub(crate) blank: &'a [Column],
}

#[derive(Default)]
struct Due {
    lands: Lands,
    after: Vec<(Place, Option<(usize, usize)>)>,
}

type Wrote = BTreeSet<(usize, Place)>;

pub(crate) fn clicked<'a>((wired, away): (&'a Wired, &'a [Column]), places: &'a [Vec<Column>], (programs, hosts): (&'a [&'a Program], &[&dyn Host]), pinned: &BTreeMap<String, f64>, fired: &[Fired]) -> Option<[Values; 2]> {
    let mut machine = start((wired, &away.iter().collect::<Vec<_>>()), programs, hosts, &vec![pinned; programs.len()]);
    let sections = xxmi_host::order(programs, hosts, false);
    let present = present(programs, &sections);
    machine.rest(&sections, present).ok()?;
    let mut keys = Keys::default();
    let mut before = machine.values.clone();
    for place in places {
        before.clone_from(&machine.values);
        machine.atoms = atoms_of(&place.iter().collect::<Vec<_>>(), programs.len());
        machine.frame(&sections, present);
        let held = machine.press(fired, &mut keys, None);
        machine.frame(&sections, present);
        machine.release(held, &mut keys);
    }
    Some([before, machine.values])
}

pub(crate) fn rested((wired, columns): (&Wired, &[Column]), (programs, hosts): (&[&Program], &[&dyn Host]), sections: &[(usize, usize, bool)]) -> (Values, Values) {
    let mut machine = start((wired, &columns.iter().collect::<Vec<_>>()), programs, hosts, &vec![&BTreeMap::new(); programs.len()]);
    machine.calm(sections, present(programs, sections));
    (machine.values, machine.bound)
}

pub(crate) fn pressed((wired, columns): (&Wired, &[Column]), (programs, fallback): (&[&Program], &[Value]), sections: &[(usize, usize, bool)], ((values, bound), keys): ((&mut Values, &mut Values), &mut Keys), (fired, guarding): (&[Fired], &Guarding)) -> Wrote {
    let mut machine = still((wired, &columns.iter().collect::<Vec<_>>()), programs, fallback.to_vec());
    machine.values.clone_from(values);
    machine.bound.clone_from(bound);
    let present = present(programs, sections);
    let held = machine.press(fired, keys, Some(guarding));
    machine.frame(sections, present);
    machine.release(held, keys);
    machine.calm(sections, present);
    (*values, *bound) = (machine.values, machine.bound);
    machine.wrote
}

impl Machine<'_> {
    fn calm(&mut self, sections: &[(usize, usize, bool)], present: usize) {
        if let Err(last) = self.rest(sections, present) {
            self.blur(&last);
            let _ = self.rest(sections, present);
        }
    }

    // The loader looks at every key once a frame, by the sections' names, each running its list at once while the values
    // it sets wait for the last of them (OV `Override::Activate`, `OverrideTransition::UpdateTransitions`). So no key's
    // list or condition sees another's values, a cycle does, and a `post` line sees them all.
    pub(crate) fn press(&mut self, fired: &[Fired], keys: &mut Keys, guarding: Option<&Guarding>) -> Vec<Place> {
        let (mut due, mut held) = (Due::default(), Vec::new());
        self.wrote.clear();
        for &Fired { ini, key: k, back } in fired {
            let (place, key) = ((ini, k), &self.programs[ini].keys()[k]);
            self.presses(place);
            let Some(at) = self.step(key, (place, back), keys, &due.lands) else { continue };
            let met = self.met(key, at, guarding);
            if met == Some(false) {
                continue;
            }
            if met.is_none() {
                keys.lost.insert(place);
            }
            let (lost, mark) = (keys.lost.contains(&place), self.log.len());
            self.doubt += usize::from(lost);
            match keys.kept.remove(&place).filter(|_| key.kind == ToggleKind::Toggle) {
                Some(back) => self.let_go(place, back, keys, &mut due.lands),
                None => {
                    let run = self.elsewhere[ini].key(ini, (k, key), at);
                    if matches!(key.kind, ToggleKind::Toggle | ToggleKind::Hold) && !lost {
                        let back = self.saved(key, keys, &due.lands);
                        keys.kept.insert(place, back);
                    }
                    self.listed(run, Phase::Pre);
                    for (slot, values) in &key.lists {
                        let Some(value) = entry_at(values, at) else { continue };
                        let sure = !lost || values.iter().all(|one| *one == value);
                        self.lands(*slot, Some(if sure { Value::Num(value) } else { Value::Unknown }), &mut due.lands);
                    }
                    match key.kind {
                        ToggleKind::Hold => held.push(place),
                        ToggleKind::Toggle if !lost => {}
                        _ => due.after.push((place, run)),
                    }
                }
            }
            if lost {
                self.doubt -= 1;
                self.rejoin(mark, &[]);
            }
        }
        self.land(due, keys);
        held
    }

    pub(crate) fn release(&mut self, held: Vec<Place>, keys: &mut Keys) {
        let mut due = Due::default();
        for place in held {
            self.presses(place);
            match keys.kept.remove(&place) {
                Some(back) => self.let_go(place, back, keys, &mut due.lands),
                None => due.after.push((place, self.elsewhere[place.0].key(place.0, (place.1, &self.programs[place.0].keys()[place.1]), 0))),
            }
        }
        self.land(due, keys);
    }

    fn presses(&mut self, place: Place) {
        (self.home, self.at, self.set) = (place.0, place.0, 0);
        self.pressing = Some(place);
    }

    // OV `Override::Deactivate`: the `post` lines run on the values still held, and a value two keys saved goes back to
    // what it was before both only once the last of them lets go.
    fn let_go(&mut self, place: Place, back: Vec<(usize, Option<Value>)>, keys: &mut Keys, lands: &mut Lands) {
        for (gid, own) in back {
            let first = keys.saved.get_mut(&gid).and_then(|(first, count)| {
                *count -= 1;
                (*count == 0).then_some(*first)
            });
            if first.is_some() {
                keys.saved.remove(&gid);
            } else if let Some((first, _)) = keys.saved.get_mut(&gid).filter(|_| self.doubt > 0) {
                *first = Some(Value::Unknown);
            }
            self.leaves(gid, first.unwrap_or(own), lands);
            self.wrote.insert((gid, place));
        }
        let run = self.elsewhere[place.0].key(place.0, (place.1, &self.programs[place.0].keys()[place.1]), 0);
        self.listed(run, Phase::Post);
    }

    fn saved(&self, key: &Key, keys: &mut Keys, lands: &Lands) -> Vec<(usize, Option<Value>)> {
        key.lists.iter().map(|(slot, _)| {
            let gid = self.gid(*slot);
            let stands = self.standing(gid, lands);
            keys.saved.entry(gid).or_insert((stands, 0)).1 += 1;
            (gid, stands)
        }).collect()
    }

    fn lands(&mut self, slot: usize, value: Option<Value>, lands: &mut Lands) {
        let gid = self.gid(slot);
        self.leaves(gid, value, lands);
        self.wrote.extend(self.pressing.map(|place| (gid, place)));
    }

    fn leaves(&self, gid: usize, value: Option<Value>, lands: &mut Lands) {
        let sure = self.doubt == 0 || self.standing(gid, lands) == value;
        lands.insert(gid, if sure { value } else { Some(Value::Unknown) });
    }

    fn land(&mut self, due: Due, keys: &Keys) {
        for (gid, value) in due.lands {
            self.held[gid] = false;
            self.put(gid, value);
        }
        for (place, run) in due.after {
            self.presses(place);
            let (lost, mark) = (keys.lost.contains(&place), self.log.len());
            self.doubt += usize::from(lost);
            self.listed(run, Phase::Post);
            if lost {
                self.doubt -= 1;
                self.rejoin(mark, &[]);
            }
        }
        self.pressing = None;
    }

    fn standing(&self, gid: usize, lands: &Lands) -> Option<Value> {
        lands.get(&gid).copied().unwrap_or(self.values[gid].or(Some(self.fallback[gid])))
    }

    fn step(&self, key: &Key, (place, back): (Place, bool), keys: &mut Keys, lands: &Lands) -> Option<usize> {
        if key.kind != ToggleKind::Cycle {
            return Some(0);
        }
        let stands = |at: usize| key.lists.iter().all(|(slot, values)| entry_at(values, at).map(Value::Num) == self.standing(self.gid(*slot), lands));
        let stepping = key.stepping();
        if stepping.smart && stepping.positions > 1 {
            if key.lists.iter().any(|(slot, _)| self.standing(self.gid(*slot), lands) == Some(Value::Unknown)) {
                keys.lost.insert(place);
            } else if keys.lost.contains(&place) && (0..stepping.positions).filter(|&at| stands(at)).count() == 1 {
                keys.lost.remove(&place);
            }
        }
        let to = step(stepping, keys.at.get(&place).copied(), stands, back).to?;
        keys.at.insert(place, to);
        Some(to)
    }

    fn met(&mut self, key: &Key, at: usize, guarding: Option<&Guarding>) -> Option<bool> {
        let Some(condition) = entry_at(&key.conditions, at).flatten() else { return Some(true) };
        let Some(Guarding { held, blank }) = guarding else { return self.eval(condition).truth() };
        let (mut slots, mut atoms) = (Vec::new(), Vec::new());
        expr::reads(&self.programs[self.at].nodes, condition, &mut slots, &mut atoms);
        let read: Vec<usize> = slots.into_iter().map(|slot| self.gid(slot)).collect();
        let mut open = Machine { atoms: atoms_of(&blank.iter().collect::<Vec<_>>(), self.programs.len()), ..self.clone() };
        read.iter().filter(|gid| !held.contains(gid)).for_each(|&gid| open.values[gid] = Some(Value::Unknown));
        let unsaid = read.iter().any(|gid| held.contains(gid) && self.values[*gid] == Some(Value::Unknown));
        open.eval(condition).truth().or((!unsaid).then_some(true))
    }

    fn listed(&mut self, run: Option<(usize, usize)>, phase: Phase) {
        let Some((q, to)) = run else { return };
        let home = std::mem::replace(&mut self.at, q);
        self.part(to, phase, 0);
        self.at = home;
    }
}

