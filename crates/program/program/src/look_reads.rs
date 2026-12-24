// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_logic::expr::{self, Expr, Node, Op, Value};

use crate::atoms::{look_test, LookTest, Range};
use crate::Program;

impl Program {
    /// What `atom`, a look's test, reads in each look of the part it is qualified by, else of `entry`'s: none where it is
    /// no such test or the looks do not tell it there.
    pub fn look_reads(&self, atom: &str, entry: impl FnOnce() -> Option<Range>) -> Option<Vec<Option<u32>>> {
        let (register, test, range) = look_test(atom)?;
        let range = range.or_else(entry)?;
        self.looks().told()?;
        match test {
            LookTest::Measure(measured) => self.measured(range, register, measured),
            LookTest::Distance(filter) => {
                if self.picture_atom(&format!("@{filter}")) == Some(Value::Unknown) {
                    return None;
                }
                let dhash = self.picture_filters().iter().find(|one| one.section == filter)?.dhash?;
                self.looks().distances(range, register, dhash)
            }
        }
    }

    /// Whether two looks of a part `condition` is read in answer some test of it apart.
    pub fn told_by_look(&self, condition: Expr) -> bool {
        let (mut slots, mut atoms) = (Vec::new(), Vec::new());
        expr::reads(&self.nodes, condition, &mut slots, &mut atoms);
        atoms.retain(|&atom| look_test(&self.index.atoms[atom]).is_some());
        if atoms.is_empty() {
            return false;
        }
        let entries = self.ranges().into_iter().map(Some).chain([None]);
        entries.into_iter().any(|entry| {
            let reads: Vec<(usize, Vec<Option<u32>>)> = atoms.iter().filter_map(|&atom| Some((atom, self.look_reads(&self.index.atoms[atom], || entry)?))).collect();
            let looks = reads.iter().map(|(_, read)| read.len()).min().unwrap_or(0);
            let at = |look: usize| {
                let mut values = vec![Value::Unknown; self.index.atoms.len()];
                reads.iter().for_each(|(atom, read)| values[*atom] = read[look].map_or(Value::Unknown, |n| Value::Num(f64::from(n))));
                values
            };
            let looks: Vec<Vec<Value>> = (0..looks).map(at).collect();
            apart(&self.nodes, condition, &looks)
        })
    }
}

fn apart(nodes: &[Node], test: Expr, looks: &[Vec<Value>]) -> bool {
    match nodes[test.0 as usize] {
        Node::Binary(Op::And | Op::Or, left, right) => apart(nodes, left, looks) || apart(nodes, right, looks),
        Node::Not(inner) => apart(nodes, inner, looks),
        _ => {
            let mut answers = looks.iter().filter_map(|atoms| expr::eval(nodes, test, &|_| Value::Unknown, atoms).truth());
            answers.next().is_some_and(|one| answers.any(|other| other != one))
        }
    }
}
