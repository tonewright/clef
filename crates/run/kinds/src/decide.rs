// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A variable's kind and where its value is written, decided from every fact the walks stated.

use xxmi_eval::Program;
use xxmi_logic::expr::Value;

use super::walk::within::Take;
use super::{Class, Drive, Facts, Kind, Variable, DOMAIN, OVERRIDE};

pub(super) fn decide(names: Vec<String>, mut facts: Vec<Facts>, (namespaces, programs): (&[String], &[&Program]), registry: &dyn Fn(&str) -> bool) -> Vec<Variable> {
    let count = facts.len();
    for f in &mut facts {
        for list in [&mut f.guards, &mut f.reads, &mut f.step_operands] {
            list.sort_unstable();
            list.dedup();
        }
    }

    // A menu reaches its switches through copies of the cursor (`$hovered` into `$clicked`), so what it decides follows reads.
    // A number written under a choice it saved is that choice's table, not the menu's.
    let (cursor, hit) = (through_reads(&facts, |_| true), through_reads(&facts, |f| !f.persist));

    // A slider steps by a fraction, or by something that does: `Aemeath - Lewd
    // Order` moves `$BoobsSize` by `$navSpeed`, which itself grows by 0.085.
    let mut fraction: Vec<bool> = facts
        .iter()
        .map(|f| {
            f.fractional_step
                || f.key_values.iter().chain(&f.constants).chain(&f.default).any(|v| v.fract() != 0.0)
        })
        .collect();
    loop {
        let mut changed = false;
        for id in 0..count {
            if !fraction[id] && facts[id].step_operands.iter().any(|&o| fraction[o as usize]) {
                fraction[id] = true;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    let mut kinds: Vec<Option<Kind>> = names
        .iter()
        .zip(&facts)
        .enumerate()
        .map(|(id, (name, f))| {
            let foreign = xxmi_syntax::namespace::foreign(name, namespaces.iter().map(String::as_str));
            let stepped = f.fractional_step || !f.step_operands.is_empty();
            let stepped_by_fraction = stepped && fraction[id];
            let clicked = f.computed && f.guards.iter().any(|&g| cursor[g as usize]);
            let menu = f.under_cursor || clicked || f.guards.iter().any(|&g| hit[g as usize]);
            let counted = f.counts && !f.derived && !f.flips && f.classes & Class::Key as u8 == 0 && f.classes & Class::Watcher as u8 == 0;
            let constant = |g: &Facts| g.classes == Class::Constants as u8 && !g.open && !g.persist;
            let clocked = f.clocked && !f.unclocked && !f.open && !f.persist && f.drives.is_empty() && f.reads.iter().all(|&r| constant(&facts[r as usize]));
            if foreign {
                Some(Kind::Host)
            } else if !f.key_values.is_empty() {
                Some(Kind::Key)
            } else if stepped_by_fraction {
                Some(Kind::Slider)
            } else if clocked || counted && !f.under_cursor && !f.clicked {
                Some(Kind::Counter)
            } else if menu || f.clicked {
                Some(Kind::Menu)
            } else if f.classes & Class::Key as u8 != 0 {
                Some(Kind::Key)
            } else if !f.assigned {
                Some(if f.read { Kind::Host } else { Kind::Constant })
            } else if f.classes == Class::Constants as u8 {
                Some(Kind::Constant)
            } else if f.classes & Class::Watcher as u8 != 0 && !f.computed && (f.unchecked || !f.checked) {
                Some(Kind::Detected)
            } else {
                None
            }
        })
        .collect();
    // A number set under something detected is a choice detection makes (`$swapvar = 1` once `$active1` runs out); a value
    // computed from it is only derived from one.
    let loader: Vec<bool> = names.iter().zip(&facts).map(|(name, f)| registry(name) && f.classes & OVERRIDE != 0 && !f.computed).collect();
    let mut through_drawing = vec![false; count];
    loop {
        let mut changed = false;
        for id in 0..count {
            let f = &facts[id];
            if kinds[id].is_some() || f.computed {
                continue;
            }
            let fixed = |g: usize| loader[g] || registry(&names[g]) || (kinds[g] == Some(Kind::Constant) && !facts[g].persist);
            let unswitched = f.guards.iter().all(|&g| fixed(g as usize));
            let idiom = f.cleared && f.unlooked && unswitched;
            let steered = unswitched && f.guards.iter().any(|&g| loader[g as usize]);
            let drawing = (idiom || steered) && !registry(&names[id]);
            let detected: Vec<usize> = f.guards.iter().map(|&g| g as usize).filter(|&g| kinds[g] == Some(Kind::Detected)).collect();
            if drawing || !detected.is_empty() {
                kinds[id] = Some(Kind::Detected);
                through_drawing[id] = drawing || detected.iter().any(|&g| through_drawing[g]);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    let mut framed: Vec<bool> = (0..count)
        .map(|id| {
            let f = &facts[id];
            let twice = f.played.iter().any(|&n| n != f.played[0]);
            kinds[id].is_none() && !f.computed && !f.persist && twice && f.guards.iter().any(|&g| kinds[g as usize].is_none())
        })
        .collect();
    let mut held: Vec<usize> = (0..count).filter(|&id| framed[id]).collect();
    while let Some(of) = held.pop() {
        for id in 0..count {
            let f = &facts[id];
            if !framed[id] && kinds[id].is_none() && !f.persist && f.reads.contains(&(of as u32)) {
                framed[id] = true;
                held.push(id);
            }
        }
    }

    let mut visible: Vec<bool> = facts.iter().map(|f| f.shows_under).collect();
    let mut pending: Vec<u32> = (0..count as u32).filter(|&id| visible[id as usize]).collect();
    while let Some(id) = pending.pop() {
        let f = &facts[id as usize];
        for &next in f.guards.iter().chain(&f.reads).chain(&f.step_operands) {
            if !visible[next as usize] {
                visible[next as usize] = true;
                pending.push(next);
            }
        }
    }

    // What a variable reaches includes what is computed from it: `$glow = $Size * 2` feeding a shader parameter is
    // `$Size` feeding it. Only through derived copies, so a key stepping a slider does not reach what the slider does.
    let carried = |of: fn(&Facts) -> &Vec<Drive>| {
        let mut drives: Vec<Vec<Drive>> = facts.iter().map(|f| of(f).clone()).collect();
        loop {
            let mut changed = false;
            for id in 0..count {
                if kinds[id].is_some() {
                    continue;
                }
                for &from in &facts[id].reads {
                    for at in 0..drives[id].len() {
                        let drive = drives[id][at];
                        if !drives[from as usize].contains(&drive) {
                            drives[from as usize].push(drive);
                            changed = true;
                        }
                    }
                }
            }
            if !changed {
                break drives;
            }
        }
    };
    let (mut drives, mut chooses) = (carried(|f| &f.drives), carried(|f| &f.chooses));
    let mut follows: Vec<Vec<String>> = (0..count).map(|id| followed(id, &facts, &kinds, &drives).into_iter().map(|k| names[k].clone()).collect()).collect();

    let copied: Vec<Option<u32>> = facts
        .iter()
        .enumerate()
        .map(|(id, f)| {
            let mut from = f.copies.clone();
            from.sort_unstable();
            from.dedup();
            let plain = matches!(kinds[id], None | Some(Kind::Constant | Kind::Menu)) && !f.written && from.len() == 1;
            let hit = |from: u32| facts[from as usize].from_cursor && !facts[from as usize].persist;
            plain.then(|| from[0]).filter(|&from| from as usize != id && !hit(from))
        })
        .collect();
    let sources: Vec<Vec<Take>> = facts.iter().map(|f| f.takes.clone()).collect();
    let mut asked: Vec<Vec<f64>> = facts.iter().map(|f| f.compared.clone()).collect();
    for (id, from) in copied.iter().enumerate() {
        if let Some(from) = from.filter(|&from| copied[from as usize].is_none()) {
            let read = facts[id].compared.clone();
            asked[from as usize].extend(read);
        }
    }
    let steps: Vec<Vec<f64>> = facts
        .iter()
        .map(|f| {
            let of = |o: &u32| -> Vec<f64> { let o = &facts[*o as usize]; o.constants.iter().chain(&o.key_values).chain(&o.default).copied().collect() };
            let mut by: Vec<f64> = f.step_operands.iter().flat_map(of).map(f64::abs).collect();
            by.sort_by(f64::total_cmp);
            by.dedup();
            by
        })
        .collect();
    let mut stepping: Vec<Vec<String>> = facts
        .iter()
        .map(|f| f.step_operands.iter().map(|&o| names[o as usize].clone()).collect())
        .collect();
    let mut out: Vec<Variable> = names
        .into_iter()
        .zip(facts)
        .enumerate()
        .map(|(id, (name, f))| {
            let stepped_by = std::mem::take(&mut stepping[id]);
            let kind = kinds[id].unwrap_or(Kind::Derived);
            let default = f.default.unwrap_or(0.0);
            let mut values: Vec<f64> = match kind {
                Kind::Key => f.key_values.clone(),
                Kind::Menu | Kind::Detected => f.constants.clone(),
                _ => Vec::new(),
            };
            if matches!(kind, Kind::Key | Kind::Menu | Kind::Detected) {
                values.push(default);
                if f.flips {
                    values.extend([0.0, 1.0]);
                }
                if f.counts {
                    let top = asked[id].iter().copied().fold(f64::NAN, f64::max);
                    if top.is_finite() && top >= 0.0 && (top as usize) < DOMAIN {
                        values.extend((0..=top as usize).map(|n| n as f64));
                    }
                }
                let reached = reached(&values, default, &steps[id], &asked[id]);
                values.extend(reached);
            }
            values.sort_by(f64::total_cmp);
            values.dedup();
            let numbered = f.classes & !(Class::Constants as u8 | Class::Key as u8) == 0 && !f.computed && !f.open;
            let closed = kind == Kind::Key && numbered && f.constants.iter().all(|c| values.contains(c));
            let range = (kind == Kind::Slider && !f.clamps.is_empty()).then(|| {
                let low = f.clamps.iter().copied().fold(f64::INFINITY, f64::min);
                let high = f.clamps.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                (low, high)
            });
            let mut drives = std::mem::take(&mut drives[id]);
            drives.sort_unstable();
            let mut chooses = std::mem::take(&mut chooses[id]);
            chooses.sort_unstable();
            Variable {
                name,
                kind,
                values,
                closed,
                range,
                default,
                persist: f.persist,
                visible: visible[id],
                drives,
                chooses,
                follows: std::mem::take(&mut follows[id]),
                stepped_by,
                through_drawing: through_drawing[id],
                drawn: None,
                sighted: None,
                weights: Vec::new(),
                patched: false,
                copy: None,
                reading: f.reading,
                framed: framed[id],
            }
        })
        .collect();
    for (id, from) in copied.iter().enumerate() {
        let Some(from) = from.map(|f| f as usize) else { continue };
        if copied[from].is_some() {
            continue;
        }
        let (kind, values, default, persist, name) = (out[from].kind, out[from].values.clone(), out[from].default, out[from].persist, out[from].name.clone());
        let copy = &mut out[id];
        (copy.kind, copy.values, copy.default, copy.persist, copy.copy) = (kind, values, default, persist, Some(name));
    }
    let unknown = vec![Value::Unknown; programs.iter().map(|p| p.index.atoms.len()).max().unwrap_or(0)];
    loop {
        let mut changed = false;
        for id in 0..count {
            if !matches!(out[id].kind, Kind::Key | Kind::Menu | Kind::Detected) {
                continue;
            }
            let held: Vec<f64> = sources[id].iter().flat_map(|take| out[take.from as usize].values.iter().copied().filter(|&v| take.passes(programs, &unknown, v))).filter(|v| !out[id].values.contains(v)).collect();
            if held.is_empty() {
                continue;
            }
            out[id].values.extend(held);
            out[id].values.sort_by(f64::total_cmp);
            out[id].values.dedup();
            changed = true;
        }
        if !changed {
            break;
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn through_reads(facts: &[Facts], passes: impl Fn(&Facts) -> bool) -> Vec<bool> {
    let mut reached: Vec<bool> = facts.iter().map(|f| f.under_cursor && passes(f)).collect();
    loop {
        let mut changed = false;
        for id in 0..facts.len() {
            if !reached[id] && passes(&facts[id]) && facts[id].reads.iter().any(|&r| reached[r as usize]) {
                reached[id] = true;
                changed = true;
            }
        }
        if !changed {
            break reached;
        }
    }
}

fn followed(id: usize, facts: &[Facts], kinds: &[Option<Kind>], drives: &[Vec<Drive>]) -> Vec<usize> {
    if kinds[id].is_some() || drives[id].iter().all(|&d| d == Drive::Shader) {
        return Vec::new();
    }
    let mut seen = vec![false; facts.len()];
    seen[id] = true;
    let (mut pending, mut found) = (vec![id], Vec::new());
    while let Some(at) = pending.pop() {
        for &next in facts[at].guards.iter().chain(&facts[at].reads) {
            let next = next as usize;
            if std::mem::replace(&mut seen[next], true) {
                continue;
            }
            match kinds[next] {
                Some(Kind::Key | Kind::Menu) => found.push(next),
                None => pending.push(next),
                Some(_) => {}
            }
        }
    }
    found.sort_unstable();
    found
}

fn reached(from: &[f64], default: f64, steps: &[f64], asked: &[f64]) -> Vec<f64> {
    let (low, high) = asked.iter().fold((default, default), |(l, h), v| (l.min(*v), h.max(*v)));
    let mut out: Vec<f64> = Vec::new();
    let mut at = 0;
    while at < from.len() + out.len() {
        let here = if at < from.len() { from[at] } else { out[at - from.len()] };
        at += 1;
        for to in steps.iter().flat_map(|step| [here + step, here - step]) {
            if (low..=high).contains(&to) && !out.contains(&to) && !from.contains(&to) && out.len() < DOMAIN {
                out.push(to);
            }
        }
    }
    out
}
