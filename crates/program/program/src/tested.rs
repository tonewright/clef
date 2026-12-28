// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A register bound under a test of the picture it holds, `if ps-t7->HammingDistance(FilterX) == 0`, read as the bind of
//! that picture too, wherever the game binds it, until the register is given back.

use fx_hash::FxSet;

use xxmi_facts::atoms::{look_test, LookTest};
use xxmi_logic::expr::{self, Expr, Node, Op};
use super::names::Namer;
use super::pictures::{pictured, SNAPSHOT};
use super::program::{Lowered, Source, Stmt};

type Arm = (Option<Expr>, Vec<Stmt>);

// The bits of 64 in which the hashes of two unrelated pictures differ on average: a test that lets so many through asks
// for no one picture.
const UNALIKE: f64 = 32.0;

#[derive(Default)]
struct Found {
    binds: FxSet<(u32, u32)>,
    saves: FxSet<(u32, u32)>,
    flags: FxSet<usize>,
}

pub(crate) fn tested(program: &mut Lowered, namer: &mut Namer) {
    if !namer.atom_names.iter().any(|atom| matches!(look_test(atom), Some((_, LookTest::Distance(_), _)))) {
        return;
    }
    let mut found = Found::default();
    for section in &program.sections {
        survey(&section.body, namer, &mut found);
    }
    if found.binds.is_empty() {
        return;
    }
    program.sections.iter().for_each(|section| Stmt::each(&section.body, &mut |stmt| {
        if let Stmt::Bind { to, from: Source::Binding(from), .. } = stmt {
            found.saves.insert((*to, *from));
        }
    }));
    for section in &mut program.sections {
        section.body = read(std::mem::take(&mut section.body), false, namer, &found);
    }
}

fn survey(body: &[Stmt], namer: &mut Namer, found: &mut Found) {
    for stmt in body {
        let Stmt::If(arms) = stmt else { continue };
        for (condition, inner) in arms {
            if let Some((register, filter)) = condition.and_then(|condition| test(condition, namer)) {
                let register = (register, filter.as_str());
                if !pictures(inner, register, inner, namer).is_empty() {
                    Stmt::each(inner, &mut |stmt| {
                        if let Stmt::Set { slot, .. } = stmt {
                            found.flags.insert(*slot);
                        }
                    });
                    let slot = namer.binding(register.1);
                    let spelled = pictured(&namer.binding_names[slot as usize]);
                    let picture = namer.binding(&spelled);
                    namer.binding(SNAPSHOT);
                    Stmt::each(inner, &mut |stmt| {
                        if let Stmt::Bind { to, .. } = stmt {
                            if xxmi_syntax::pixel_texture(&namer.binding_names[*to as usize]) == Some(register.0) {
                                found.binds.insert((*to, picture));
                            }
                        }
                    });
                }
            }
            survey(inner, namer, found);
        }
    }
}

fn read(body: Vec<Stmt>, given_back: bool, namer: &mut Namer, found: &Found) -> Vec<Stmt> {
    let mut out = Vec::with_capacity(body.len());
    for stmt in body {
        match stmt {
            Stmt::If(arms) => {
                let quiet = only_binds(&arms);
                if quiet && !given_back {
                    out.extend(backs(&arms, namer, found));
                }
                bound(&arms, namer, &mut out);
                out.push(Stmt::If(arms.into_iter().map(|(condition, inner)| (condition, read(inner, given_back || quiet, namer, found))).collect()));
            }
            stmt => {
                if !given_back {
                    out.extend(undone(&stmt, found));
                }
                out.push(stmt);
            }
        }
    }
    out
}

fn bound(arms: &[Arm], namer: &mut Namer, out: &mut Vec<Stmt>) {
    let mut before: Vec<(Option<(u32, String)>, Expr)> = Vec::new();
    for (condition, inner) in arms {
        let Some(condition) = *condition else { continue };
        let test = test(condition, namer);
        let Some((register, filter)) = &test else {
            before.push((None, condition));
            continue;
        };
        let binds = pictures(inner, (*register, filter), inner, namer);
        let rest = without(condition, *register, namer);
        if !binds.is_empty() {
            let earlier = before.iter().filter(|(other, _)| other.is_none() || *other == test).map(|(_, condition)| (Some(*condition), Vec::new()));
            out.push(Stmt::If(earlier.chain([(Some(rest), binds)]).collect()));
        }
        before.push((test, rest));
    }
}

fn backs(arms: &[Arm], namer: &mut Namer, found: &Found) -> Option<Stmt> {
    let mut out: Vec<Arm> = Vec::new();
    for (condition, inner) in arms {
        let mut body = Vec::new();
        for stmt in inner {
            match stmt {
                Stmt::If(arms) => body.extend(backs(arms, namer, found)),
                stmt => body.extend(undone(stmt, found)),
            }
        }
        let known = condition.map(|condition| known(condition, namer, found));
        if known == *condition || !body.is_empty() {
            out.push((known, body));
        }
    }
    out.iter().any(|(_, body)| !body.is_empty()).then_some(Stmt::If(out))
}

fn conjuncts(nodes: &[Node], at: Expr, out: &mut Vec<Expr>) {
    match nodes[at.0 as usize] {
        Node::Binary(Op::And, left, right) => {
            conjuncts(nodes, left, out);
            conjuncts(nodes, right, out);
        }
        _ => out.push(at),
    }
}

fn parts(nodes: &[Node], condition: Expr) -> Vec<Expr> {
    let mut out = Vec::new();
    conjuncts(nodes, condition, &mut out);
    out
}

fn test(condition: Expr, namer: &Namer) -> Option<(u32, String)> {
    parts(&namer.nodes, condition).into_iter().find_map(|part| {
        let Node::Binary(Op::Eq | Op::Le | Op::Lt, left, right) = namer.nodes[part.0 as usize] else { return None };
        let distance = right.number(&namer.nodes)?;
        let near = match namer.nodes[part.0 as usize] {
            Node::Binary(Op::Eq, ..) => distance == 0.0,
            Node::Binary(Op::Le, ..) => (0.0..UNALIKE).contains(&distance),
            _ => distance > 0.0 && distance <= UNALIKE,
        };
        if !near {
            return None;
        }
        let Node::Atom(atom) = namer.nodes[left.0 as usize] else { return None };
        match look_test(&namer.atom_names[atom as usize])? {
            (register, LookTest::Distance(filter), _) => Some((register, filter.to_string())),
            _ => None,
        }
    })
}

fn without(condition: Expr, register: u32, namer: &mut Namer) -> Expr {
    keeping(condition, namer, |slots, atoms| {
        let of_register = !atoms.is_empty() && atoms.iter().all(|atom| look_test(atom).is_some_and(|(at, ..)| at == register));
        !(slots.is_empty() && of_register)
    })
}

fn known(condition: Expr, namer: &mut Namer, found: &Found) -> Expr {
    keeping(condition, namer, |slots, atoms| {
        let distance = |atom: &&str| matches!(look_test(atom), Some((_, LookTest::Distance(_), _)));
        !slots.iter().any(|slot| found.flags.contains(slot)) && !atoms.iter().any(distance)
    })
}

fn keeping(condition: Expr, namer: &mut Namer, keeps: impl Fn(&[usize], &[&str]) -> bool) -> Expr {
    let all = parts(&namer.nodes, condition);
    let kept: Vec<Expr> = all.iter().copied().filter(|&part| {
        let (mut slots, mut atoms) = (Vec::new(), Vec::new());
        expr::reads(&namer.nodes, part, &mut slots, &mut atoms);
        keeps(&slots, &atoms.iter().map(|&atom| namer.atom_names[atom].as_str()).collect::<Vec<_>>())
    }).collect();
    if kept.len() == all.len() {
        return condition;
    }
    let mut add = |node| {
        namer.nodes.push(node);
        Expr(namer.nodes.len() as u32 - 1)
    };
    match kept.into_iter().reduce(|left, right| add(Node::Binary(Op::And, left, right))) {
        Some(rest) => rest,
        None => add(Node::Num(1.0)),
    }
}

fn pictures(body: &[Stmt], at: (u32, &str), arm: &[Stmt], namer: &mut Namer) -> Vec<Stmt> {
    let (register, filter) = at;
    let mut out = Vec::new();
    for stmt in body {
        match stmt {
            Stmt::If(arms) if !arms.iter().filter_map(|(condition, _)| *condition).any(|condition| reads_a_set(condition, arm, namer)) => {
                let arms: Vec<_> = arms.iter().map(|(condition, inner)| (*condition, pictures(inner, at, arm, namer))).collect();
                if arms.iter().any(|(_, inner)| !inner.is_empty()) {
                    out.push(Stmt::If(arms));
                }
            }
            Stmt::Bind { to, from, post, .. } if xxmi_syntax::pixel_texture(&namer.binding_names[*to as usize]) == Some(register) => {
                let from = match from {
                    Source::Null => None,
                    Source::Binding(from) if !binds(arm, *from) => Some(*from),
                    _ => continue,
                };
                out.push(Stmt::Picture { filter: namer.binding(filter), from, post: *post });
            }
            _ => {}
        }
    }
    out
}

fn binds(arm: &[Stmt], resource: u32) -> bool {
    let mut held = false;
    Stmt::each(arm, &mut |stmt| held |= matches!(stmt, Stmt::Bind { to, .. } if *to == resource));
    held
}

fn reads_a_set(condition: Expr, arm: &[Stmt], namer: &Namer) -> bool {
    let (mut slots, mut atoms) = (Vec::new(), Vec::new());
    expr::reads(&namer.nodes, condition, &mut slots, &mut atoms);
    let mut held = false;
    Stmt::each(arm, &mut |stmt| held |= matches!(stmt, Stmt::Set { slot, .. } if slots.contains(slot)));
    held
}

fn only_binds(arms: &[Arm]) -> bool {
    arms.iter().all(|(_, body)| body.iter().all(|stmt| match stmt {
        Stmt::If(arms) => only_binds(arms),
        Stmt::Bind { .. } | Stmt::Set { .. } => true,
        Stmt::Line { draws, .. } => !draws,
        _ => false,
    }))
}

fn undone(stmt: &Stmt, found: &Found) -> Vec<Stmt> {
    let Stmt::Bind { to, from: Source::Binding(from), post, .. } = stmt else { return Vec::new() };
    if !found.saves.contains(&(*from, *to)) {
        return Vec::new();
    }
    let mut pictures: Vec<u32> = found.binds.iter().filter(|(register, _)| register == to).map(|(_, picture)| *picture).collect();
    pictures.sort_unstable();
    pictures.into_iter().map(|picture| Stmt::Bind { to: picture, from: Source::Own, unless_null: false, post: *post }).collect()
}

