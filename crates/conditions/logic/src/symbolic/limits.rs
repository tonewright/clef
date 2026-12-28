// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a run gives a value or a condition up, and says that it did.

use super::table::WRITTEN;
use super::{lost, Memo, Sym};
use crate::{give_up, limited, Diagram, STEPS};

// Held small, a condition may still take a clause for each of millions of states to write, which a reader of the answer
// would pay for.
const CLAUSES: usize = 4096;

// The steps a second, closer count of the clauses may take: a share of an operation's, as it only confirms the first.
const RECOUNT: usize = STEPS / 16;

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

    pub(crate) fn narrowed(&self, above: &Diagram<bool>, region: impl FnOnce() -> Diagram<bool>) -> Diagram<bool> {
        let joined = || {
            let made = self.and(above, &region());
            if self.table.had(WRITTEN, &made).is_none() {
                if !made.cubes_within(CLAUSES) && limited(RECOUNT, || made.covered_within(CLAUSES)) != Some(true) {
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
