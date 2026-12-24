// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What runs over inputs of the same names join, each join worked out once for all of them, side by side or one after
//! another, and held once.

use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use fx_hash::FxMap;

use super::Sym;

pub(super) type Join = (Sym, Sym, Sym, bool);

/// The joins of many runs, each by what it joined, as long as this is held: [`super::Memo::beside`].
#[derive(Default)]
pub struct Joins(Mutex<Vec<(Vec<String>, Arc<Made>)>>);

#[derive(Default)]
pub(super) struct Made(Mutex<FxMap<Join, Arc<OnceLock<Sym>>>>);

impl Joins {
    pub(super) fn over(&self, names: &[String]) -> Arc<Made> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let at = all.iter().position(|(had, _)| had == names).unwrap_or_else(|| {
            all.push((names.to_vec(), Arc::default()));
            all.len() - 1
        });
        Arc::clone(&all[at].1)
    }
}

impl Made {
    pub(super) fn joined(&self, join: &Join, work: impl FnOnce() -> Sym) -> Sym {
        let made = Arc::clone(self.0.lock().unwrap_or_else(PoisonError::into_inner).entry(join.clone()).or_default());
        made.get_or_init(work).clone()
    }
}
