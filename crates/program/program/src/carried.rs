// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A variable that carries a shader's tag: one a `[ShaderOverride*]` or `[ShaderRegex*]` with a `filter_index` sets to
//! one number before its draw and puts back after it to the number `[Constants]` declares, set so by every section of
//! the filters it is set under, and written nowhere else. It holds `ps == <filter>` for that draw alone, so a read of it
//! is read as that test of `ps` and the sections' writes are dropped: it is never a switch, and every pass answers it as
//! it answers `ps` ([`crate::filters`]).

use xxmi_syntax::{Document, Fate, SectionKind};

use super::expr::{Expr, Names, Node, Op};
use super::names::{is_local, is_parameter, Namer};
use super::program::{Program, Stmt};

#[derive(Default)]
struct Written {
    sets: Vec<(usize, f64, f64)>,
    elsewhere: bool,
}

struct Carrier {
    slot: usize,
    filters: Vec<f64>,
    set: f64,
    reset: f64,
}

pub(crate) fn carried(program: &mut Program, namer: &mut Namer, source: &str, document: &Document) {
    let tagged = tagged(program, source, document);
    if tagged.is_empty() {
        return;
    }
    let carriers = carriers(program, namer, &tagged);
    if carriers.is_empty() {
        return;
    }
    let read = namer.nodes.len();
    let shader = namer.atom("ps") as u32;
    for carrier in &carriers {
        let root = test(namer, shader, carrier);
        let node = namer.nodes[root.0 as usize];
        let slot = carrier.slot as u32;
        namer.nodes[..read].iter_mut().filter(|n| matches!(n, Node::Var(s) if *s == slot)).for_each(|n| *n = node);
    }
    for (at, _) in &tagged {
        program.sections[*at].body.retain(|stmt| !matches!(stmt, Stmt::Set { slot, .. } if carriers.iter().any(|c| c.slot == *slot)));
    }
}

fn tagged(program: &Program, source: &str, document: &Document) -> Vec<(usize, f64)> {
    document
        .sections()
        .iter()
        .enumerate()
        .filter(|(_, section)| section.fate == Fate::Kept && matches!(section.kind, SectionKind::ShaderOverride | SectionKind::ShaderRegex))
        .filter_map(|(at, section)| {
            let value = crate::filters::filter(source, document, at as u32)?;
            let name = String::from_utf8_lossy(document.text(section.name)).to_ascii_lowercase();
            Some((program.sections.iter().position(|s| s.name == name)?, value))
        })
        .collect()
}

fn carriers(program: &Program, namer: &Namer, tagged: &[(usize, f64)]) -> Vec<Carrier> {
    let mut written: Vec<Written> = (0..namer.names.len()).map(|_| Written::default()).collect();
    for (at, section) in program.sections.iter().enumerate() {
        match section.name.as_str() {
            "constants" => {}
            _ if tagged.iter().any(|(t, _)| *t == at) => around_the_draw(at, &section.body, namer, &mut written),
            _ => elsewhere(&section.body, &mut written),
        }
    }
    for key in &program.keys {
        key.lists.iter().for_each(|(slot, _)| written[*slot].elsewhere = true);
    }
    let constants = program.sections.iter().find(|s| s.name == "constants");
    let declared = |slot: usize| {
        constants?.body.iter().find_map(|stmt| match stmt {
            Stmt::Set { slot: at, value: Some(value), post: false, .. } if *at == slot => value.number(&namer.nodes),
            _ => None,
        })
    };
    let mut out = Vec::new();
    for (slot, of) in written.iter().enumerate() {
        let Some(&(_, set, reset)) = of.sets.first() else { continue };
        let name = &namer.names[slot];
        let plain = !is_local(name) && !is_parameter(name);
        if of.elsewhere || !plain || set == reset || declared(slot) != Some(reset) || of.sets.iter().any(|&(_, s, r)| (s, r) != (set, reset)) {
            continue;
        }
        let mut filters: Vec<f64> = of.sets.iter().filter_map(|(at, _, _)| tagged.iter().find(|(t, _)| t == at).map(|(_, value)| *value)).collect();
        filters.sort_by(f64::total_cmp);
        filters.dedup();
        if tagged.iter().any(|(at, value)| filters.contains(value) && !of.sets.iter().any(|(s, _, _)| s == at)) {
            continue;
        }
        out.push(Carrier { slot, filters, set, reset });
    }
    out
}

fn around_the_draw(at: usize, body: &[Stmt], namer: &Namer, written: &mut [Written]) {
    let mut sides: Vec<(usize, Option<f64>, Option<f64>)> = Vec::new();
    for stmt in body {
        match stmt {
            Stmt::Set { slot, value, post, .. } => {
                let number = value.and_then(|value| value.number(&namer.nodes));
                let held = match sides.iter().position(|(s, _, _)| s == slot) {
                    Some(held) => held,
                    None => {
                        sides.push((*slot, None, None));
                        sides.len() - 1
                    }
                };
                let side = if *post { &mut sides[held].2 } else { &mut sides[held].1 };
                if number.is_none() || side.is_some() {
                    written[*slot].elsewhere = true;
                }
                *side = number;
            }
            Stmt::If(arms) => arms.iter().for_each(|(_, body)| elsewhere(body, written)),
            _ => {}
        }
    }
    for (slot, set, reset) in sides {
        match (set, reset) {
            (Some(set), Some(reset)) => written[slot].sets.push((at, set, reset)),
            _ => written[slot].elsewhere = true,
        }
    }
}

fn elsewhere(body: &[Stmt], written: &mut [Written]) {
    for stmt in body {
        match stmt {
            Stmt::Set { slot, .. } => written[*slot].elsewhere = true,
            Stmt::If(arms) => arms.iter().for_each(|(_, body)| elsewhere(body, written)),
            _ => {}
        }
    }
}

fn test(namer: &mut Namer, shader: u32, carrier: &Carrier) -> Expr {
    let mut push = |node: Node| {
        namer.nodes.push(node);
        Expr(namer.nodes.len() as u32 - 1)
    };
    let mut test: Option<Expr> = None;
    for &value in &carrier.filters {
        let (atom, number) = (push(Node::Atom(shader)), push(Node::Num(value)));
        let is = push(Node::Binary(Op::Eq, atom, number));
        test = Some(test.map_or(is, |before| push(Node::Binary(Op::Or, before, is))));
    }
    let test = test.expect("a carrier is set under a filter");
    if (carrier.set, carrier.reset) == (1.0, 0.0) {
        return test;
    }
    let (from, by) = (push(Node::Num(carrier.reset)), push(Node::Num(carrier.set - carrier.reset)));
    let scaled = push(Node::Binary(Op::Mul, by, test));
    push(Node::Binary(Op::Add, from, scaled))
}
