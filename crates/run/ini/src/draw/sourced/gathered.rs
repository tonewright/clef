// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The ways to one call, gathered run by run: where the runs of each way, of what it wears and of what it draws beside
//! hold, joined once every run is in.

use xxmi_logic::diagram::Unions;

use super::{DrawSource, Slots, Way, Ways, Worn};

#[derive(Default)]
pub(super) struct Gathered(Vec<One>);

#[derive(Default)]
pub(super) struct One {
    pub(super) way: Way,
    pub(super) worn: Unions<Worn>,
    pub(super) slots: Vec<Slots>,
    pub(super) besides: Unions<DrawSource>,
    pub(super) lent: Unions<DrawSource>,
}

impl Gathered {
    pub(super) fn way(&mut self, way: Way) -> (usize, &mut One) {
        let at = self.0.iter().position(|had| had.way == way).unwrap_or_else(|| {
            self.0.push(One { way, ..One::default() });
            self.0.len() - 1
        });
        (at, &mut self.0[at])
    }

    pub(super) fn ways(self) -> Ways {
        self.0.into_iter().map(|one| (one.way, one.worn.whole(), one.slots, (one.besides.whole(), one.lent.whole()))).collect()
    }
}
