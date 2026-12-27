// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;
use std::hash::Hasher;

use fx_hash::{Fx, FxMap};
use xxmi_host::Host;
use xxmi_program::Program;
use xxmi_logic::expr::Value;

use super::{atoms_of, present, start, Column, Machine, Wired};

pub(crate) type Slot = (usize, usize);

#[derive(Clone, Default)]
pub(crate) struct Heard {
    at: Option<(usize, Vec<usize>, Vec<Slot>)>,
    under: Option<Vec<usize>>,
    frame: Option<Vec<Value>>,
}

pub(crate) struct Frame<'a> {
    pub(crate) columns: Vec<&'a Column>,
    pub(crate) sections: Vec<(usize, usize, bool)>,
}

pub(crate) type Ran = Vec<Option<Vec<Value>>>;

type State = (Vec<Option<Value>>, Vec<Option<Value>>, Vec<Option<Value>>, Vec<bool>);

type Step = (Option<Vec<Value>>, Option<usize>);

pub(crate) struct Warm(State);

pub(crate) fn warmed<'a>(wired: &'a Wired, programs: &'a [&'a Program], hosts: &[&dyn Host], warm: &Frame<'a>) -> Warm {
    let mut machine = begun(wired, programs, hosts, warm);
    let _ = machine.rest(&warm.sections, present(programs, &warm.sections));
    Warm(machine.state())
}

fn begun<'a>(wired: &'a Wired, programs: &'a [&'a Program], hosts: &[&dyn Host], warm: &Frame<'a>) -> Machine<'a> {
    let nothing = BTreeMap::new();
    let pinned: Vec<&BTreeMap<String, f64>> = programs.iter().map(|_| &nothing).collect();
    start((wired, &warm.columns), programs, hosts, &pinned)
}

pub(crate) fn replayed<'a>(wired: &'a Wired, programs: &'a [&'a Program], hosts: &[&dyn Host], ((warm, Warm(from)), kinds): ((&Frame<'a>, &Warm), &[Frame<'a>]), frames: u32, (program, dispatches, slots): (usize, &[usize], &[Slot]), under: Option<&[usize]>) -> Vec<Ran> {
    let mut machine = begun(wired, programs, hosts, warm);
    machine.resume(from);
    machine.heard.at = Some((program, dispatches.to_vec(), slots.to_vec()));
    machine.heard.under = under.map(<[usize]>::to_vec);
    machine.run(warm);
    let steps = machine.steps(kinds, frames);
    let mut runs = Vec::with_capacity(kinds.len().pow(frames));
    sequences(&steps, (0, frames), &mut Vec::new(), &mut runs);
    runs
}

fn sequences(steps: &[Vec<Step>], (at, left): (usize, u32), ran: &mut Ran, out: &mut Vec<Ran>) {
    for (heard, next) in &steps[at] {
        ran.push(heard.clone());
        match next {
            Some(next) if left > 1 => sequences(steps, (*next, left - 1), ran, out),
            _ => out.push(ran.clone()),
        }
        ran.pop();
    }
}

fn hashed((values, bound, felt, held): &State) -> u64 {
    let mut fx = Fx::default();
    for value in values.iter().chain(bound).chain(felt) {
        fx.write_u64(match value {
            Some(Value::Num(n)) => n.to_bits(),
            Some(Value::Unknown) => 1,
            None => 2,
        });
    }
    held.iter().for_each(|&held| fx.write_u8(u8::from(held)));
    fx.finish()
}

impl<'a> Machine<'a> {
    // Prefixes that leave the same `State` share their runs from there on, so a field a frame carries to the next that
    // `State` leaves out makes two different prefixes share them.
    fn steps(&mut self, kinds: &[Frame<'a>], frames: u32) -> Vec<Vec<Step>> {
        let mut states: Vec<State> = vec![self.state()];
        let mut known: FxMap<u64, Vec<usize>> = FxMap::default();
        known.entry(hashed(&states[0])).or_default().push(0);
        let mut steps: Vec<Vec<Step>> = Vec::new();
        let mut frontier = vec![0];
        for depth in 1..=frames {
            let mut next = Vec::new();
            for at in frontier {
                if at < steps.len() {
                    continue;
                }
                let mut stepped = Vec::with_capacity(kinds.len());
                for kind in kinds {
                    self.resume(&states[at]);
                    let heard = self.run(kind);
                    if depth == frames {
                        stepped.push((heard, None));
                        continue;
                    }
                    let state = self.state();
                    let bucket = known.entry(hashed(&state)).or_default();
                    let reached = match bucket.iter().find(|&&other| states[other] == state) {
                        Some(&other) => other,
                        None => {
                            bucket.push(states.len());
                            states.push(state);
                            states.len() - 1
                        }
                    };
                    next.push(reached);
                    stepped.push((heard, Some(reached)));
                }
                steps.push(stepped);
            }
            frontier = next;
        }
        steps
    }

    fn state(&self) -> State {
        (self.values.clone(), self.bound.clone(), self.felt.clone(), self.held.clone())
    }

    fn resume(&mut self, (values, bound, felt, held): &State) {
        self.values.clone_from(values);
        self.bound.clone_from(bound);
        self.felt.clone_from(felt);
        self.held.clone_from(held);
    }

    fn run(&mut self, frame: &Frame<'a>) -> Option<Vec<Value>> {
        self.atoms = atoms_of(&frame.columns, self.programs.len());
        self.heard.frame = None;
        self.frame(&frame.sections, present(self.programs, &frame.sections));
        self.heard.frame.take()
    }

    pub(super) fn hear(&mut self, id: usize) {
        let Some((program, dispatches, slots)) = &self.heard.at else { return };
        if self.at != *program || !dispatches.contains(&id) || self.heard.under.as_ref().is_some_and(|rows| !rows.contains(&self.row)) {
            return;
        }
        let value = |(program, slot): (usize, usize)| {
            let gid = self.map[program][slot];
            self.values[gid].unwrap_or(self.fallback[gid])
        };
        let values: Vec<Value> = slots.iter().map(|&slot| if self.doubt == 0 { value(slot) } else { Value::Unknown }).collect();
        self.heard.frame = Some(match self.heard.frame.take() {
            Some(had) => had.into_iter().zip(values).map(|(a, b)| if a == b { a } else { Value::Unknown }).collect(),
            None => values,
        });
    }
}
