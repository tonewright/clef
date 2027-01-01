// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A load set cut down to the lines that can move a few variables, so a replay asked of those alone runs no others.

use xxmi_logic::expr::{self, Expr};
use xxmi_program::{Program, Stmt};

use super::flow::{Flow, Inis};

/// `inis` with only what can move `names` while the game's textures are not named, so a texture check runs no section;
/// `None` where that reads what a line binds, which the flow does not follow.
pub(super) fn trimmed(inis: Inis<'_>, flow: &Flow, names: &[u32]) -> Option<Vec<Program>> {
    let leads = flow.leading(names);
    let keep = |p: usize, stmt: &Stmt| match stmt {
        Stmt::Set { slot, .. } => leads[flow.slot((p, *slot)) as usize],
        Stmt::Run { to, id, .. } => inis.reach[p].run(p, *to, *id).is_some_and(|there| leads[flow.section(there) as usize]),
        _ => false,
    };
    let made: Vec<Program> = inis.programs.iter().enumerate().map(|(p, program)| program.trimmed(&|stmt| keep(p, stmt))).collect();
    (!made.iter().any(reads_bound)).then_some(made)
}

fn reads_bound(program: &Program) -> bool {
    let reads = |expr: Expr| {
        let (mut slots, mut atoms) = (Vec::new(), Vec::new());
        expr::reads(&program.nodes, expr, &mut slots, &mut atoms);
        atoms.into_iter().any(|atom| program.index.resources[atom].is_some())
    };
    let mut found = false;
    let mut visit = |stmt: &Stmt| match stmt {
        Stmt::If(arms) => found |= arms.iter().filter_map(|(condition, _)| *condition).any(reads),
        Stmt::Set { value, .. } => found |= value.is_some_and(reads),
        _ => {}
    };
    program.sections.iter().for_each(|section| Stmt::each(&section.body, &mut visit));
    found
}
