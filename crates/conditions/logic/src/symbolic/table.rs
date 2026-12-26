// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a run has worked out, over what the runs before it had: each answer is of what it is worked out from alone, so
//! one found in either is the one the run would come to.

use std::cell::RefCell;
use std::hash::Hash;
use std::sync::Arc;

use fx_hash::FxMap;

use super::{Join, Sym};
use crate::expr::Op;
use crate::{Compare, Diagram};

type At<K, V> = (fn(&Answers) -> &FxMap<K, V>, fn(&mut Answers) -> &mut FxMap<K, V>);

macro_rules! answers {
    ($($at:ident $field:ident: $key:ty => $value:ty;)*) => {
        /// What one run worked out, each kind by what it was worked out from.
        #[derive(Default)]
        pub(super) struct Answers { $($field: FxMap<$key, $value>,)* }

        $(pub(super) const $at: At<$key, $value> = (|all| &all.$field, |all| &mut all.$field);)*

        impl Answers {
            pub(super) fn joined(mut self, mut other: Self) -> Self {
                $(if self.$field.len() < other.$field.len() {
                    std::mem::swap(&mut self.$field, &mut other.$field);
                }
                self.$field.extend(other.$field);)*
                self
            }
        }
    };
}

answers! {
    NUMBER numbers: u64 => Sym;
    AND anded: (Diagram<bool>, Diagram<bool>) => Diagram<bool>;
    OR ored: (Diagram<bool>, Diagram<bool>) => Diagram<bool>;
    COMPARED compared: (Compare, u32, i32) => Diagram<bool>;
    PICKED picked: (Compare, u32, i32) => Sym;
    PAIRED paired: (usize, Op, Sym, Sym) => Option<Sym>;
    SELECTED selected: Join => Option<Sym>;
    REGION regions: (Sym, bool) => Diagram<bool>;
    WRITTEN written: Diagram<bool> => ();
}

#[derive(Default)]
pub(super) struct Table {
    own: RefCell<Answers>,
    before: Vec<Arc<Answers>>,
}

impl Table {
    pub(super) fn over(before: Vec<Arc<Answers>>) -> Self {
        Self { own: RefCell::default(), before }
    }

    pub(super) fn into_own(self) -> Answers {
        self.own.into_inner()
    }

    pub(super) fn had<K: Eq + Hash, V: Clone>(&self, (of, _): At<K, V>, key: &K) -> Option<V> {
        let own = of(&self.own.borrow()).get(key).cloned();
        own.or_else(|| self.before.iter().find_map(|before| of(before).get(key).cloned()))
    }

    pub(super) fn keep<K: Eq + Hash, V>(&self, (_, of): At<K, V>, key: K, value: V) {
        of(&mut self.own.borrow_mut()).insert(key, value);
    }

    pub(super) fn or<K: Eq + Hash, V: Clone>(&self, at: At<K, V>, key: K, work: impl FnOnce() -> V) -> V {
        self.had(at, &key).unwrap_or_else(|| {
            let made = work();
            self.keep(at, key, made.clone());
            made
        })
    }
}
