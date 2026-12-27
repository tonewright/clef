// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a test partly of unknown state left apart in each cell, kept for the next split by the same test: the same
//! expression over variables no write moved since holds the same, so each arm starts from its own side again.

use fx_hash::FxMap;

use super::expr::{Expr, Node, Op};

/// The cells a split by a test left apart, by the test, and the write that last set each cell.
#[derive(Debug, Default)]
pub struct Forks<V> {
    by: FxMap<Vec<u64>, Vec<Fork<V>>>,
    written: Vec<u64>,
    writes: u64,
    within: Vec<(Vec<u64>, bool)>,
}

/// One cell a split left apart: what each arm left it, and the write the join left it at.
#[derive(Debug)]
pub struct Fork<V> {
    cell: usize,
    taken: V,
    passed: V,
    written: u64,
}

impl<V> Fork<V> {
    /// What the arms of the test's negation leave it.
    pub fn turned(self) -> Self {
        Self { taken: self.passed, passed: self.taken, ..self }
    }
}

impl<V: Clone> Forks<V> {
    /// A write to `cell`, or a take-back of one.
    pub fn wrote(&mut self, cell: usize) {
        if self.written.len() <= cell {
            self.written.resize(cell + 1, 0);
        }
        self.writes += 1;
        self.written[cell] = self.writes;
    }

    /// Forgets every split, where a run starts afresh.
    pub fn clear(&mut self) {
        if !self.by.is_empty() {
            self.by.clear();
        }
        self.within.clear();
    }

    /// Enters the arm of a split by `key` taken where it holds, or the way past it.
    pub fn enter(&mut self, key: Vec<u64>, holds: bool) {
        self.within.push((key, holds));
    }

    /// Leaves the arm last entered, and gives its test back.
    pub fn leave(&mut self) -> Option<Vec<u64>> {
        self.within.pop().map(|(key, _)| key)
    }

    /// Whether the test `key` holds, as an arm the run is within says.
    pub fn known(&self, key: &[u64]) -> Option<bool> {
        self.within.iter().rev().find(|(had, _)| had == key).map(|(_, holds)| *holds)
    }

    fn written(&self, cell: usize) -> u64 {
        self.written.get(cell).copied().unwrap_or(0)
    }

    /// The test `expr` over `nodes` as a key, reading a variable through `cell`, and whether it holds where the key's does:
    /// a test and its negation are one key. None for a test reading any name, whose answer may differ when read again.
    pub fn key(&self, nodes: &[Node], mut expr: Expr, cell: &dyn Fn(u32) -> usize) -> Option<(Vec<u64>, bool)> {
        let (mut key, mut holds) = (Vec::new(), true);
        while let Node::Not(inner) = nodes[expr.0 as usize] {
            (expr, holds) = (inner, !holds);
        }
        let told = match nodes[expr.0 as usize] {
            Node::Binary(Op::Ne, left, right) => {
                holds = !holds;
                key.extend([2, Op::Eq as u64]);
                self.shape(nodes, left, cell, &mut key) && self.shape(nodes, right, cell, &mut key)
            }
            _ => self.shape(nodes, expr, cell, &mut key),
        };
        told.then_some((key, holds))
    }

    fn shape(&self, nodes: &[Node], expr: Expr, cell: &dyn Fn(u32) -> usize, key: &mut Vec<u64>) -> bool {
        let (tag, inner) = match nodes[expr.0 as usize] {
            Node::Atom(_) => return false,
            Node::Num(n) => {
                key.extend([0, n.to_bits()]);
                return true;
            }
            Node::Var(slot) => {
                key.extend([1, cell(slot) as u64, self.written(cell(slot))]);
                return true;
            }
            Node::Binary(op, left, right) => {
                key.extend([2, op as u64]);
                return self.shape(nodes, left, cell, key) && self.shape(nodes, right, cell, key);
            }
            Node::Not(inner) => (u64::MAX, inner),
            Node::Unary(op, inner) => (op as u64, inner),
        };
        key.extend([3, tag]);
        self.shape(nodes, inner, cell, key)
    }

    /// Each cell the last split by `key` left apart that nothing wrote since, with what its taken and passed arms gave it.
    pub fn again(&self, key: &[u64]) -> Vec<(usize, V, V)> {
        let Some(forks) = self.by.get(key) else { return Vec::new() };
        forks.iter().filter(|fork| self.written(fork.cell) == fork.written).map(|fork| (fork.cell, fork.taken.clone(), fork.passed.clone())).collect()
    }

    /// `cell` as a split just joined it from what its two arms gave it.
    pub fn fork(&self, cell: usize, (taken, passed): (V, V)) -> Fork<V> {
        Fork { cell, taken, passed, written: self.written(cell) }
    }

    /// Keeps what a split by `key` left apart, over what an earlier one by it left in the same cells.
    pub fn keep(&mut self, key: Vec<u64>, forks: Vec<Fork<V>>) {
        let kept = self.by.entry(key).or_default();
        kept.retain(|had| forks.iter().all(|fork| fork.cell != had.cell));
        kept.extend(forks);
    }
}
