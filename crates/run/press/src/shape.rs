// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeSet;
use std::fmt::Write as _;

use xxmi_program::{Program, Stmt, DEPTH};
use xxmi_cycle::entry_at;
use xxmi_logic::{expr::{Expr, Node}, Spent};

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Shape {
    pub(crate) text: String,
    pub(crate) vars: Vec<String>,
    pub(crate) writes: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entered {
    pub(crate) event: String,
    pub(crate) whole: String,
    pub(crate) shape: Shape,
}

// What a word spelled weighs beside one read, as all that is spelled is held at once.
const SPELLED: usize = 512;

pub(crate) fn key_shapes(program: &Program) -> Vec<Shape> {
    let spent = Spent::default();
    program
        .keys()
        .iter()
        .map(|key| {
            let mut s = Spelling::new(program, &spent);
            let chord = |list: &[String]| {
                let mut chords: Vec<String> = list.iter().map(|k| words(k)).collect();
                chords.sort();
                chords.join("|")
            };
            let _ = write!(s.text, "key {} back {} {:?} wrap {} smart {}", chord(&key.keys), chord(&key.back), key.kind, key.wrap, key.smart);
            for at in 0..key.positions() {
                s.text.push_str(" @");
                if let Some(condition) = entry_at(&key.conditions, at).flatten() {
                    s.text.push_str(" if ");
                    s.expr(condition);
                }
                let mut sets: Vec<(usize, f64)> = key.lists.iter().filter_map(|(slot, values)| Some((*slot, entry_at(values, at)?))).collect();
                sets.sort_by(|a, b| program.index.names[a.0].cmp(&program.index.names[b.0]));
                for (slot, value) in sets {
                    s.text.push_str(" set ");
                    s.written(slot);
                    let _ = write!(s.text, "={:x}", value.to_bits());
                }
                if let Some(to) = entry_at(&key.runs, at).flatten() {
                    s.text.push_str(" run ");
                    s.section(to, 0);
                } else if let Some(target) = entry_at(&key.away, at).flatten() {
                    let _ = write!(s.text, " run {target}");
                }
            }
            s.done()
        })
        .collect()
}

pub(crate) fn entered(program: &Program, wanted: &dyn Fn(&str) -> bool) -> Vec<Entered> {
    let (mut out, spent) = (Vec::new(), Spent::default());
    for (at, section) in program.sections.iter().enumerate() {
        let event = match section.name.as_str() {
            "constants" | "present" => section.name.clone(),
            _ => match &section.matched {
                Some(matched) => matched.clone(),
                None => continue,
            },
        };
        let whole = section.matched_whole().unwrap_or_else(|| event.clone());
        let mut written: Vec<usize> = Vec::new();
        written_in(program, &section.body, 0, (&mut written, &mut BTreeSet::default()));
        for slot in written.into_iter().filter(|&slot| wanted(&program.index.names[slot])) {
            let mut s = Spelling::new(program, &spent);
            s.only = Some(slot);
            s.section(at, 0);
            out.push(Entered { event: event.clone(), whole: whole.clone(), shape: s.done() });
        }
    }
    out
}

fn written_in(program: &Program, body: &[Stmt], depth: usize, (out, walked): (&mut Vec<usize>, &mut BTreeSet<(usize, usize)>)) {
    for stmt in body {
        match stmt {
            Stmt::If(arms) => arms.iter().for_each(|(_, inner)| written_in(program, inner, depth, (out, walked))),
            Stmt::Set { slot, .. } if *slot < program.index.names.len() && !out.contains(slot) => out.push(*slot),
            Stmt::Run { to: Some(to), .. } if depth < DEPTH && walked.insert((*to, depth)) => written_in(program, &program.sections[*to].body, depth + 1, (out, walked)),
            _ => {}
        }
    }
}

fn writes_in((program, spent): (&Program, &Spent), body: &[Stmt], slot: usize, depth: usize) -> bool {
    spent.statement();
    spent.took(body.len());
    body.iter().any(|stmt| match stmt {
        Stmt::If(arms) => arms.iter().any(|(_, inner)| writes_in((program, spent), inner, slot, depth)),
        Stmt::Set { slot: written, .. } => *written == slot,
        Stmt::Run { to: Some(to), .. } => depth < DEPTH && writes_in((program, spent), &program.sections[*to].body, slot, depth + 1),
        _ => false,
    })
}

fn words(chord: &str) -> String {
    let mut words: Vec<String> = chord.split_whitespace().map(|w| w.to_ascii_lowercase()).filter(|w| w.starts_with("no_")).collect();
    words.sort();
    match key_chord::xxmi::of_ini(chord) {
        Some(key) => format!("{} {}", key_chord::printed(&key), words.join(" ")),
        None => chord.split_whitespace().map(|w| w.to_ascii_lowercase()).collect::<Vec<_>>().join(" "),
    }
}

struct Spelling<'a> {
    program: &'a Program,
    text: String,
    vars: Vec<String>,
    writes: Vec<usize>,
    only: Option<usize>,
    spent: &'a Spent,
}

impl<'a> Spelling<'a> {
    fn new(program: &'a Program, spent: &'a Spent) -> Self {
        Self { program, text: String::new(), vars: Vec::new(), writes: Vec::new(), only: None, spent }
    }

    fn kept(&self, stmt: &Stmt, depth: usize) -> bool {
        self.only.is_none_or(|slot| writes_in((self.program, self.spent), std::slice::from_ref(stmt), slot, depth))
    }

    fn done(mut self) -> Shape {
        self.writes.sort_unstable();
        self.writes.dedup();
        Shape { text: self.text, vars: self.vars, writes: self.writes }
    }

    fn var(&mut self, slot: usize) -> usize {
        let name = &self.program.index.names[slot];
        let at = self.vars.iter().position(|v| v == name).unwrap_or_else(|| {
            self.vars.push(name.clone());
            self.vars.len() - 1
        });
        let _ = write!(self.text, "${at}");
        at
    }

    fn written(&mut self, slot: usize) {
        let at = self.var(slot);
        self.writes.push(at);
    }

    fn section(&mut self, at: usize, depth: usize) {
        if depth > DEPTH {
            self.text.push_str("deep");
            return;
        }
        self.text.push('{');
        for stmt in &self.program.sections[at].body {
            if self.kept(stmt, depth) {
                self.stmt(stmt, depth);
            }
        }
        self.text.push('}');
    }

    fn stmt(&mut self, stmt: &Stmt, depth: usize) {
        self.spent.took(SPELLED);
        match stmt {
            Stmt::If(arms) => {
                self.text.push_str(" if[");
                for (condition, body) in arms {
                    match condition {
                        Some(condition) => self.expr(*condition),
                        None => self.text.push_str("else"),
                    }
                    self.text.push(':');
                    for one in body {
                        if self.kept(one, depth) {
                            self.stmt(one, depth);
                        }
                    }
                    self.text.push(';');
                }
                self.text.push(']');
            }
            Stmt::Set { slot, value, post, .. } => {
                self.text.push_str(if *post { " post " } else { " " });
                self.written(*slot);
                self.text.push('=');
                match value {
                    Some(value) => self.expr(*value),
                    None => self.text.push('?'),
                }
            }
            Stmt::Run { to, post, split, .. } => {
                self.text.push_str(match (*post, *split) {
                    (true, _) => " post run",
                    (false, true) => " run",
                    (false, false) => " pre run",
                });
                match to {
                    Some(to) => self.section(*to, depth + 1),
                    None => self.text.push('?'),
                }
            }
            Stmt::Line { .. } | Stmt::Dispatch { .. } | Stmt::Bind { .. } | Stmt::Picture { .. } | Stmt::Snapshot { .. } | Stmt::Check { .. } => {}
        }
    }

    fn expr(&mut self, expr: Expr) {
        self.spent.took(SPELLED);
        match self.program.nodes[expr.0 as usize] {
            Node::Num(n) => {
                let _ = write!(self.text, "{:x}", n.to_bits());
            }
            Node::Var(slot) => {
                self.var(slot as usize);
            }
            Node::Atom(slot) => {
                let _ = write!(self.text, "#{}", self.program.index.atoms[slot as usize]);
            }
            Node::Not(inner) => self.unary("!", inner),
            Node::Neg(inner) => self.unary("-", inner),
            Node::Unary(op, inner) => self.unary(&format!("{op:?}"), inner),
            Node::Binary(op, left, right) => {
                let _ = write!(self.text, "({op:?} ");
                self.expr(left);
                self.text.push(' ');
                self.expr(right);
                self.text.push(')');
            }
        }
    }

    fn unary(&mut self, op: &str, inner: Expr) {
        let _ = write!(self.text, "({op} ");
        self.expr(inner);
        self.text.push(')');
    }
}

#[cfg(test)]
mod tests;
