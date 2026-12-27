// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The one order a loader's branches draw a part's objects in, each branch reaching them in its own.

use std::cmp::Reverse;
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, BinaryHeap, HashMap};
use std::hash::{Hash, Hasher};

use xxmi_logic::{Condition, Together};

/// The objects in the order they draw: `parts` holds each object's part, `reached` every sighting of one in the
/// order the walk reaches it, with the condition it is drawn under. An object goes before another of its part wherever one frame
/// reaches it first, objects sighted in both orders go together, and ties keep the order first seen.
pub fn ordered(parts: &[u32], reached: &[(usize, Condition)]) -> Vec<usize> {
    let count = parts.len();
    let mut after: Vec<Vec<usize>> = vec![Vec::new(); count];
    let mut sightings: BTreeMap<u32, Vec<(usize, &Condition)>> = BTreeMap::new();
    for (at, when) in reached {
        sightings.entry(parts[*at]).or_default().push((*at, when));
    }
    let mut placed = vec![usize::MAX; count];
    for reached in sightings.into_values() {
        let (mut seen, conditions) = told_apart(&reached);
        let mut first: HashMap<(usize, usize), usize> = HashMap::new();
        let mut last: HashMap<(usize, usize), usize> = HashMap::new();
        for (at, &sighting) in seen.iter().enumerate() {
            first.entry(sighting).or_insert(at);
            last.insert(sighting, at);
        }
        let mut at = 0;
        seen.retain(|sighting| {
            at += 1;
            first[sighting] == at - 1 || last[sighting] == at - 1
        });
        let together = Together::of(conditions.iter().map(|when| when.meaning()).collect());
        let mut met: Vec<Vec<Option<bool>>> = (1..=conditions.len()).map(|ids| vec![None; ids]).collect();
        let mut by_object: Vec<usize> = (0..seen.len()).collect();
        by_object.sort_by_key(|&i| seen[i].0);
        for i in by_object {
            let (from, a) = seen[i];
            for &(to, b) in &seen[i + 1..] {
                if to == from || placed[to] == from {
                    continue;
                }
                let (low, high) = (a.min(b), a.max(b));
                if *met[high][low].get_or_insert_with(|| together.meet(low, high)) {
                    after[from].push(to);
                    placed[to] = from;
                }
            }
        }
    }
    let group = tangled(&after);
    let groups = group.iter().max().map_or(0, |last| last + 1);
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); groups];
    (0..count).for_each(|at| members[group[at]].push(at));
    let mut later: Vec<Vec<usize>> = vec![Vec::new(); groups];
    for (from, tos) in after.iter().enumerate() {
        later[group[from]].extend(tos.iter().map(|&to| group[to]).filter(|&to| to != group[from]));
    }
    let mut before = vec![0usize; groups];
    later.iter().flatten().for_each(|&to| before[to] += 1);
    let mut ready: BinaryHeap<Reverse<(usize, usize)>> = (0..groups).filter(|&g| before[g] == 0).map(|g| Reverse((members[g][0], g))).collect();
    let mut out = Vec::with_capacity(count);
    while let Some(Reverse((_, g))) = ready.pop() {
        out.extend(&members[g]);
        for &to in &later[g] {
            before[to] -= 1;
            if before[to] == 0 {
                ready.push(Reverse((members[to][0], to)));
            }
        }
    }
    out
}

fn told_apart<'a>(reached: &[(usize, &'a Condition)]) -> (Vec<(usize, usize)>, Vec<&'a Condition>) {
    let mut ids: HashMap<u64, Vec<usize>> = HashMap::new();
    let mut conditions: Vec<&Condition> = Vec::new();
    let seen = reached.iter().map(|&(at, when)| {
        let mut hashed = DefaultHasher::new();
        when.hash(&mut hashed);
        let alike = ids.entry(hashed.finish()).or_default();
        let id = alike.iter().copied().find(|&id| conditions[id] == when).unwrap_or_else(|| {
            conditions.push(when);
            alike.push(conditions.len() - 1);
            conditions.len() - 1
        });
        (at, id)
    });
    (seen.collect(), conditions)
}

fn tangled(after: &[Vec<usize>]) -> Vec<usize> {
    let count = after.len();
    let (mut finished, mut seen) = (Vec::with_capacity(count), vec![false; count]);
    for start in 0..count {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut stack = vec![(start, 0usize)];
        while let Some(top) = stack.len().checked_sub(1) {
            let (at, next) = stack[top];
            match after[at].get(next) {
                Some(&to) => {
                    stack[top].1 += 1;
                    if !seen[to] {
                        seen[to] = true;
                        stack.push((to, 0));
                    }
                }
                None => {
                    finished.push(at);
                    stack.pop();
                }
            }
        }
    }
    let mut before: Vec<Vec<usize>> = vec![Vec::new(); count];
    for (from, tos) in after.iter().enumerate() {
        tos.iter().for_each(|&to| before[to].push(from));
    }
    let (mut group, mut groups) = (vec![usize::MAX; count], 0);
    for &start in finished.iter().rev() {
        if group[start] != usize::MAX {
            continue;
        }
        group[start] = groups;
        let mut stack = vec![start];
        while let Some(at) = stack.pop() {
            for &from in &before[at] {
                if group[from] == usize::MAX {
                    group[from] = groups;
                    stack.push(from);
                }
            }
        }
        groups += 1;
    }
    group
}

#[cfg(test)]
mod tests {
    use xxmi_logic::Condition;

    use super::ordered;

    #[test]
    fn an_object_reached_on_both_sides_of_another_goes_together_with_it_and_not_before_it() {
        let reached = |order: &[usize]| order.iter().map(|&at| (at, Condition::always())).collect::<Vec<_>>();
        assert_eq!(ordered(&[0, 0], &reached(&[1, 0])), [1, 0]);
        assert_eq!(ordered(&[0, 0], &reached(&[1, 0, 1])), [0, 1]);
        assert_eq!(ordered(&[0, 1], &reached(&[1, 0])), [0, 1], "parts of their own");
    }
}
