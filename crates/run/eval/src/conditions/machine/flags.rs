// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_logic::{expr::Expr, symbolic::Sym};
use super::{joined::{role, Role}, Machine};

impl Machine<'_> {
    pub(super) fn flagged(&mut self) {
        self.roles = (0..self.values.len()).map(|slot| role(self.binding(slot))).collect();
        let home = self.at;
        for q in 0..self.beside.as_ref().map_or(1, |b| b.programs.len()) {
            if self.beside.as_ref().is_some_and(|b| b.home != q && b.cells[q].is_empty()) {
                continue;
            }
            self.at = q;
            let index = &self.here().index;
            for (at, capture) in self.here().picture_sources() {
                let cell = self.cell(index.names.len() + at as usize);
                self.roles[cell] = if capture || self.roles[cell] == Role::Capture { Role::Capture } else { Role::Source };
            }
            for &at in self.here().fed_flags() {
                self.flags.flag(self.cell(at));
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
