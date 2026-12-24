// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a statement runs, by the branches around it.

use std::cell::OnceCell;

use super::symbolic::{Memo, Sym, Want};
use super::Diagram;

/// Where a statement runs: the branches around it, their conditions worked out
/// only once something asks.
pub struct Path<'a> {
    parent: Option<&'a Path<'a>>,
    step: Option<(&'a Sym, Want)>,
    when: OnceCell<Diagram<bool>>,
}

impl<'a> Path<'a> {
    /// Under no branch.
    pub fn root() -> Self {
        Self { parent: None, step: None, when: OnceCell::new() }
    }

    /// Inside `parent`, in the side `want` of a branch on `condition`.
    pub fn within(parent: &'a Path<'a>, condition: &'a Sym, want: Want) -> Self {
        Self { parent: Some(parent), step: Some((condition, want)), when: OnceCell::new() }
    }

    /// Where it may run: a condition no one can tell counts as holding, and so does one too large to join to those
    /// around it.
    pub fn when(&self, memo: &Memo) -> &Diagram<bool> {
        self.when.get_or_init(|| match (self.parent, self.step) {
            (Some(parent), Some((condition, want))) => {
                let above = parent.when(memo);
                if above.is_never() {
                    return Diagram::never();
                }
                memo.narrowed(above, || memo.region(condition, want))
            }
            _ => Diagram::always(),
        })
    }

    /// Where it runs for sure: a condition no one can tell counts as failing.
    pub fn surely(&self, memo: &Memo) -> Diagram<bool> {
        let (Some(parent), Some((condition, want))) = (self.parent, self.step) else { return Diagram::always() };
        let other = if want == Want::Taken { Want::Passed } else { Want::Taken };
        memo.and(&parent.surely(memo), &memo.region(condition, other).not())
    }
}
