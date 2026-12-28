// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use fx_hash::{FxMap, FxSet};
use xxmi_syntax::Document;

use xxmi_logic::expr::Node;
use super::program::{Lowered, Section, Source, Stmt};

pub(crate) fn instances(sections: &[Section], nodes: &[Node], (atoms, bindings): (&[String], &[String]), slots: usize) -> Vec<bool> {
    crate::identities::held_by(sections, nodes, (slots, &[]), |node| matches!(node, Node::Atom(atom) if crate::identities::reads_slot(&atoms[*atom as usize], bindings)))
}

fn instance(name: &str, program: &Lowered, is: &[bool]) -> bool {
    let own = |held: &str| held == name || held.rsplit(['\\', '\u{1}']).next() == Some(name);
    let mut slots = program.index.names.iter().enumerate().filter(|(_, held)| own(held)).peekable();
    slots.peek().is_some() && slots.all(|(slot, _)| is[slot])
}

fn indexed<'b>(binding: &'b str, (program, document): (&Lowered, &Document), (is, pools): (&[bool], &[String])) -> Option<&'b str> {
    let (pool, index) = xxmi_syntax::pool_slot(binding)?;
    let name = index.strip_prefix('$')?;
    let held = match xxmi_syntax::pool_slot(name) {
        Some((of, _)) => pools.iter().any(|had| had.eq_ignore_ascii_case(of)),
        None => instance(name, program, is),
    };
    (held && document.section_named(pool.as_bytes()).is_some()).then_some(pool)
}

pub(crate) fn pooled(program: &mut Lowered, document: &Document) {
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

fn copied(program: &mut Lowered) {
    let index = std::sync::Arc::clone(&program.index);
    let name = |at: u32| index.bindings.get(at as usize).map_or("", String::as_str);
    let pool = |at: u32| xxmi_syntax::pool_slot(name(at)).is_some() || index.pooled.iter().any(|(_, pool)| pool == name(at));
    let copy = |stmt: &Stmt| match stmt {
        Stmt::Bind { to, from: Source::Binding(from), .. } if pool(*to) && xxmi_syntax::is_resource(name(*from)) => Some(*to),
        _ => None,
    };
    let (mut copies, mut read) = (FxSet::default(), FxSet::default());
    let mut lent: FxMap<u32, Vec<u32>> = FxMap::default();
    for section in &program.sections {
        Stmt::each(&section.body, &mut |stmt| match stmt {
            Stmt::Bind { from: Source::Pool(at), .. } => { read.insert(*at); }
            Stmt::Bind { to, from: Source::Binding(from), .. } if pool(*to) && pool(*from) => lent.entry(*to).or_default().push(*from),
            stmt => copies.extend(copy(stmt)),
        });
    }
    if copies.is_empty() {
        return;
    }
    let mut pending: Vec<_> = read.iter().copied().collect();
    while let Some(to) = pending.pop() {
        if let Some(sources) = lent.get(&to) {
            pending.extend(sources.iter().copied().filter(|from| read.insert(*from)));
        }
    }
    program.sections.iter_mut().for_each(|section| feed(&mut section.body, &|stmt| copy(stmt).is_some_and(|to| !read.contains(&to)), &copies));
}

fn feed(body: &mut Vec<Stmt>, unread: &dyn Fn(&Stmt) -> bool, fed: &FxSet<u32>) {
    Stmt::retain(body, &|stmt| !unread(stmt));
    Stmt::each_mut(body, &mut |stmt| if let Stmt::Bind { from, .. } = stmt {
        if let Source::Pool(at) = *from {
            if fed.contains(&at) {
                *from = Source::Binding(at);
            }
        }
    });
}

fn slots_as_one(body: &mut [Stmt], one: &[(u32, u32)]) {
    let first = |at: &mut u32| {
        if let Some(&(_, to)) = one.iter().find(|(had, _)| had == at) {
            *at = to;
        }
    };
    Stmt::each_mut(body, &mut |stmt| if let Stmt::Bind { to, from, .. } = stmt {
        first(to);
        if let Source::Binding(at) | Source::Pool(at) = from {
            first(at);
        }
    });
}
