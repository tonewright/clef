// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The resources of the mod's own a pixel constant buffer reads, as its lines bind them, and the variables its lines set
//! beside a pass writing one or under a test of a pixel constant buffer.

use xxmi_facts::atoms::{held, Held};
use xxmi_logic::{expr::{reads, Expr, Node}};
use crate::{Lowered, Source, Stmt};
use xxmi_syntax::{slot, Register, Stage};

#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Fed {
    resources: Vec<u32>,
    flags: Vec<usize>,
}

impl Lowered {
    /// Whether a line binds resource `binding` at a pixel constant buffer, itself or through another resource.
    pub fn feeds(&self, binding: u32) -> bool {
        self.fed.resources.contains(&binding)
    }

    /// The variables an arm sets beside a run of a pass that writes a resource it [`feeds`](Self::feeds), or under a
    /// test that reads a pixel constant buffer.
    pub fn fed_flags(&self) -> &[usize] {
        &self.fed.flags
    }
}

pub(crate) fn read(program: &mut Lowered) {
    let resources = resources(program);
    let mut flags = Vec::new();
    if !resources.is_empty() {
        program.sections.iter().for_each(|section| flagged(&section.body, &resources, &mut flags));
    }
    let tested = |expr: Expr| reads_buffer(expr, &program.nodes, &program.index.atoms);
    program.sections.iter().for_each(|section| buffer_tested(&section.body, &tested, &mut flags));
    flags.sort_unstable();
    flags.dedup();
    program.fed = Fed { resources, flags };
}

fn reads_buffer(expr: Expr, nodes: &[Node], atoms: &[String]) -> bool {
    let mut read = Vec::new();
    reads(nodes, expr, &mut Vec::new(), &mut read);
    read.iter().any(|&at| atoms.get(at).and_then(|name| held(name)) == Some(Held::Buffer))
}

fn buffer_tested(body: &[Stmt], tested: &dyn Fn(Expr) -> bool, out: &mut Vec<usize>) {
    for stmt in body {
        let Stmt::If(arms) = stmt else { continue };
        if arms.iter().any(|(condition, _)| condition.is_some_and(tested)) {
            arms.iter().for_each(|(_, inner)| Stmt::each(inner, &mut |stmt| if let Stmt::Set { slot, .. } = stmt { out.push(*slot) }));
        }
        arms.iter().for_each(|(_, inner)| buffer_tested(inner, tested, out));
    }
}

fn resources(program: &Lowered) -> Vec<u32> {
    let bindings = &program.index.bindings;
    let mut into: Vec<bool> = bindings.iter().map(|name| matches!(slot(name), Some((Register::Constants(Stage::Pixel), _)))).collect();
    if !into.contains(&true) {
        return Vec::new();
    }
    let mut pairs = Vec::new();
    program.sections.iter().for_each(|section| bound(&section.body, &mut pairs));
    pairs.retain(|(_, from)| slot(&bindings[*from as usize]).is_none());
    sources(&mut into, &pairs)
}

pub(crate) fn sources(into: &mut [bool], pairs: &[(u32, u32)]) -> Vec<u32> {
    let mut out = Vec::new();
    loop {
        let before = out.len();
        for (to, from) in pairs {
            if into[*to as usize] && !std::mem::replace(&mut into[*from as usize], true) {
                out.push(*from);
            }
        }
        if out.len() == before {
            return out;
        }
    }
}

fn bound(body: &[Stmt], out: &mut Vec<(u32, u32)>) {
    Stmt::each(body, &mut |stmt| {
        if let Stmt::Bind { to, from: Source::Binding(from), .. } = stmt {
            out.push((*to, *from));
        }
    });
}

fn flagged(body: &[Stmt], resources: &[u32], out: &mut Vec<usize>) {
    if body.iter().any(|stmt| matches!(stmt, Stmt::Bind { to, from: Source::Written { .. }, .. } if resources.contains(to))) {
        out.extend(body.iter().filter_map(|stmt| if let Stmt::Set { slot, .. } = stmt { Some(*slot) } else { None }));
    }
    for stmt in body {
        if let Stmt::If(arms) = stmt {
            arms.iter().for_each(|(_, inner)| flagged(inner, resources, out));
        }
    }
}
