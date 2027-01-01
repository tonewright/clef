// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use super::{Lowered, Program, Stmt};

impl Program {
    /// This program with only the statements `keep` takes, and of its `if`s those an arm of which still holds one. Its
    /// sections, names and ids stay as they are.
    pub fn trimmed(&self, keep: &dyn Fn(&Stmt) -> bool) -> Program {
        let mut made = Lowered::clone(&self.lowered);
        made.sections.iter_mut().for_each(|section| trim(&mut section.body, keep));
        Program { lowered: Arc::new(made), seen: self.seen.clone() }
    }
}

fn trim(body: &mut Vec<Stmt>, keep: &dyn Fn(&Stmt) -> bool) {
    body.retain_mut(|stmt| match stmt {
        Stmt::If(arms) => {
            arms.iter_mut().for_each(|(_, body)| trim(body, keep));
            let held = arms.iter().rposition(|(_, body)| !body.is_empty()).map_or(0, |last| last + 1);
            arms.truncate(held);
            held > 0
        }
        other => keep(other),
    });
}
