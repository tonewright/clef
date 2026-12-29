// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use fx_hash::{FxMap, FxSet};
use xxmi_logic::symbolic::{num, unknown, Leaf, Sym};
use xxmi_logic::{Compare, Diagram};
use xxmi_program::{declared, Program, Stmt};

use super::Inputs;

// A value is spelled over the inputs' names before it is joined, so it holds no input by slot and this one is free.
/// What a value reads as where it is no other than the variable's own.
pub const ITSELF: Leaf = Leaf::Input(u32::MAX);

/// What each variable of `program` the others may read holds over the `frames` it rests in, over the inputs' names.
pub fn exported(program: &Program, frames: &[Vec<Option<Sym>>], (held, cells): (&[bool], &[String]), inputs: &Inputs) -> FxMap<String, Sym> {
    let mut out = FxMap::default();
    let names = &program.index.names;
    for (slot, name) in names.iter().enumerate().filter(|(_, name)| !inputs.theirs.contains(*name)) {
        if !name.starts_with('\\') || held[slot] || !program.written_past_constants[slot] || inputs.hosted.contains(name) {
            continue;
        }
        let spell = |value: &Sym| {
            value.bind(|leaf| match leaf {
                Leaf::Input(at) => among(&cells[*at as usize], inputs.values.get(&cells[*at as usize])),
                Leaf::Sighted(_) | Leaf::Either(_) | Leaf::Fractional(_) => unknown(),
                other => Diagram::leaf(*other),
            })
        };
        let Some(Some(first)) = frames.first().map(|values| &values[slot]) else { continue };
        let mut joined = spell(first);
        for values in &frames[1..] {
            match &values[slot] {
                Some(value) if value == first => {}
                Some(value) => joined = joined.apply(&spell(value), |a, b| if a == b { *a } else { ITSELF }),
                None => joined = Diagram::leaf(ITSELF),
            }
        }
        if joined.leaves().any(|&leaf| leaf != ITSELF) {
            out.insert(name.clone(), joined);
        }
    }
    out
}

/// Takes from `frames`, noted before `[Present]`'s `post` lines, what those lines changed, as `left` holds it, but what an
/// override of `program` writes, which stands for the frame's draws until they take it back: any other reads as one thing
/// in another ini's `[Present]` and as another in its overrides.
pub fn settle_posts(program: &Program, frames: &mut [Vec<Option<Sym>>], left: &[Vec<Option<Sym>>]) {
    let mut drawing = vec![false; program.index.names.len()];
    program.overrides().for_each(|(_, section)| xxmi_program::written(&section.body, &mut |slot| drawing[slot] = true));
    for (values, left) in frames.iter_mut().zip(left) {
        let changed = values.iter_mut().zip(left).zip(&drawing).filter(|((value, left), drawing)| !**drawing && value != left);
        changed.for_each(|((value, _), _)| *value = None);
    }
}

/// What each of `programs` finds the variables it writes, and those of its `beside`, at before anything is run.
pub fn starts(programs: &[&Program], beside: &[FxSet<String>]) -> Vec<FxMap<String, f64>> {
    let declared = declared(programs);
    let start = |name: &String| declared.get(name.as_str()).map(|&number| (name.clone(), number));
    programs
        .iter()
        .zip(beside)
        .map(|(program, beside)| {
            let written = program.index.names.iter().zip(&program.written_past_constants).filter(|(_, past)| **past).map(|(name, _)| name);
            written.chain(beside).filter_map(start).collect()
        })
        .collect()
}

/// What each variable a `[Constants]` sets to numbers alone holds where nothing else of `programs` writes it, by name.
pub fn fixed(programs: &[&Program], inputs: &Inputs) -> FxMap<String, Sym> {
    let mut written: FxSet<&str> = FxSet::default();
    for program in programs {
        let name = |slot: usize| program.index.names[slot].as_str();
        written.extend((0..program.index.names.len()).filter(|&slot| program.written_past_constants[slot]).map(name));
        written.extend(program.keys().iter().flat_map(|key| &key.unread).map(|&(slot, _)| name(slot)));
        let body = program.section("constants").map_or(&[][..], |at| &program.sections[at].body[..]);
        let numbered = |stmt: &Stmt| matches!(stmt, Stmt::Set { value: Some(value), .. } if value.number(&program.nodes).is_some());
        for stmt in body.iter().filter(|stmt| !numbered(stmt)) {
            xxmi_program::written(std::slice::from_ref(stmt), &mut |slot| _ = written.insert(name(slot)));
        }
    }
    let told = |name: &str| !inputs.values.contains_key(name) && [&inputs.hosted, &inputs.theirs, &inputs.watching].iter().all(|set| !set.contains(name));
    declared(programs).into_iter().filter(|(name, _)| !written.contains(name) && told(name)).map(|(name, number)| (name.to_string(), num(number))).collect()
}

/// What `each` ini says of a name, where none says another thing of it.
pub fn agreed<'a, T: Clone + PartialEq + 'a>(each: impl Iterator<Item = &'a FxMap<String, T>>) -> FxMap<String, T> {
    let mut out: FxMap<String, T> = FxMap::default();
    let mut torn: FxSet<String> = FxSet::default();
    for one in each {
        for (name, value) in one {
            match out.get(name) {
                Some(had) if had != value => _ = torn.insert(name.clone()),
                Some(_) => {}
                None => _ = out.insert(name.clone(), value.clone()),
            }
        }
    }
    out.retain(|name, _| !torn.contains(name));
    out
}

fn among(name: &str, values: Option<&Vec<f64>>) -> Sym {
    let Some(values) = values.filter(|values| values.iter().all(|v| v.fract() == 0.0 && v.abs() < f64::from(i32::MAX))) else { return unknown() };
    values.iter().rev().fold(unknown(), |rest, &v| Diagram::compare(name, Compare::Eq, v as i32).select(&num(v), &rest))
}
