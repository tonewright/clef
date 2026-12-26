// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a run gives a value or a condition up, and says that it did.

use super::table::WRITTEN;
use super::{lost, Memo, Sym};
use crate::{give_up, limited, Diagram, STEPS};

// Held small, a condition may still take a clause for each of millions of states to write, which a reader of the answer
// would pay for.
const CLAUSES: usize = 4096;

impl Memo {
    /// What `work` gives, and whether an operation in it was given up as lost: one past [`crate::STEPS`], or whose
    /// answer is past [`Diagram::BUDGET`].
    pub fn weighed<R>(&self, work: impl FnOnce() -> R) -> (R, bool) {
        let before = self.past.replace(false);
        let done = work();
        (done, self.past.replace(before))
    }

    /// Whether anything was given up since this was last asked, but what [`Self::weighed`] told of.
    pub fn gave_up(&self) -> bool {
        self.past.replace(false)
    }

    /// Where `above` and `region` both hold, or `above`, given up, where joining them passes [`crate::STEPS`] or takes more
    /// than `CLAUSES` clauses to write.
    pub(crate) fn narrowed(&self, above: &Diagram<bool>, region: impl FnOnce() -> Diagram<bool>) -> Diagram<bool> {
        let joined = || {
            let made = self.and(above, &region());
            if self.table.had(WRITTEN, &made).is_none() {
                if !made.cubes_within(CLAUSES) && limited(STEPS / 16, || made.covered_within(CLAUSES)) != Some(true) {
                    give_up();
                }
                self.table.keep(WRITTEN, made.clone(), ());
            }
            made
        };
        limited(STEPS, joined).unwrap_or_else(|| {
            self.past.set(true);
            above.clone()
        })
    }

    pub(super) fn within(&self, work: impl FnOnce() -> Sym) -> Sym {
        self.or_lost(limited(STEPS, work))
    }

    pub(super) fn or_lost(&self, made: Option<Sym>) -> Sym {
        made.unwrap_or_else(|| {
            self.past.set(true);
            lost()
        })
    }
}
