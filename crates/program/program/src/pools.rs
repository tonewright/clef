// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A variable pool's slot the character's instance indexes, `$PoolX[$instance_id]`, read as one variable a body that starts at
//! the pool's `pool_variable_default_value`, `$PoolX[*]` writing it too. A pool
//! any other index writes, or read by one, is read as before: its reads unknown, its writes not run.

use xxmi_syntax::Document;

use xxmi_logic::expr::{self, Names as _, Node};
use super::names::{Namer, PoolAt as At, PoolBy as By, PoolUses as Uses};
use super::program::{Index, Program, Stmt};

fn split(written: &str) -> Option<(&str, &str)> {
    xxmi_syntax::pool_slot(written.trim().strip_prefix('$')?)
}

fn by(index: &str, namer: &mut Namer) -> Option<By> {
    if index == "*" {
        return Some(By::Every);
    }
    let name = index.strip_prefix('$').filter(|name| !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'\\'))?;
    Some(By::Variable(namer.variable(name)))
}

pub(super) fn read(written: &str, namer: &mut Namer) -> Option<Node> {
    let (pool, index) = split(written)?;
    let By::Variable(index) = by(index, namer)? else { return None };
    let slot = namer.pool(pool);
    let node = namer.nodes.len();
    namer.pools.uses.push((slot, By::Variable(index), At::Read { node, written: written.to_string() }));
    Some(Node::Var(slot as u32))
}

pub(super) fn write(written: &str, id: usize, namer: &mut Namer) -> Option<usize> {
    let (pool, index) = split(written)?;
    let Some(by) = by(index, namer) else {
        namer.pools.others.push(pool.to_ascii_lowercase());
        return None;
    };
    let slot = namer.pool(pool);
    namer.pools.uses.push((slot, by, At::Write(id)));
    Some(slot)
}

pub(super) fn unread(written: &str, value: u32, namer: &mut Namer) {
    if let Some((pool, _)) = split(written) {
        namer.pools.unread.push((pool.to_ascii_lowercase(), value));
    }
}

fn instance_pools(unread: &[(String, u32)], uses: &[(usize, By, At)], (names, nodes, is): (&[String], &[Node], &[bool])) -> Vec<String> {
    let written = |pool: &str| uses.iter().any(|(slot, _, at)| matches!(at, At::Write(_)) && names[*slot].eq_ignore_ascii_case(pool));
    let instance = |value: u32| matches!(nodes.get(value as usize), Some(Node::Var(at)) if is.get(*at as usize).copied().unwrap_or(false));
    let mut out: Vec<String> = Vec::new();
    for (pool, _) in unread {
        if !out.contains(pool) && !written(pool) && unread.iter().filter(|(had, _)| had == pool).all(|&(_, value)| instance(value)) {
            out.push(pool.clone());
        }
    }
    out
}

pub(super) fn settle(program: &mut Program, namer: &mut Namer, (index, targets): (&mut Index, &mut Vec<Option<String>>), document: &Document) {
    let Uses { uses, others, unread } = std::mem::take(&mut namer.pools);
    if uses.is_empty() && unread.is_empty() {
        return;
    }
    let is = crate::instance::instances(&program.sections, &namer.nodes, (&namer.atom_names, &namer.binding_names), namer.names.len());
    index.instance_pools = instance_pools(&unread, &uses, (&namer.names, &namer.nodes, &is));
    if uses.is_empty() {
        return;
    }
    let constants = index.sections.get("constants").copied();
    let instanced = |by: &By| matches!(by, By::Every) || matches!(by, By::Variable(at) if is[*at]);
    let mut pools: Vec<usize> = uses.iter().map(|(pool, ..)| *pool).collect();
    pools.sort_unstable();
    pools.dedup();
    let mut defaults = Vec::new();
    for pool in pools {
        let name = &namer.names[pool];
        let written = uses.iter().filter(|(of, _, at)| *of == pool && matches!(at, At::Write(_))).all(|(_, by, _)| instanced(by));
        if let Some(at) = document.section_named(name.as_bytes()).filter(|_| written && constants.is_some() && !others.contains(name)) {
            defaults.push((pool, document.value(at, "pool_variable_default_value").and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(0.0)));
        }
    }
    let mut removed = Vec::new();
    for (pool, by, at) in uses {
        let kept = defaults.iter().any(|(of, _)| *of == pool);
        match at {
            At::Read { node, written } if !kept || !instanced(&by) => namer.nodes[node] = Node::Atom(namer.register(&written) as u32),
            At::Write(id) if !kept => removed.push(id),
            _ => {}
        }
    }
    for body in program.sections.iter_mut().map(|section| &mut section.body) {
        take_out(body, &removed);
    }
    let Some(constants) = constants else { return };
    let starts: Vec<Stmt> = defaults
        .into_iter()
        .map(|(slot, default)| {
            targets.push(None);
            Stmt::Set { slot, value: Some(expr::number(namer, default)), post: false, id: index.number(false, false) }
        })
        .collect();
    program.sections[constants].body.splice(0..0, starts);
}

fn take_out(body: &mut Vec<Stmt>, removed: &[usize]) {
    body.retain(|stmt| !matches!(stmt, Stmt::Set { id, .. } if removed.contains(id)));
    for stmt in body.iter_mut() {
        if let Stmt::If(arms) = stmt {
            arms.iter_mut().for_each(|(_, body)| take_out(body, removed));
        }
    }
}
