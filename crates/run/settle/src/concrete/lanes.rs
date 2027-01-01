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

/// The dispatches or draws of a custom shader of one program, what its slots are heard at, and the rows alone it is heard under.
#[derive(Clone)]
pub(crate) struct Listening {
    pub(crate) program: usize,
    pub(crate) lines: Vec<usize>,
    pub(crate) slots: Vec<Slot>,
    pub(crate) under: Option<Vec<usize>>,
}

#[derive(Clone, Default)]
pub(crate) struct Heard {
    at: Vec<Listening>,
    // By program and line, those of `at` that listen there.
    by: FxMap<(usize, usize), Vec<usize>>,
    frame: Vec<Option<Vec<Value>>>,
}

impl Heard {
    fn of(at: Vec<Listening>) -> Self {
        let mut by: FxMap<(usize, usize), Vec<usize>> = FxMap::default();
        at.iter().enumerate().for_each(|(k, one)| one.lines.iter().for_each(|&line| by.entry((one.program, line)).or_default().push(k)));
        Heard { at, by, frame: Vec::new() }
    }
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

pub(crate) fn replayed<'a>(wired: &'a Wired, programs: &'a [&'a Program], hosts: &[&dyn Host], ((warm, Warm(from)), kinds): ((&Frame<'a>, &Warm), &[Frame<'a>]), frames: u32, (program, lines, slots): (usize, &[usize], &[Slot]), under: Option<&[usize]>) -> Vec<Ran> {
    let mut machine = begun(wired, programs, hosts, warm);
    machine.resume(from);
    machine.heard = Heard::of(vec![Listening { program, lines: lines.to_vec(), slots: slots.to_vec(), under: under.map(<[usize]>::to_vec) }]);
    machine.run(warm);
    let steps = machine.steps(kinds, frames);
    let mut runs = Vec::with_capacity(kinds.len().pow(frames));
    sequences(&steps, (0, frames), &mut Vec::new(), &mut runs);
    runs
}

/// What each of `listening` hears in each of `frames`, run in turn from `[Constants]` with `pinned` held.
pub(crate) fn ticked<'a>(wired: &'a Wired, programs: &'a [&'a Program], hosts: &[&dyn Host], (frames, pinned): (&[Frame<'a>], &[&BTreeMap<String, f64>]), listening: &[Listening]) -> Vec<Ran> {
    let mut out = vec![Ran::with_capacity(frames.len()); listening.len()];
    let Some(first) = frames.first() else { return out };
    let mut machine = start((wired, &first.columns), programs, hosts, pinned);
    machine.heard = Heard::of(listening.to_vec());
    for frame in frames {
        machine.ran(frame);
        out.iter_mut().zip(&mut machine.heard.frame).for_each(|(ran, heard)| ran.push(heard.take()));
    }
    out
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
        self.ran(frame);
        self.heard.frame.pop().flatten()
    }

    fn ran(&mut self, frame: &Frame<'a>) {
        self.atoms = atoms_of(&frame.columns, self.programs.len());
        self.heard.frame.clear();
        self.heard.frame.resize(self.heard.at.len(), None);
        self.frame(&frame.sections, present(self.programs, &frame.sections));
    }

    pub(super) fn hear(&mut self, id: usize) {
        for &at in self.heard.by.get(&(self.at, id)).into_iter().flatten() {
            let (one, frame) = (&self.heard.at[at], &mut self.heard.frame[at]);
            if one.under.as_ref().is_some_and(|rows| !rows.contains(&self.row)) {
                continue;
            }
            let value = |&(program, slot): &Slot| {
                let gid = self.map[program][slot];
                if self.doubt == 0 { self.values[gid].unwrap_or(self.fallback[gid]) } else { Value::Unknown }
            };
            let values = one.slots.iter().map(value);
            *frame = Some(match frame.take() {
                Some(had) => had.into_iter().zip(values).map(|(a, b)| if a == b { a } else { Value::Unknown }).collect(),
                None => values.collect(),
            });
        }
    }
}
