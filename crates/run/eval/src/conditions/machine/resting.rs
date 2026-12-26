// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! When the frames of a run have come to rest.

use super::super::super::symbolic::{lost, Sym};
use super::super::super::{CYCLE, FRAMES};
use super::Machine;

#[derive(Clone)]
pub(super) struct Resting {
    pub(super) history: Vec<Vec<Option<Sym>>>,
    round: usize,
    // What moves may keep a counter below its tests, or a round from closing, until it is given up: one try to pass them
    // and one more for what those tests then move.
    patient: usize,
    pub(super) counted: Vec<usize>,
}

impl Resting {
    pub(super) fn from(values: Vec<Option<Sym>>) -> Self {
        Self { history: vec![values], round: 0, patient: 2, counted: Vec::new() }
    }

    pub(super) fn frame(&mut self, machine: &mut Machine) {
        if self.round == FRAMES {
            machine.loosen(&self.history, self.patient > 0);
            self.history = vec![machine.values.clone()];
            (self.round, self.patient) = (0, self.patient.saturating_sub(1));
        }
    }

    pub(super) fn after(&mut self, machine: &mut Machine) -> Option<usize> {
        for at in 0..machine.loose.len() {
            let cell = machine.loose[at];
            machine.values[cell] = Some(lost());
        }
        let back = self.history.iter().rev().take(CYCLE).position(|had| *had == *machine.values);
        self.history.push(machine.values.clone());
        if let Some(back) = back {
            return Some(back + 1);
        }
        self.round += 1;
        let rest = machine.counts(&self.history);
        if rest.is_none() && self.history.len() > 2 * CYCLE {
            self.history.remove(0);
        }
        let (length, counted) = rest?;
        self.counted = counted;
        Some(length)
    }
}
