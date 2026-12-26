// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the ways to a draw give, folded into rows over the ways: a render's inputs and parameters and a layer's sheet registers alike.

use serde::{Deserialize, Serialize};

use std::collections::BTreeMap;

use xxmi_logic::{Condition, Diagram, Rows};

/// Why a register or a parameter the ini sets is left out of a render's statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Left {
    /// The loader model cannot read what it holds at some way to the pass.
    Unread,
    /// It holds what the game bound, which a render made off the game never has.
    Game,
    /// It holds what a compute pass of the mod writes.
    Computed,
    /// It holds a texture another pass of the mod draws into.
    Picture,
    /// It holds a buffer, which a render binds none of.
    Buffer,
    /// Two ways to the pass meet at a state with different values.
    Differs,
    /// It holds a resource of the framework the mod is written for.
    Library,
    /// It is an ini parameter the mod sets, but not on every way to the pass, where it holds its last value.
    Unset,
}

/// One way to a draw: where it runs, and the value it gives each key.
pub type Way<T> = (Diagram<bool>, Vec<(String, T)>);

/// Each key's values `ways` give, each way with where it runs, as rows: a value holds where a way giving it runs, at
/// every state where every way gives it; `None` for a key whose values would meet at one state. `any_of` says where any of
/// several diagrams holds.
pub fn by_way<T: Clone + PartialEq>(ways: &[Way<T>], any_of: &dyn Fn(&[&Diagram<bool>]) -> Condition) -> Vec<(String, Option<Rows<T>>)> {
    let (mut grouping, mut left) = (Grouped::new(), BTreeMap::new());
    for (at, (when, held)) in ways.iter().enumerate() {
        grouped(&mut grouping, &mut left, (at, when), held.iter().map(|(key, value)| (key, value, None)), |_| None);
    }
    let mut met: BTreeMap<Vec<usize>, Condition> = BTreeMap::new();
    let mut holds = |at: &[usize]| match at.len() == ways.len() {
        true => Condition::always(),
        false => met.entry(at.to_vec()).or_insert_with(|| any_of(&at.iter().map(|&way| &ways[way].0).collect::<Vec<_>>())).clone(),
    };
    let rows = rowed(grouping, &mut left, &mut holds).into_iter().map(|(key, rows)| (key, Some(rows)));
    let mut out: Vec<(String, Option<Rows<T>>)> = rows.chain(left.into_keys().map(|key| (key, None))).collect();
    out.sort_by(|(a, _), (b, _)| a.cmp(b));
    out
}

pub(crate) type Grouped<T> = BTreeMap<String, Vec<(T, Vec<usize>, Diagram<bool>)>>;

pub(crate) fn grouped<'h, T: Clone + PartialEq + 'h>(out: &mut Grouped<T>, left: &mut BTreeMap<String, Left>, (way, when): (usize, &Diagram<bool>), held: impl Iterator<Item = (&'h String, &'h T, Option<&'h Condition>)>, unstated: fn(&T) -> Option<Left>) {
    for (key, value, within) in held {
        if left.contains_key(key) {
            continue;
        }
        if let Some(why) = unstated(value) {
            out.remove(key);
            left.insert(key.clone(), why);
            continue;
        }
        let met = within.map(|within| when.and(within.meaning()));
        if met.as_ref().is_some_and(Diagram::is_never) {
            continue;
        }
        let groups = out.entry(key.clone()).or_default();
        let at = match groups.iter().position(|(had, ..)| had == value) {
            Some(at) => at,
            None => {
                groups.push((value.clone(), Vec::new(), Diagram::never()));
                groups.len() - 1
            }
        };
        let (_, ways, part) = &mut groups[at];
        match met {
            None => ways.push(way),
            Some(met) => *part = part.or(&met),
        }
    }
}

pub(crate) fn rowed<T: PartialEq>(grouped: Grouped<T>, left: &mut BTreeMap<String, Left>, holds: &mut dyn FnMut(&[usize]) -> Condition) -> Vec<(String, Rows<T>)> {
    let mut out = Vec::new();
    let mut held = |ways: &[usize], part: Diagram<bool>| match part.is_never() {
        true => holds(ways),
        false => Condition::of(&holds(ways).meaning().or(&part)),
    };
    for (key, groups) in grouped {
        match Rows::of(groups.into_iter().map(|(value, ways, part)| (held(&ways, part), value)).collect()) {
            Some(rows) => out.push((key, rows)),
            None => {
                left.insert(key, Left::Differs);
            }
        }
    }
    out
}

