// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a press of one position writes, composed as the loader runs it (its `run` list before the values, the values,
//! the list after them) and spelled as pieces over the state it is pressed at.

use serde::{Deserialize, Serialize};

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use xxmi_logic::symbolic::{lost, num, unknown, Leaf, Sym};
use xxmi_logic::{Compare, Diagram};

/// Where a press is pressed at, and the values it writes there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    pub when: Diagram<bool>,
    pub sets: Vec<(String, f64)>,
}

type When = Diagram<bool>;

// A variable left as it was, kept apart from every value it may hold so that what a list leaves alone splits nothing.
const KEPT: Leaf = Leaf::Input(u32::MAX);

enum Post {
    Fixed(Sym),
    Itself,
    Unsaid,
}

type Writes<'p> = (&'p [(String, Sym)], &'p [(String, f64)], &'p [(String, Sym)]);

/// The pieces a press writes over `names`, each variable's values `domain` gives, from what its list writes `before`
/// the values it `sets` and `after` them: groups that read no variable in common, and what no piece can say.
pub fn pieces<'d>(
    names: &[String],
    domain: &dyn Fn(&str) -> Option<&'d [f64]>,
    (before, sets, after): Writes<'_>,
) -> (Vec<Vec<Piece>>, Vec<String>) {
    let name_of = |slot: u32| names.get(slot as usize).map(String::as_str);
    let known = |own: &str, leaf: &Leaf| match leaf.modelled() {
        Leaf::Num(_) => true,
        Leaf::Unknown | Leaf::Lost | Leaf::Clock(_) | Leaf::Sighted(_) | Leaf::Screen(..) | Leaf::Either(_) => false,
        Leaf::Input(slot) => name_of(slot).is_some_and(|name| name == own || domain(name).is_some()),
    };
    let itself = |name: &str| -> Sym {
        let Some(values) = domain(name).filter(|values| values.iter().all(|v| v.fract() == 0.0 && v.abs() < f64::from(i32::MAX))) else {
            return unknown();
        };
        let Some((last, rest)) = values.split_last() else { return unknown() };
        rest.iter().rev().fold(num(*last), |others, &v| Diagram::compare(name, Compare::Eq, v as i32).select(&num(v), &others))
    };
    let copied = |name: &str, own: &str| if name == own { Diagram::leaf(KEPT) } else { itself(name) };
    let mut unsaid: BTreeSet<String> = BTreeSet::new();
    let mut pre: BTreeMap<&str, Sym> = BTreeMap::new();
    for (own, value) in before {
        if !value.leaves().all(|leaf| known(own, leaf)) {
            unsaid.insert(own.clone());
            continue;
        }
        let spelled = value.bind(|leaf| match leaf {
            Leaf::Input(slot) => name_of(*slot).map_or_else(unknown, |name| copied(name, own)),
            other => Diagram::leaf(*other),
        });
        pre.insert(own.as_str(), spelled);
    }
    unsaid.retain(|name| !sets.iter().any(|(set, _)| set == name));
    let tainted = Cell::new(false);
    let post = |name: &str| match (sets.iter().find(|(set, _)| set == name), pre.get(name)) {
        (Some((_, value)), _) => Post::Fixed(num(*value)),
        (None, Some(value)) => Post::Fixed(value.clone()),
        (None, None) if unsaid.contains(name) => Post::Unsaid,
        (None, None) => Post::Itself,
    };
    let range = |name: &str, from: i64, to: i64| -> When {
        let low = if from == i64::MIN { Diagram::always() } else { Diagram::compare(name, Compare::Ge, from as i32) };
        let high = if to == i64::MAX { Diagram::always() } else { Diagram::compare(name, Compare::Lt, to as i32) };
        low.and(&high)
    };
    let within = |name: &str, from: i64, to: i64| -> When {
        match post(name) {
            Post::Fixed(value) => value.bind(|leaf| match leaf.modelled() {
                Leaf::Num(n) => Diagram::leaf((from == i64::MIN || n >= from as f64) && (to == i64::MAX || n < to as f64)),
                Leaf::Input(u32::MAX) => range(name, from, to),
                Leaf::Unknown | Leaf::Lost | Leaf::Input(_) | Leaf::Clock(_) | Leaf::Sighted(_) | Leaf::Screen(..) | Leaf::Either(_) => Diagram::never(),
            }),
            Post::Itself => range(name, from, to),
            Post::Unsaid => {
                tainted.set(true);
                Diagram::never()
            }
        }
    };
    let held = |var: &str, own: &str| match post(var) {
        Post::Fixed(value) if var == own => value,
        Post::Fixed(value) => value.bind(|leaf| if *leaf == KEPT { itself(var) } else { Diagram::leaf(*leaf) }),
        Post::Itself => copied(var, own),
        Post::Unsaid => {
            tainted.set(true);
            unknown()
        }
    };
    let mut written: BTreeMap<String, Sym> = pre.iter().map(|(name, value)| (name.to_string(), value.clone())).collect();
    written.extend(sets.iter().map(|(name, value)| (name.clone(), num(*value))));
    let mut later: Vec<(String, Option<Sym>)> = Vec::new();
    for (own, value) in after {
        tainted.set(false);
        let mut composed = unknown();
        for (steps, leaf) in value.paths() {
            let taken = steps.iter().fold(Diagram::always(), |all, (var, from, to)| all.and(&within(var, *from, *to)));
            let leaf = match leaf.modelled() {
                Leaf::Num(n) => num(n),
                Leaf::Input(slot) => name_of(slot).map_or_else(unknown, |var| held(var, own)),
                Leaf::Lost => lost(),
                Leaf::Unknown | Leaf::Clock(_) | Leaf::Sighted(_) | Leaf::Screen(..) | Leaf::Either(_) => unknown(),
            };
            composed = taken.select(&leaf, &composed);
        }
        let said = !tainted.get() && composed.leaves().all(|leaf| matches!(leaf, Leaf::Num(_)) || *leaf == KEPT);
        later.push((own.clone(), said.then_some(composed)));
    }
    for (own, value) in later {
        match value {
            Some(value) => {
                unsaid.remove(&own);
                written.insert(own, value);
            }
            None => {
                written.remove(&own);
                unsaid.insert(own);
            }
        }
    }
    let groups = apart(&written).iter().map(pieces_of).filter(|pieces| pieces.iter().any(|p| !p.sets.is_empty())).collect();
    (groups, unsaid.into_iter().collect())
}

type Outcomes = Diagram<Vec<(String, u64)>>;

// A write joins a group only where together they have fewer outcomes than apart: the joint of writes that vary alone
// is their product, a piece per combination, and a list saving a dozen sliders into copies hung the derive on it.
fn apart(written: &BTreeMap<String, Sym>) -> Vec<Outcomes> {
    let mut groups: Vec<(Outcomes, usize, BTreeSet<String>)> = Vec::new();
    for (name, value) in written {
        let alone = with(&Diagram::leaf(Vec::new()), name, value);
        let own = outcomes(&alone).len();
        let reads: BTreeSet<String> = value.support().into_iter().map(str::to_string).collect();
        let joined = groups.iter_mut().filter(|(_, had, read)| own == 1 || *had == 1 || !read.is_disjoint(&reads)).find_map(|(group, had, read)| {
            let both = with(group, name, value);
            let now = outcomes(&both).len();
            (now < *had + own).then(|| {
                (*group, *had) = (both, now);
                read.extend(reads.iter().cloned());
            })
        });
        if joined.is_none() {
            groups.push((alone, own, reads));
        }
    }
    groups.into_iter().map(|(group, ..)| group).collect()
}

fn with(group: &Outcomes, name: &str, value: &Sym) -> Outcomes {
    group.apply(value, |all, leaf| {
        let mut all = all.clone();
        if let Leaf::Num(n) = leaf {
            all.push((name.to_string(), n.to_bits()));
        }
        all
    })
}

fn outcomes(group: &Outcomes) -> Vec<&Vec<(String, u64)>> {
    let mut all: Vec<&Vec<(String, u64)>> = group.leaves().collect();
    all.sort();
    all.dedup();
    all
}

fn pieces_of(group: &Outcomes) -> Vec<Piece> {
    let sets = |outcome: &Vec<(String, u64)>| outcome.iter().map(|(name, bits)| (name.clone(), f64::from_bits(*bits))).collect();
    outcomes(group).into_iter().map(|outcome| Piece { when: group.map(|leaf| leaf == outcome), sets: sets(outcome) }).collect()
}
