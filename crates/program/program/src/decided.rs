// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The variables a check decides for the draw that checks: written by the sections a check
//! runs, written and read where an override that checks runs, and neither read nor written anywhere else, so the run
//! computes them rather than holding them as detected. A flag the draw never sets itself is state a texture latches,
//! read at what it holds while drawn, and one `[Present]` resets is detection's, as an ultimate's is. One such draws
//! alone write, at more than one number, is told only in the draw.

use fx_hash::FxSet;

use crate::expr;
use crate::{Program, Stmt, DEPTH};

#[derive(Default)]
pub(crate) struct Decided {
    pub(crate) own: Vec<bool>,
    pub(crate) elsewhere: Vec<bool>,
    pub(crate) drawn: Vec<bool>,
}

pub(crate) fn decided(program: &Program, sections: &[usize]) -> Decided {
    let slots = program.index.names.len();
    let mut elsewhere = vec![false; slots];
    if sections.is_empty() {
        for section in &program.sections {
            reads(program, &section.body, &mut elsewhere);
            writes(&section.body, &mut elsewhere);
        }
        pressed(program, &mut elsewhere);
        return Decided { own: vec![false; slots], elsewhere, drawn: vec![false; slots] };
    }
    let (mut written, mut read_in, mut set_in, mut computed) = (vec![false; slots], vec![false; slots], vec![false; slots], vec![false; slots]);
    let mut numbers: Vec<Option<f64>> = vec![None; slots];
    let mut varied = vec![false; slots];
    let run: FxSet<usize> = sections.iter().copied().collect();
    let (mut inside, mut outside, mut within) = (vec![false; program.sections.len()], vec![false; program.sections.len()], vec![false; program.sections.len()]);
    for &at in sections {
        reach(program, at, &mut within, 0);
    }
    let keys = program.keys().iter().flat_map(|key| key.runs.iter().flatten().copied());
    for root in program.overrides().map(|(at, _)| at).chain(program.section("present")).chain(keys) {
        if !run.contains(&root) {
            reach(program, root, if checks(program, &program.sections[root].body, 0) { &mut inside } else { &mut outside }, 0);
        }
    }
    for (at, section) in program.sections.iter().enumerate() {
        calculated(program, &section.body, &mut computed);
        if within[at] {
            writes(&section.body, &mut written);
        }
        if run.contains(&at) {
            continue;
        }
        if outside[at] {
            reads(program, &section.body, &mut elsewhere);
            writes(&section.body, &mut elsewhere);
        }
        if inside[at] {
            reads(program, &section.body, &mut read_in);
            writes(&section.body, &mut set_in);
            numbered(program, &section.body, &mut |slot, number| varied[slot] |= *numbers[slot].get_or_insert(number) != number);
        }
        let detects = section.kind.is_override() && !section.geometry;
        if detects {
            writes(&section.body, &mut elsewhere);
        }
    }
    pressed(program, &mut elsewhere);
    let own = (0..slots).map(|slot| written[slot] && read_in[slot] && set_in[slot] && !computed[slot]).collect();
    let drawn = (0..slots).map(|slot| varied[slot] && !computed[slot] && !elsewhere[slot]).collect();
    Decided { own, elsewhere, drawn }
}

fn pressed(program: &Program, out: &mut [bool]) {
    for key in program.keys() {
        key.conditions.iter().flatten().for_each(|condition| read(program, *condition, out));
        key.lists.iter().map(|(slot, _)| slot).chain(&key.unread).for_each(|slot| out[*slot] = true);
    }
}

fn numbered(program: &Program, body: &[Stmt], out: &mut dyn FnMut(usize, f64)) {
    for stmt in body {
        match stmt {
            Stmt::If(arms) => arms.iter().for_each(|(_, inner)| numbered(program, inner, out)),
            Stmt::Set { slot, value: Some(value), .. } => value.number(&program.nodes).into_iter().for_each(|number| out(*slot, number)),
            _ => {}
        }
    }
}

fn calculated(program: &Program, body: &[Stmt], out: &mut [bool]) {
    for stmt in body {
        match stmt {
            Stmt::If(arms) => arms.iter().for_each(|(_, inner)| calculated(program, inner, out)),
            Stmt::Set { slot, value, .. } if value.is_none_or(|value| value.number(&program.nodes).is_none()) => out[*slot] = true,
            _ => {}
        }
    }
}

fn checks(program: &Program, body: &[Stmt], depth: usize) -> bool {
    body.iter().any(|stmt| match stmt {
        Stmt::If(arms) => arms.iter().any(|(_, inner)| checks(program, inner, depth)),
        Stmt::Check { .. } => true,
        Stmt::Run { to: Some(at), .. } => depth < DEPTH && checks(program, &program.sections[*at].body, depth + 1),
        _ => false,
    })
}

fn reach(program: &Program, at: usize, seen: &mut [bool], depth: usize) {
    if seen[at] || depth > DEPTH {
        return;
    }
    seen[at] = true;
    calls(program, &program.sections[at].body, seen, depth);
}

fn calls(program: &Program, body: &[Stmt], seen: &mut [bool], depth: usize) {
    for stmt in body {
        match stmt {
            Stmt::If(arms) => arms.iter().for_each(|(_, inner)| calls(program, inner, seen, depth)),
            Stmt::Run { to: Some(at), .. } => reach(program, *at, seen, depth + 1),
            _ => {}
        }
    }
}

fn writes(body: &[Stmt], out: &mut [bool]) {
    written(body, &mut |slot| out[slot] = true);
}

fn reads(program: &Program, body: &[Stmt], out: &mut [bool]) {
    for stmt in body {
        match stmt {
            Stmt::If(arms) => {
                for (condition, inner) in arms {
                    if let Some(condition) = condition {
                        read(program, *condition, out);
                    }
                    reads(program, inner, out);
                }
            }
            Stmt::Set { value: Some(value), .. } => read(program, *value, out),
            _ => {}
        }
    }
}

fn read(program: &Program, at: expr::Expr, out: &mut [bool]) {
    for slot in read_by(program, at) {
        if let Some(read) = out.get_mut(slot) {
            *read = true;
        }
    }
}

fn read_by(program: &Program, at: expr::Expr) -> Vec<usize> {
    let (mut slots, mut atoms) = (Vec::new(), Vec::new());
    expr::reads(&program.nodes, at, &mut slots, &mut atoms);
    slots
}

/// Whether `body` binds `this`, in it or in a list it runs, under a test of a variable `of` holds.
pub(crate) fn swaps_under(program: &Program, body: &[Stmt], of: &dyn Fn(usize) -> bool, (under, depth): (bool, usize)) -> bool {
    body.iter().any(|stmt| match stmt {
        Stmt::If(arms) => {
            let mut under = under;
            arms.iter().any(|(condition, inner)| {
                under |= condition.is_some_and(|condition| read_by(program, condition).into_iter().any(of));
                swaps_under(program, inner, of, (under, depth))
            })
        }
        Stmt::Bind { to, .. } => under && program.index.this == Some(*to),
        Stmt::Run { to: Some(at), .. } => depth < DEPTH && swaps_under(program, &program.sections[*at].body, of, (under, depth + 1)),
        _ => false,
    })
}

/// Each slot a statement of `body` may write, on any way through it, handed to `out`.
pub fn written(body: &[Stmt], out: &mut dyn FnMut(usize)) {
    for stmt in body {
        match stmt {
            Stmt::Set { slot, .. } => out(*slot),
            Stmt::If(arms) => arms.iter().for_each(|(_, body)| written(body, out)),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::written;
    use crate::Program;

    #[test]
    fn every_slot_a_body_may_write_is_handed_on() {
        let program = Program::read("[Present]\n$a = 1\nif $c == 1\n$b = 1\nendif\n");
        let mut slots = Vec::new();
        written(&program.sections[0].body, &mut |slot| slots.push(program.index.names[slot].clone()));
        assert_eq!(slots, ["a", "b"]);
    }
}
