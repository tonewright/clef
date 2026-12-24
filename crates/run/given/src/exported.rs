// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use fx_hash::FxMap;
use xxmi_logic::symbolic::{num, unknown, Leaf, Sym};
use xxmi_logic::{Compare, Diagram};
use xxmi_program::Program;

use super::Inputs;

// A value is spelled over the inputs' names before it is joined, so it holds no input by slot and this one is free.
/// What a value reads as where it is no other than the variable's own.
pub const ITSELF: Leaf = Leaf::Input(u32::MAX);

/// What each variable of `program` the others may read holds over the `frames` it rests in, over the inputs' names.
pub fn exported(program: &Program, frames: Option<&[Vec<Option<Sym>>]>, (held, cells): (&[bool], &[String]), inputs: &Inputs) -> FxMap<String, Sym> {
    let mut out = FxMap::default();
    let Some(frames) = frames else { return out };
    let names = &program.index.names;
    for (slot, name) in names.iter().enumerate().filter(|(_, name)| !inputs.theirs.contains(*name)) {
        if !name.starts_with('\\') || held[slot] || !program.written_past_constants[slot] || inputs.hosted.contains(name) {
            continue;
        }
        let spell = |value: &Sym| {
            value.bind(|leaf| match leaf {
                Leaf::Input(at) => among(&cells[*at as usize], inputs.values.get(&cells[*at as usize])),
                Leaf::Sighted(_) | Leaf::Either(_) => unknown(),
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

fn among(name: &str, values: Option<&Vec<f64>>) -> Sym {
    let Some(values) = values.filter(|values| values.iter().all(|v| v.fract() == 0.0 && v.abs() < f64::from(i32::MAX))) else { return unknown() };
    values.iter().rev().fold(unknown(), |rest, &v| Diagram::compare(name, Compare::Eq, v as i32).select(&num(v), &rest))
}
