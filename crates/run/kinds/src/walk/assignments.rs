// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Declared bounds and scale, including writes outside the paths taken at rest.

use xxmi_answer::stated::Assignments;
use super::{Drive, Target, Walk};
use xxmi_logic::expr::{Expr, Node, Op};
use xxmi_program::Stmt;

pub(super) fn flips(nodes: &[Node], slot: usize, value: Expr) -> bool {
    matches!(nodes[value.0 as usize], Node::Binary(Op::Sub, l, r)
        if l.number(nodes) == Some(1.0) && r.variable(nodes) == Some(slot))
}

fn reset(nodes: &[Node], test: Expr, body: &[Stmt]) -> Option<(usize, i32)> {
    let Node::Binary(Op::Gt, l, r) = nodes[test.0 as usize] else { return None };
    let Stmt::Set { slot, value: Some(value), .. } = body.first()? else { return None };
    let top = r.number(nodes)?;
    (l.variable(nodes) == Some(*slot) && value.number(nodes) == Some(0.0)
        && top.fract() == 0.0 && (1.0..crate::DOMAIN as f64).contains(&top)).then_some((*slot, top as i32))
}

impl Walk<'_> {
    pub(in super::super) fn assignments(&self) -> Assignments {
        let program = self.program;
        let scale = |slot: usize| self.targets[slot] == Target::Drives(Some(Drive::MeshScale));
        let keyed = program.keys().iter().any(|key| {
            key.lists.iter().any(|(slot, _)| scale(*slot)) || key.unread.iter().any(|&(slot, _)| scale(slot))
        });
        let nodes = &program.nodes;
        let mut out = Assignments::default();
        let mut bound = |slot: usize, top: i32| {
            let name = &program.index.names[slot];
            if self.map[slot] != u32::MAX {
                let prior = out.menu_limits.entry(name.clone()).or_default();
                *prior = (*prior).max(top);
            }
        };
        let mut ambiguous = keyed;
        let mut bodies = Vec::new();
        for section in &program.sections {
            bodies.push((&section.body, false));
            while let Some((body, guarded)) = bodies.pop() {
                for stmt in body {
                    match stmt {
                        Stmt::If(arms) => {
                            for (test, branch) in arms {
                                if let Some((slot, top)) = test.and_then(|t| reset(nodes, t, branch)) {
                                    bound(slot, top);
                                }
                                bodies.push((branch, true));
                            }
                        }
                        Stmt::Set { slot, value, .. } => {
                            if value.is_some_and(|v| flips(nodes, *slot, v)) {
                                bound(*slot, 1);
                            }
                            if ambiguous || !scale(*slot) {
                                continue;
                            }
                            // The held values describe the end of initialization, not earlier reads in Constants.
                            let number = value.and_then(|v| {
                                if section.kind == xxmi_syntax::SectionKind::Constants {
                                    v.number(nodes)
                                } else {
                                    super::held::number(program, v, self.map, self.held, &self.unknown)
                                }
                            }).map(|n| n as f32).filter(|n| n.is_finite() && *n > 0.0);
                            ambiguous = guarded || number.is_none() || out.mesh_scale.is_some() && out.mesh_scale != number;
                            out.mesh_scale = if ambiguous { None } else { number };
                        }
                        _ => {}
                    }
                }
            }
        }
        out
    }
}
