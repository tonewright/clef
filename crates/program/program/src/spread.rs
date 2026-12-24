// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a run of every section comes to, by its statements and what their expressions are written with, every list it runs
//! counted each time: lists that each run the next twice are few lines and more work than any machine finishes.

use xxmi_logic::{expr, give_up, STATEMENTS};

use crate::{Program, Stmt, DEPTH};

pub(crate) fn bounded(program: &Program) {
    let size = |expr: &Option<expr::Expr>| expr.map_or(0, |expr| expr::size(&program.nodes, expr));
    let bodies: Vec<(usize, Vec<usize>)> = program.sections.iter().map(|section| {
        let (mut own, mut runs) = (0, Vec::new());
        Stmt::each(&section.body, &mut |stmt| {
            own += 1 + match stmt {
                Stmt::If(arms) => arms.iter().map(|(condition, _)| size(condition)).sum(),
                Stmt::Set { value, .. } => size(value),
                _ => 0,
            };
            runs.extend(if let Stmt::Run { to: Some(to), .. } = stmt { Some(*to) } else { None });
        });
        (own, runs)
    }).collect();
    let mut come: Vec<usize> = vec![0; bodies.len()];
    for _ in 0..=DEPTH {
        come = bodies.iter().map(|(own, runs)| runs.iter().fold(*own, |all, &to| all.saturating_add(come[to]))).collect();
    }
    let all = come.iter().fold(0, |all: usize, &one| all.saturating_add(one));
    if all > STATEMENTS {
        give_up();
    }
}
