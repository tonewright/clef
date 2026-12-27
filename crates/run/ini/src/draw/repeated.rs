// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use xxmi_syntax::{link::registered, statement::{Line, List, Statement}, Binary, Expr, Fate, Node, Nodes, Optimistic, Register, SectionKind, Span, Stage, Unary};

use super::ini::Ini;
use super::lists::{self, Lists, Slotted};
use super::overrides::Override;
use super::walked::{self, Walked};
use super::{texture, ComponentInfo};

#[derive(Default)]
pub(super) struct Reach {
    armed: BTreeSet<String>,
    plain: BTreeSet<String>,
    given_at: BTreeSet<(u32, String)>,
    plain_at: BTreeSet<(u32, String)>,
}

#[derive(Default)]
struct Arms {
    under: BTreeSet<usize>,
    given: BTreeSet<usize>,
    copies: BTreeMap<String, Vec<(usize, Option<u32>, String)>>,
}

pub(super) fn reached(ini: Ini, lists: &Lists<'_>, dressed: &BTreeMap<String, (u32, String)>) -> BTreeMap<u32, Reach> {
    let arms = arms(ini);
    let mut out: BTreeMap<u32, Reach> = BTreeMap::new();
    if arms.under.is_empty() {
        return out;
    }
    for (section, component) in ini.parts.iter().map(|(s, c)| (s, *c)).chain(dressed.iter().map(|(s, (c, _))| (s, *c))) {
        arms.bound(section, false, out.entry(component).or_default());
    }
    let components: Vec<u32> = out.keys().copied().collect();
    for component in components {
        for (list, armed) in walk(lists, component, &arms.under) {
            arms.bound(list, armed, out.entry(component).or_default());
        }
    }
    out
}

impl Arms {
    fn bound(&self, section: &str, armed: bool, into: &mut Reach) {
        for (line, register, resource) in self.copies.get(section).into_iter().flatten() {
            let at = match armed || self.under.contains(line) {
                true => {
                    into.armed.insert(resource.clone());
                    self.given.contains(line).then_some(&mut into.given_at)
                }
                false => {
                    into.plain.insert(resource.clone());
                    Some(&mut into.plain_at)
                }
            };
            at.into_iter().for_each(|at| at.extend(register.map(|register| (register, resource.clone()))));
        }
    }
}

fn walk<'a>(lists: &'a Lists<'_>, component: u32, under: &BTreeSet<usize>) -> BTreeMap<&'a str, bool> {
    let mut out: BTreeMap<&str, bool> = BTreeMap::new();
    let mut ways: Vec<(&str, bool, usize)> = lists.ran_by(component).map(|(list, at)| (list, under.contains(&at), 1)).collect();
    while let Some((list, armed, depth)) = ways.pop() {
        if depth > xxmi_program::DEPTH || out.get(list).is_some_and(|was| !was || armed) {
            continue;
        }
        out.insert(list, armed);
        ways.extend(lists.onward(list).map(|(to, at)| (to, armed || at.is_some_and(|at| under.contains(&at)), depth + 1)));
    }
    out
}

pub(super) type Reached<'a> = (&'a BTreeMap<u32, Reach>, &'a mut BTreeMap<u32, ComponentInfo>);

pub(super) fn state(slots: &mut Slotted, walked: &mut [Walked], files: &BTreeMap<Arc<str>, String>, overrides: &[Override], namespace: Option<&str>, (reached, components): Reached<'_>) {
    let swapped: BTreeSet<&str> = overrides.iter().flat_map(Override::swapped).collect();
    lists::state_bound(slots, walked, files, &swapped, namespace);
    if reached.values().all(|r| r.armed.is_empty()) {
        return;
    }
    let across = |resource: &str| xxmi_program::across(namespace, resource);
    let armed_on = |resource: &str, component: u32| reached.get(&component).is_some_and(|r| r.armed.contains(&across(resource)) && !r.plain.contains(&across(resource)));
    let hashed: BTreeSet<String> = swapped.iter().map(|s| across(s)).collect();
    let mut parts: BTreeMap<String, BTreeSet<u32>> = BTreeMap::new();
    for (resource, at) in slots.iter() {
        parts.entry(resource.clone()).or_default().extend(at.iter().map(|(_, component, _)| *component));
    }
    for call in walked::calls(walked) {
        for (_, resource) in call.bound.iter().flatten().flat_map(|way| &way.registers) {
            resource.iter().for_each(|r| _ = parts.entry(r.clone()).or_default().insert(call.component));
        }
    }
    let elsewhere = |resource: &str, component: u32| {
        let Some(file) = files.get(resource).filter(|_| armed_on(resource, component) && hashed.contains(&across(resource))) else { return false };
        let named = texture::components_in(file);
        if named.is_empty() { parts.get(resource).is_some_and(|on| on.len() > 1) } else { !named.contains(&component) }
    };
    let mut live: BTreeSet<(u32, u32, String)> = BTreeSet::new();
    for (resource, at) in slots.iter() {
        live.extend(at.iter().map(|(slot, component, _)| (*slot, *component, across(resource))));
    }
    let overruled = |resource: &str, slot: u32, component: u32| {
        let resource = across(resource);
        let Some(reach) = reached.get(&component).filter(|_| !hashed.contains(&resource)) else { return false };
        let plain = |other: &String| reach.plain_at.contains(&(slot, other.clone()));
        reach.given_at.contains(&(slot, resource.clone())) && !plain(&resource) && live.iter().any(|(at, on, other)| (*at, *on) == (slot, component) && *other != resource && plain(other))
    };
    for (resource, at) in slots.iter_mut() {
        at.retain(|(slot, component, _)| !elsewhere(resource, *component) && !overruled(resource, *slot, *component));
    }
    for call in walked.iter_mut().map(|one| &mut one.call) {
        let component = call.component;
        for way in call.bound.iter_mut().flatten() {
            way.registers.retain(|(slot, resource)| resource.as_deref().is_none_or(|r| !elsewhere(r, component) && !overruled(r, *slot, component)));
        }
    }
    for (resource, at) in slots.iter().filter(|(resource, _)| hashed.contains(&across(resource))) {
        for (_, component, _) in at {
            let Some(info) = components.get_mut(component) else { continue };
            match armed_on(resource, *component) {
                true => info.armed.insert(resource.clone()),
                false => info.plain.insert(resource.clone()),
            };
        }
    }
}

fn arms(Ini { host, document, namespace, .. }: Ini) -> Arms {
    let source = document.source();
    let lowered = |span: Span| String::from_utf8_lossy(span.of(source)).to_ascii_lowercase();
    let mut out = Arms::default();
    if !document.lines().iter().any(|line| may_test_shader(line.text.of(source))) {
        return out;
    }
    let tags = host.framework().tags().shaders();
    let lists: Vec<(Span, List)> = document.sections().iter().enumerate().filter(|(_, s)| s.fate == Fate::Kept).map(|(at, s)| (s.name, xxmi_syntax::statement::read(document, at as u32, &Optimistic))).collect();
    let mut given = Given::default();
    for key in document.sections().iter().filter(|s| s.fate == Fate::Kept && s.kind == SectionKind::Key) {
        for line in document.lines().get(key.header as usize + 1..key.end as usize).into_iter().flatten() {
            if let xxmi_syntax::Kind::Entry { key, .. } = line.kind {
                given.keyed(lowered(key));
            }
        }
    }
    let mut tested: BTreeSet<usize> = BTreeSet::new();
    for (_, list) in &lists {
        let stages = Tested { nodes: &list.nodes, source, given: None };
        armed_lines(list, (&stages, tags), &lowered, |line, armed| {
            given.note(line.statement, armed, &list.nodes, &lowered);
            if armed {
                tested.insert(line.line as usize);
            }
        });
    }
    for (name, list) in &lists {
        let stages = Tested { nodes: &list.nodes, source, given: Some(&given) };
        let mut copies: Vec<(usize, Option<u32>, String)> = Vec::new();
        armed_lines(list, (&stages, tags), &lowered, |line, armed| {
            if let Statement::Copy { destination, source: from, .. } = line.statement {
                if let Some((Register::Texture(Stage::Pixel), register)) = xxmi_syntax::slot(&lowered(destination)) {
                    copies.push((line.line as usize, register, xxmi_program::across(namespace, &lowered(from))));
                }
            }
            if armed {
                out.under.insert(line.line as usize);
                if !tested.contains(&(line.line as usize)) {
                    out.given.insert(line.line as usize);
                }
            }
        });
        let name = lowered(*name);
        if let Some(space) = namespace {
            out.copies.insert(registered(&name, space), copies.clone());
        }
        out.copies.insert(name, copies);
    }
    out
}

fn armed_lines(list: &List, (stages, tags): (&Tested<'_>, &[f64]), lowered: &dyn Fn(Span) -> String, mut each: impl FnMut(&Line, bool)) {
    let tested = |test: Expr| (stages.arm_of(test, tags), stages.tests(test), stages.pinned(test, lowered) && !stages.tests(test));
    let mut arms: Vec<(bool, bool)> = Vec::new();
    for line in &list.lines {
        match line.statement {
            Statement::If(test) => {
                let (arm, any, own) = tested(test);
                arms.push((arm && !own, any));
            }
            Statement::ElseIf(test) => {
                let (arm, any, own) = tested(test);
                arms.last_mut().into_iter().for_each(|(was, before)| (*was, *before) = (!own && (*before || arm), *before || any));
            }
            Statement::Else => arms.last_mut().into_iter().for_each(|(was, before)| *was = *before),
            Statement::EndIf => _ = arms.pop(),
            _ => {}
        }
        each(line, arms.iter().any(|(arm, _)| *arm));
    }
}

#[derive(Default)]
struct Given {
    values: BTreeMap<String, Values>,
}

#[derive(Default)]
struct Values {
    armed: Vec<f32>,
    plain: Vec<f32>,
    moved: bool,
}

impl Given {
    fn note(&mut self, statement: Statement, armed: bool, nodes: &Nodes, lowered: &dyn Fn(Span) -> String) {
        let (name, value) = match statement {
            Statement::Assign { target, value, .. } => (lowered(target), number(nodes, value)),
            Statement::Global { name, value, .. } => (lowered(name), value.map_or(Some(0.0), |value| lowered(value).trim().parse().ok())),
            Statement::Local { name, .. } => (lowered(name), None),
            _ => return,
        };
        let values = self.values.entry(name).or_default();
        match (value, armed && !matches!(statement, Statement::Global { .. })) {
            (None, _) => values.moved = true,
            (Some(value), true) => values.armed.push(value),
            (Some(value), false) => values.plain.push(value),
        }
    }

    fn keyed(&mut self, name: String) {
        if name.starts_with('$') {
            self.values.entry(name).or_default().moved = true;
        }
    }

    fn only_armed(&self, name: &str, value: f32) -> bool {
        self.values.get(name).is_some_and(|given| !given.moved && given.armed.contains(&value) && !given.plain.contains(&value))
    }
}

fn number(nodes: &Nodes, value: Expr) -> Option<f32> {
    match nodes.get(value) {
        Node::Number { value, .. } => Some(value),
        Node::Unary(Unary::Minus, of) => number(nodes, of).map(|value| -value),
        _ => None,
    }
}

fn may_test_shader(text: &[u8]) -> bool {
    let worded = |at: Option<usize>| at.and_then(|at| text.get(at)).is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$' | b'\\' | b'-'));
    let stage = |at: usize| matches!(text[at].to_ascii_lowercase(), b'p' | b'v') && text[at + 1].eq_ignore_ascii_case(&b's');
    let token = |at: usize| stage(at) && !worded(at.checked_sub(1)) && !worded(Some(at + 2));
    text.get(..2).is_some_and(|head| head.eq_ignore_ascii_case(b"if") || head.eq_ignore_ascii_case(b"el")) && (0..text.len().saturating_sub(1)).any(token)
}

struct Tested<'a> {
    nodes: &'a Nodes,
    source: &'a [u8],
    given: Option<&'a Given>,
}

impl Tested<'_> {
    fn stage(&self, at: Expr) -> bool {
        matches!(self.nodes.get(at), Node::Shader(span) if matches!(span.of(self.source), [b'p' | b'P' | b'v' | b'V', b's' | b'S']))
    }

    fn tests(&self, test: Expr) -> bool {
        match self.nodes.get(test) {
            Node::Shader(_) => self.stage(test),
            Node::Unary(_, of) => self.tests(of),
            Node::Binary(_, a, b) => self.tests(a) || self.tests(b),
            _ => false,
        }
    }

    fn pinned(&self, test: Expr, lowered: &dyn Fn(Span) -> String) -> bool {
        let register = |at: Expr| matches!(self.nodes.get(at), Node::Target(span) if matches!(xxmi_syntax::slot(&lowered(span)), Some((Register::Texture(Stage::Pixel), _))));
        let number = |at: Expr| matches!(self.nodes.get(at), Node::Number { .. });
        match self.nodes.get(test) {
            Node::Binary(Binary::And, a, b) => self.pinned(a, lowered) || self.pinned(b, lowered),
            Node::Binary(Binary::Or, a, b) => self.pinned(a, lowered) && self.pinned(b, lowered),
            Node::Binary(Binary::Eq, a, b) => (register(a) && number(b)) || (register(b) && number(a)),
            _ => false,
        }
    }

    fn given_armed(&self, variable: Expr, value: Expr) -> bool {
        let (Some(given), Node::Variable(name), Some(value)) = (self.given, self.nodes.get(variable), number(self.nodes, value)) else { return false };
        given.only_armed(&String::from_utf8_lossy(name.of(self.source)).to_ascii_lowercase(), value)
    }

    fn arm_of(&self, test: Expr, tags: &[f64]) -> bool {
        let tagged = |shader: Expr, value: Expr| self.stage(shader) && matches!(self.nodes.get(value), Node::Number { value, .. } if tags.iter().any(|tag| *tag as f32 == value));
        match self.nodes.get(test) {
            Node::Binary(Binary::Eq, a, b) if tagged(a, b) || tagged(b, a) => false,
            Node::Binary(Binary::Eq, a, b) if self.given_armed(a, b) || self.given_armed(b, a) => true,
            Node::Shader(_) => self.stage(test),
            Node::Unary(_, of) => self.arm_of(of, tags),
            Node::Binary(_, a, b) => self.arm_of(a, tags) || self.arm_of(b, tags),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests;
