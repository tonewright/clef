// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_syntax::Document;

use xxmi_logic::expr::Node;
use super::program::{Program, Section, Source, Stmt};

pub(crate) fn instances(sections: &[Section], nodes: &[Node], (atoms, bindings): (&[String], &[String]), slots: usize) -> Vec<bool> {
    crate::identities::held_by(sections, nodes, (slots, &[]), |node| matches!(node, Node::Atom(atom) if crate::identities::reads_slot(&atoms[*atom as usize], bindings)))
}

fn instance(name: &str, program: &Program, is: &[bool]) -> bool {
    let own = |held: &str| held == name || held.rsplit(['\\', '\u{1}']).next() == Some(name);
    let mut slots = program.index.names.iter().enumerate().filter(|(_, held)| own(held)).peekable();
    slots.peek().is_some() && slots.all(|(slot, _)| is[slot])
}

fn indexed<'b>(binding: &'b str, (program, document): (&Program, &Document), (is, pools): (&[bool], &[String])) -> Option<&'b str> {
    let (pool, index) = xxmi_syntax::pool_slot(binding)?;
    let name = index.strip_prefix('$')?;
    let held = match xxmi_syntax::pool_slot(name) {
        Some((of, _)) => pools.iter().any(|had| had.eq_ignore_ascii_case(of)),
        None => instance(name, program, is),
    };
    (held && document.section_named(pool.as_bytes()).is_some()).then_some(pool)
}

pub(crate) fn pooled(program: &mut Program, document: &Document) {
    let is = instances(&program.sections, &program.nodes, (&program.index.atoms, &program.index.bindings), program.index.names.len());
    let named: Vec<(usize, String)> = program.index.bindings.iter().enumerate().filter_map(|(at, binding)| Some((at, indexed(binding, (program, document), (&is, &program.index.instance_pools))?.to_string()))).collect();
    if !named.is_empty() {
        let index = std::sync::Arc::make_mut(&mut program.index);
        for (at, pool) in &named {
            let written = std::mem::replace(&mut index.bindings[*at], pool.clone());
            index.pooled.push((written, pool.clone()));
        }
        let one: Vec<(u32, u32)> = named.iter().filter_map(|(at, pool)| Some((*at as u32, index.bindings.iter().position(|had| had == pool)? as u32))).filter(|(at, first)| at != first).collect();
        if !one.is_empty() {
            program.sections.iter_mut().for_each(|section| slots_as_one(&mut section.body, &one));
        }
    }
    copied(program);
}

fn copied(program: &mut Program) {
    let index = std::sync::Arc::clone(&program.index);
    let name = |at: u32| index.bindings.get(at as usize).map_or("", String::as_str);
    let pool = |at: u32| xxmi_syntax::pool_slot(name(at)).is_some() || index.pooled.iter().any(|(_, pool)| pool == name(at));
    let copy = |stmt: &Stmt| match stmt {
        Stmt::Bind { to, from: Source::Binding(from), .. } if pool(*to) && xxmi_syntax::is_resource(name(*from)) => Some(*to),
        _ => None,
    };
    let (mut copies, mut read, mut lent) = (Vec::new(), Vec::new(), Vec::new());
    for section in &program.sections {
        Stmt::each(&section.body, &mut |stmt| match stmt {
            Stmt::Bind { from: Source::Pool(at), .. } => read.push(*at),
            Stmt::Bind { to, from: Source::Binding(from), .. } if pool(*to) && pool(*from) => lent.push((*to, *from)),
            stmt => copies.extend(copy(stmt)),
        });
    }
    if copies.is_empty() {
        return;
    }
    let fed: Vec<u32> = copies.iter().copied().filter(|to| read.contains(to)).collect();
    while let Some(&(_, from)) = lent.iter().find(|(to, from)| read.contains(to) && !read.contains(from)) {
        read.push(from);
    }
    let kept: Vec<u32> = copies.into_iter().filter(|to| read.contains(to)).collect();
    program.sections.iter_mut().for_each(|section| feed(&mut section.body, &|stmt| copy(stmt).is_some_and(|to| !kept.contains(&to)), &fed));
}

fn feed(body: &mut Vec<Stmt>, unread: &dyn Fn(&Stmt) -> bool, fed: &[u32]) {
    body.retain(|stmt| !unread(stmt));
    for stmt in body.iter_mut() {
        match stmt {
            Stmt::If(arms) => arms.iter_mut().for_each(|(_, inner)| feed(inner, unread, fed)),
            Stmt::Bind { from, .. } => {
                if let &mut Source::Pool(at) = from {
                    if fed.contains(&at) {
                        *from = Source::Binding(at);
                    }
                }
            }
            _ => {}
        }
    }
}

fn slots_as_one(body: &mut [Stmt], one: &[(u32, u32)]) {
    let first = |at: &mut u32| {
        if let Some(&(_, to)) = one.iter().find(|(had, _)| had == at) {
            *at = to;
        }
    };
    for stmt in body {
        match stmt {
            Stmt::If(arms) => arms.iter_mut().for_each(|(_, inner)| slots_as_one(inner, one)),
            Stmt::Bind { to, from, .. } => {
                first(to);
                if let Source::Binding(at) | Source::Pool(at) = from {
                    first(at);
                }
            }
            _ => {}
        }
    }
}
