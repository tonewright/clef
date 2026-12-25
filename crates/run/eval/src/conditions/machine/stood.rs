// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_logic::expr::Expr;

use super::Machine;

impl Machine<'_> {
    pub(super) fn stand(&mut self, slot: usize, value: Option<Expr>) {
        let to = value.and_then(|v| v.number(&self.here().nodes)).unwrap_or(f64::NAN);
        let had = self.stood.entry((slot, self.pressing)).or_default();
        if !had.iter().any(|had| had.to_bits() == to.to_bits()) {
            had.push(to);
        }
    }
}
