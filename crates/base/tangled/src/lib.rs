// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The nodes of a graph that reach each other, grouped.

/// The group each node is in, `after` holding the nodes each one goes to: two nodes share a group where each reaches the
/// other, and a group's number is below those of the groups it reaches.
pub fn tangled(after: &[Vec<usize>]) -> Vec<usize> {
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
    use super::tangled;

    #[test]
    fn nodes_that_reach_each_other_share_a_group_numbered_below_those_it_reaches() {
        assert_eq!(tangled(&[vec![], vec![2], vec![1, 0]]), [1, 0, 0]);
        assert_eq!(tangled(&[vec![1], vec![2], vec![]]), [0, 1, 2]);
    }
}
