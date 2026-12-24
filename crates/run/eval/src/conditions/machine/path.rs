// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::cell::OnceCell;

use super::super::super::symbolic::{Memo, Sym, Want};
use super::super::When;
use xxmi_logic::Diagram;

/// Where a statement runs: the branches around it, their conditions worked out
/// only once something asks.
pub(super) struct Path<'a> {
    parent: Option<&'a Path<'a>>,
    step: Option<(&'a Sym, Want)>,
    when: OnceCell<When>,
}

impl<'a> Path<'a> {
    pub(super) fn root() -> Self {
        Self { parent: None, step: None, when: OnceCell::new() }
    }

    pub(super) fn within(parent: &'a Path<'a>, condition: &'a Sym, want: Want) -> Self {
        Self { parent: Some(parent), step: Some((condition, want)), when: OnceCell::new() }
    }

    pub(super) fn when(&self, memo: &Memo) -> &When {
        self.when.get_or_init(|| match (self.parent, self.step) {
            (Some(parent), Some((condition, want))) => {
                let above = parent.when(memo);
                if above.is_never() {
                    return Diagram::never();
                }
                memo.and(above, &memo.region(condition, want))
            }
            _ => Diagram::always(),
        })
    }

    pub(super) fn surely(&self, memo: &Memo) -> When {
        let (Some(parent), Some((condition, want))) = (self.parent, self.step) else { return Diagram::always() };
        let other = if want == Want::Taken { Want::Passed } else { Want::Taken };
        memo.and(&parent.surely(memo), &memo.region(condition, other).not())
    }
}
