// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::cell::OnceCell;

use fx_hash::FxSet;
use xxmi_program::{Program, Stmt};
use xxmi_logic::expr::{self, Expr, Value};

pub(super) struct Arm<'a> {
    condition: Expr,
    body: &'a [Stmt],
    seen: OnceCell<Seen>,
}

struct Seen {
    read: Vec<usize>,
    written: FxSet<usize>,
    runs: bool,
}

impl<'a> Arm<'a> {
    pub(super) fn new(condition: Expr, body: &'a [Stmt]) -> Self {
        Self { condition, body, seen: OnceCell::new() }
    }

    // A condition says nothing of what a copy reads where its arm may write it before the copy: by a line of its own,
    // a list of its ini it runs, or a section another ini holds or a `checktextureoverride` runs.
    fn holds_still(&self, program: &Program, slot: usize) -> bool {
        let seen = self.seen.get_or_init(|| {
            let mut seen = Seen { read: Vec::new(), written: FxSet::default(), runs: false };
            expr::reads(&program.nodes, self.condition, &mut seen.read, &mut Vec::new());
            writes(program, self.body, &mut seen, &mut FxSet::default());
            seen
        });
        !seen.runs && seen.read.contains(&slot) && !seen.written.contains(&slot)
    }
}

fn writes(program: &Program, body: &[Stmt], seen: &mut Seen, entered: &mut FxSet<usize>) {
    Stmt::each(body, &mut |stmt| match stmt {
        Stmt::Run { to: Some(at), .. } => {
            if entered.insert(*at) {
                writes(program, &program.sections[*at].body, seen, entered);
            }
        }
        Stmt::Run { .. } | Stmt::Check { .. } => seen.runs = true,
        Stmt::Set { slot, .. } => _ = seen.written.insert(*slot),
        _ => {}
    });
}

#[derive(Clone)]
pub(crate) struct Take {
    pub(crate) from: u32,
    program: usize,
    slot: usize,
    under: Vec<Expr>,
}

impl Take {
    pub(super) fn new(from: u32, (program, at): (usize, &Program), slot: usize, arms: &[Arm]) -> Self {
        let under = arms.iter().filter(|arm| arm.holds_still(at, slot)).map(|arm| arm.condition).collect();
        Self { from, program, slot, under }
    }

    pub(crate) fn passes(&self, programs: &[&Program], unknown: &[Value], value: f64) -> bool {
        let nodes = &programs[self.program].nodes;
        let source = |slot| if slot == self.slot { Value::Num(value) } else { Value::Unknown };
        self.under.iter().all(|&condition| expr::eval(nodes, condition, &source, unknown).truth() != Some(false))
    }
}
