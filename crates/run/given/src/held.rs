// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use fx_hash::FxMap;

use xxmi_logic::symbolic::{Leaf, Sym};
use xxmi_program::{shared_binding, Program};

use super::Holds;

// An ini declaring no namespace names its resources by its path, so a bare name is no other ini's.
fn shared(name: &str) -> bool {
    name.starts_with("resource\\")
}

/// Lays what `held` says over `fallback`, the bindings' own from `slots` on, each resource a number by its place: the
/// names of the program's bindings and of `theirs`, and those outside both that one of them holds.
pub fn given(fallback: &mut [Sym], slots: usize, (program, theirs): (&Program, &[String]), held: &FxMap<String, Holds>) -> (Vec<String>, Vec<String>) {
    let places: Vec<String> = (0..program.index.bindings.len()).map(|at| shared_binding(program, at)).chain(theirs.iter().cloned()).collect();
    let mut outside: Vec<String> = Vec::new();
    let read: Vec<(usize, &Holds)> = places.iter().enumerate().filter(|(_, name)| shared(name)).filter_map(|(at, name)| Some((at, held.get(name)?))).collect();
    if read.is_empty() {
        return (places, outside);
    }
    let mut number: FxMap<&str, f64> = FxMap::default();
    for (at, name) in places.iter().enumerate().rev() {
        number.insert(name, at as f64 + 2.0);
    }
    for name in read.iter().flat_map(|(_, holds)| holds.leaves()) {
        if !number.contains_key(name.as_str()) {
            outside.push(name.clone());
            number.insert(name, (places.len() + outside.len() - 1) as f64 + 2.0);
        }
    }
    for (at, holds) in read {
        fallback[slots + at] = holds.map(|name| Leaf::Num(number[name.as_str()]));
    }
    (places, outside)
}

/// What each resource of the load set holds over the `frames` a program rests in, where it is one thing in all of them.
pub fn rest(places: &[String], outside: &[String], slots: usize, frames: Option<&[Vec<Option<Sym>>]>) -> FxMap<String, Holds> {
    let mut out = FxMap::default();
    let Some(frames) = frames else { return out };
    let named = |leaf: &Leaf| match *leaf {
        Leaf::Num(n) => {
            let at = xxmi_bound::standing(n)?;
            places.get(at).or_else(|| outside.get(at.checked_sub(places.len())?)).filter(|name| shared(name))
        }
        _ => None,
    };
    for (at, name) in places.iter().enumerate().filter(|(_, name)| shared(name)) {
        let Some(Some(first)) = frames.first().map(|values| &values[slots + at]) else { continue };
        if frames.iter().any(|values| values[slots + at].as_ref() != Some(first)) {
            continue;
        }
        if first.leaves().any(|leaf| named(leaf).is_none()) || first.support().iter().any(|var| !var.starts_with('\\')) {
            continue;
        }
        let holds = first.map(|leaf| named(leaf).cloned().unwrap_or_default());
        if holds.constant() != Some(name) {
            out.insert(name.clone(), holds);
        }
    }
    out
}
