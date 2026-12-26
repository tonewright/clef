// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What readers of the same draws work out of their conditions over and over, held once for all of them.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use fx_hash::FxMap;

use crate::symbolic::{Leaf, Sym};
use crate::{Condition, Diagram, Union};

type Split = Arc<(Vec<Diagram<bool>>, Vec<Vec<Leaf>>)>;

/// Paths split by what values come to, and diagrams joined, each worked out once however many ask and as long as this or
/// a clone of it is held.
#[derive(Debug, Default, Clone)]
pub struct Splits(Arc<Mutex<Told>>);

#[derive(Debug, Default)]
struct Told {
    split: FxMap<(Diagram<bool>, Vec<Sym>), Split>,
    joined: FxMap<Vec<Diagram<bool>>, Condition>,
}

impl Splits {
    fn told(&self) -> MutexGuard<'_, Told> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The ways `path` splits into by what `values` come to.
    pub fn split(&self, path: &Diagram<bool>, values: Vec<Sym>) -> Split {
        let key = (path.clone(), values);
        let had = self.told().split.get(&key).cloned();
        had.unwrap_or_else(|| {
            let (which, tuples) = path.cases(&key.1.iter().collect::<Vec<_>>());
            let mut whens = vec![Diagram::never(); tuples.len()];
            which.regions().into_iter().for_each(|(way, when)| way.iter().for_each(|&id| whens[id as usize] = when.clone()));
            let made = Arc::new((whens, tuples));
            self.told().split.insert(key, Arc::clone(&made));
            made
        })
    }

    /// Where any of `ways` holds.
    pub fn any_of(&self, ways: &[&Diagram<bool>]) -> Condition {
        let key: Vec<Diagram<bool>> = ways.iter().map(|&way| way.clone()).collect();
        let had = self.told().joined.get(&key).cloned();
        had.unwrap_or_else(|| {
            let made = Condition::of(&ways.iter().copied().collect::<Union>().whole());
            self.told().joined.insert(key, made.clone());
            made
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbolic::num;
    use crate::Compare;

    #[test]
    fn a_path_splits_by_what_its_values_come_to_on_it_and_once_for_every_clone() {
        let is = |name: &str, at: i32| Diagram::compare(name, Compare::Eq, at);
        let (splits, path) = (Splits::default(), is("on", 1));
        let value = is("on", 1).select(&is("a", 1).select(&num(4.0), &num(5.0)), &num(6.0));
        let split = splits.split(&path, vec![value.clone(), num(1.0)]);
        let ways: Vec<(&Diagram<bool>, &[Leaf])> = split.0.iter().zip(split.1.iter().map(Vec::as_slice)).filter(|(when, _)| !when.is_never()).collect();
        let (four, five) = ([Leaf::Num(4.0), Leaf::Num(1.0)], [Leaf::Num(5.0), Leaf::Num(1.0)]);
        assert_eq!(ways.len(), 2);
        assert!(ways.contains(&(&path.and(&is("a", 1)), &four[..])) && ways.contains(&(&path.and(&is("a", 1).not()), &five[..])), "{ways:?}");
        assert!(Arc::ptr_eq(&split, &splits.clone().split(&path, vec![value, num(1.0)])));
        assert_eq!(splits.any_of(&[&is("a", 1), &is("a", 2)]).meaning(), &is("a", 1).or(&is("a", 2)));
    }
}
