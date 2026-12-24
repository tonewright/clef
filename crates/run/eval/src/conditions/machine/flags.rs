// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::super::super::expr::Expr;
use super::super::super::symbolic::Sym;
use super::Machine;

impl Machine<'_> {
    pub(super) fn flagged(&mut self) {
        let home = self.at;
        for q in 0..self.beside.as_ref().map_or(1, |b| b.programs.len()) {
            if self.beside.as_ref().is_some_and(|b| b.home != q && b.cells[q].is_empty()) {
                continue;
            }
            self.at = q;
            for at in 0..self.here().fed_flags().len() {
                let cell = self.cell(self.here().fed_flags()[at]);
                self.flags.flag(cell);
            }
        }
        self.at = home;
    }

    pub(super) fn tested(&self, condition: Expr) -> Sym {
        self.flags.read(self.eval(condition))
    }

    pub(super) fn tells(&self, cell: u32) -> bool {
        self.flags.is_flag(cell as usize) && self.click.is_none() && !self.pressing
    }
}
