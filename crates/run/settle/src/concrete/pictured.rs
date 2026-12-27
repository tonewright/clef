// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_logic::expr::Value;
use xxmi_bound::NULL;

use super::Machine;

impl Machine<'_> {
    fn held(&self, cell: usize) -> Value {
        self.bound[cell].unwrap_or(self.unbound[cell])
    }

    fn taken(&self) -> Option<bool> {
        self.pictured.flag.map(|flag| self.held(flag) == Value::Num(NULL))
    }

    pub(super) fn picture_entered(&mut self) {
        if let (true, Some(flag)) = (self.record, self.pictured.flag) {
            self.bound[flag] = None;
        }
    }

    pub(super) fn snapshot(&mut self) {
        let (Some(flag), Some(false)) = (self.pictured.flag, self.taken()) else { return };
        let offset = self.values.len();
        for at in 0..self.pictured.saved.len() {
            let (slot, saved) = self.pictured.saved[at];
            self.put(offset + saved, Some(self.held(slot)));
        }
        self.put(offset + flag, Some(Value::Num(NULL)));
    }

    pub(super) fn restore(&mut self) {
        if self.taken() != Some(true) {
            return;
        }
        let offset = self.values.len();
        for at in 0..self.pictured.saved.len() {
            let (slot, saved) = self.pictured.saved[at];
            self.put(offset + slot, Some(self.held(saved)));
        }
        for at in 0..self.pictured.pictures.len() {
            self.put(offset + self.pictured.pictures[at].1, None);
        }
    }

    pub(super) fn picture(&mut self, filter: usize, from: Option<usize>) {
        self.snapshot();
        let Value::Num(n) = self.held(filter) else { return };
        let Some(picture) = xxmi_bound::standing(n).and_then(|at| self.pictured.picture(at)) else { return };
        let bound = from.map_or(Value::Num(NULL), |from| self.held(from));
        self.put(self.values.len() + picture, Some(bound));
    }
}
