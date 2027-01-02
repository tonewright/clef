// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The numbers a library's list hands its shaders with a sheet: what the lines before its `run` leave each at.

use std::collections::{BTreeMap, BTreeSet};

use xxmi_answer::texture::{Effect, Given};
use xxmi_framework_table::Framework;
use xxmi_logic::Condition;
use xxmi_program::Role;
use xxmi_syntax::{expr, statement, Context, Document, Expr, Node, Nodes, Optimistic, SectionKind, Span};
use xxmi_texture::roles::Home;

use crate::Handed;

// More than a mod gives one sheet at one run, each case of each number beside each of the others'.
const CASES: usize = 64;

type Ran = (Option<Home>, Effect);

/// Each run of a library's list that hands its shaders numbers, as an ini's lines come to it.
#[derive(Default)]
pub struct Effects {
    ran: Vec<Ran>,
}

/// The name [`Handed`] keeps the sheet named for `role` by, which no variable can have.
pub fn sheet(role: Role) -> String {
    format!("\u{1}{}", role.word())
}

impl Effects {
    /// A `run` of `target` at line `no`, where `within` says when each line of its section runs and `handed` what they assign.
    pub fn run(&mut self, framework: &Framework, (target, no): (&str, usize), home: Option<&Home>, handed: &mut Handed, within: impl Fn(usize) -> Condition) {
        let numbers = framework.numbers(target);
        let Some((library, roles)) = framework.sets(target).filter(|_| !numbers.is_empty()) else { return };
        let whole = within(no);
        for &role in roles {
            let sheet = sheet(role);
            for (resource, when) in handed.held(&sheet, &whole, &within) {
                let Some(resource) = resource.filter(|name| !name.is_empty()) else { continue };
                let mut cases = vec![(Vec::new(), when)];
                for (name, _) in numbers {
                    let spelled = name.rsplit('\\').next().unwrap_or(name);
                    let split = |(had, when): (Vec<(String, String)>, Condition)| {
                        let held = handed.held(name, &when, &within);
                        held.into_iter().map(move |(value, when)| (had.iter().cloned().chain(value.map(|value| (spelled.to_string(), value.to_string()))).collect(), when)).collect::<Vec<_>>()
                    };
                    cases = cases.into_iter().flat_map(split).take(CASES).collect();
                }
                for (numbers, condition) in cases {
                    let numbers = numbers.into_iter().map(|(name, said)| (name, Given { said, rests: None, moves: false })).collect();
                    self.ran.push((home.cloned(), Effect { resource: resource.to_string(), role, library: library.to_string(), components: None, condition, numbers }));
                }
            }
            handed.says(sheet, "", no);
        }
        for (name, left) in numbers {
            if let Some(left) = left {
                handed.says(name.to_string(), &left.to_string(), no);
            }
        }
    }

    /// What the runs handed on, over the parts each reaches: `starts` holds what every ini of the load declares a variable at and
    /// whether one writes it after, and `reaching` the lists each part runs.
    pub fn read(self, (source, document): (&str, &Document), starts: &BTreeMap<String, (f64, bool)>, reaching: &BTreeMap<u32, BTreeSet<String>>) -> Vec<Effect> {
        if self.ran.is_empty() {
            return Vec::new();
        }
        let starts = Starts::of((source, document), starts);
        let mut out: Vec<Effect> = Vec::new();
        for (home, mut effect) in self.ran {
            effect.components = match home {
                Some(Home::Component(id)) => Some(vec![id]),
                Some(Home::List(list)) => Some(reaching.iter().filter(|(_, lists)| lists.contains(&list)).map(|(id, _)| *id).collect::<Vec<_>>()).filter(|parts| !parts.is_empty()),
                None => None,
            };
            effect.numbers.iter_mut().for_each(|(_, given)| *given = starts.given(&given.said));
            let same = |had: &Effect| (&had.resource, had.role, &had.library, &had.numbers) == (&effect.resource, effect.role, &effect.library, &effect.numbers);
            match out.iter_mut().find(|had| same(had) && had.components == effect.components) {
                Some(had) => had.condition = had.condition.or(&effect.condition),
                None => out.push(effect),
            }
        }
        one_of_each(out)
    }
}

// The parts of one sheet lit alike at the same states, as one.
fn one_of_each(each: Vec<Effect>) -> Vec<Effect> {
    let mut out: Vec<Effect> = Vec::new();
    for effect in each {
        let alike = |had: &&mut Effect| had.components.is_some() && effect.components.is_some() && Effect { components: effect.components.clone(), ..(**had).clone() } == effect;
        match out.iter_mut().find(alike).and_then(|had| had.components.as_mut()) {
            Some(parts) => {
                parts.extend(effect.components.into_iter().flatten());
                parts.sort_unstable();
                parts.dedup();
            }
            None => out.push(effect),
        }
    }
    out
}

struct Starts {
    numbers: BTreeMap<String, f64>,
    moved: BTreeSet<String>,
}

impl Starts {
    fn of((source, document): (&str, &Document), elsewhere: &BTreeMap<String, (f64, bool)>) -> Self {
        let spelled = |span: Span| source[span.from as usize..span.to as usize].trim();
        let mut out = Starts { numbers: BTreeMap::new(), moved: written(document, spelled) };
        for (name, value, persist) in statement::declarations(document) {
            let name = spelled(name).to_ascii_lowercase();
            if persist {
                out.moved.insert(name.clone());
            }
            if let Some(number) = value.map_or(Some(0.0), |value| out.worked(spelled(value))) {
                out.numbers.insert(name, number);
            }
        }
        for (name, (number, moved)) in elsewhere {
            let name = format!("${name}");
            if *moved {
                out.moved.insert(name.clone());
            }
            out.numbers.entry(name).or_insert(*number);
        }
        out
    }

    fn given(&self, said: &str) -> Given {
        let mut moves = false;
        let rests = self.read(said, &mut moves);
        Given { said: said.to_string(), rests, moves: moves || rests.is_none() }
    }

    fn worked(&self, said: &str) -> Option<f64> {
        self.read(said, &mut false)
    }

    fn read(&self, said: &str, moves: &mut bool) -> Option<f64> {
        let mut nodes = Nodes::with_capacity(0);
        let root = expr::parse(&Context { source: said.as_bytes(), names: &Optimistic, locals: None }, Span::new(0, said.len()), &mut nodes).ok()?;
        self.eval((&nodes, said), root, moves).map(f64::from).filter(|number| number.is_finite())
    }

    fn eval(&self, (nodes, said): (&Nodes, &str), at: Expr, moves: &mut bool) -> Option<f32> {
        match nodes.get(at) {
            Node::Number { value, .. } => Some(value),
            Node::Variable(span) => {
                let name = said[span.from as usize..span.to as usize].to_ascii_lowercase();
                *moves |= self.moved.contains(&name);
                self.numbers.get(&name).map(|number| *number as f32)
            }
            Node::Unary(op, of) => expr::value::unary(op, self.eval((nodes, said), of, moves)?),
            Node::Binary(op, a, b) => {
                let (a, b) = (self.eval((nodes, said), a, moves), self.eval((nodes, said), b, moves));
                Some(expr::value::binary(op, a?, b?))
            }
            _ => {
                *moves = true;
                None
            }
        }
    }
}

fn written<'s>(document: &Document, spelled: impl Fn(Span) -> &'s str) -> BTreeSet<String> {
    let constants = |line: usize| document.section_at(line as u32).is_some_and(|at| document.sections()[at as usize].kind == SectionKind::Constants);
    let keys = document.lines().iter().enumerate().filter_map(|(no, line)| match line.kind {
        xxmi_syntax::Kind::Entry { key, .. } if !constants(no) => Some(statement::unphased(spelled(key)).trim()),
        _ => None,
    });
    keys.filter(|key| key.starts_with('$')).map(str::to_ascii_lowercase).collect()
}
