// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What runs over inputs of the same names work out: each join once for all of them, side by side or one after
//! another, and held once, and whatever else a run came to, for those begun once it is over.

use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use fx_hash::FxMap;

use super::table::Answers;
use super::Sym;
use crate::Splits;

pub(super) type Join = (Sym, Sym, Sym, bool);
type Held = Vec<Option<Box<[u64]>>>;

const LAYERS: usize = 16;

/// What many runs worked out, as long as this is held: [`super::Memo::beside`].
#[derive(Default)]
pub struct Joins {
    over: Mutex<Vec<(Vec<String>, Arc<Made>)>>,
    splits: Splits,
}

#[derive(Default)]
pub(super) struct Made {
    joined: Mutex<FxMap<Join, Arc<OnceLock<Sym>>>>,
    over: Mutex<Vec<Arc<Answers>>>,
    held: Mutex<Vec<Held>>,
}

impl Joins {
    /// What readers of these runs' draws work out of them.
    pub fn splits(&self) -> &Splits {
        &self.splits
    }

    pub(super) fn over(&self, names: &[String]) -> Arc<Made> {
        let mut all = self.over.lock().unwrap_or_else(PoisonError::into_inner);
        let at = all.iter().position(|(had, _)| had == names).unwrap_or_else(|| {
            all.push((names.to_vec(), Arc::default()));
            all.len() - 1
        });
        Arc::clone(&all[at].1)
    }
}

impl Made {
    pub(super) fn joined(&self, join: &Join, work: impl FnOnce() -> Sym) -> Sym {
        let made = Arc::clone(self.joined.lock().unwrap_or_else(PoisonError::into_inner).entry(join.clone()).or_default());
        made.get_or_init(work).clone()
    }

    /// The number the values `domains` lists go by, from 1.
    pub(super) fn holding(&self, domains: &[Option<Box<[f64]>>]) -> usize {
        let bits: Held = domains.iter().map(|values| Some(values.as_deref()?.iter().map(|n| n.to_bits()).collect())).collect();
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let at = held.iter().position(|had| *had == bits).unwrap_or_else(|| {
            held.push(bits);
            held.len() - 1
        });
        at + 1
    }

    pub(super) fn before(&self) -> Vec<Arc<Answers>> {
        self.over.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Files what a run came to with what no run still reads, so one begun after looks in few. Past `LAYERS` still read it is
    /// let go, and worked out again by whoever asks.
    pub(super) fn over(&self, run: Answers) {
        let mut over = self.over.lock().unwrap_or_else(PoisonError::into_inner);
        let (mut all, mut read) = (run, Vec::new());
        for before in over.drain(..) {
            match Arc::try_unwrap(before) {
                Ok(before) => all = before.joined(all),
                Err(before) => read.push(before),
            }
        }
        if read.len() < LAYERS {
            read.push(Arc::new(all));
        }
        *over = read;
    }
}
