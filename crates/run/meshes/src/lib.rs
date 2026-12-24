// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! An ini that draws several objects, read as one [`Draws`] for each.
//!
//! A mesh is one vertex-buffer set: where a game's mod draws from several, each is its own mesh,
//! with its own vertex numbering and its own bones. The sets are told apart by the buffers the calls draw from.

use std::collections::BTreeMap;

use xxmi_ini::draw::{prefix, Buffer, ComponentInfo, Copied, Slot, STREAMS};
use xxmi_ini::{DrawCall, Draws};
use xxmi_syntax::SectionKind;

type Mesh = (Vec<Option<String>>, Option<(u32, u32)>);

/// One `Draws` for each vertex-buffer set the ini's calls draw from, each with its own name: what its resources
/// share, else its position in the ini. An ini that draws from one set is that set whole, named `""`. The game's
/// own parts it dresses come after, one for each name ([`ComponentInfo::own`]).
pub fn by_set(draws: &Draws) -> Vec<(String, Draws)> {
    if draws.components.iter().all(|c| c.own.is_none()) {
        return drawn_by_set(draws);
    }
    let (drawn, dressed) = dressed_apart(draws);
    let mut sets = drawn_by_set(&drawn);
    sets.extend(dressed);
    sets
}

fn drawn_by_set(draws: &Draws) -> Vec<(String, Draws)> {
    let own: Vec<Option<String>> = (0..STREAMS as u32).map(|slot| draws.buffers.vertex.get(&slot).map(|b| b.file.clone())).collect();
    let files = |call: &DrawCall| -> Vec<Option<String>> {
        let drawn: Vec<Option<String>> = call.source.vertex.iter().map(|b| b.as_ref().filter(|b| draws.declared.name(b)).map(|b| b.file.clone())).collect();
        match drawn.iter().all(Option::is_none) {
            true => own.clone(),
            false => drawn,
        }
    };
    let keyed = |call: &DrawCall| (files(call), copied(draws, call).map(|from| (call.component, from)));
    let mut groups: Vec<(Mesh, Vec<usize>)> = Vec::new();
    for (at, call) in draws.calls.iter().enumerate() {
        let key = keyed(call);
        match groups.iter_mut().find(|(had, _)| *had == key) {
            Some((_, calls)) => calls.push(at),
            None => groups.push((key, vec![at])),
        }
    }
    groups.sort_by_key(|((_, copied), _)| copied.is_some());
    if groups.len() < 2 {
        return vec![(String::new(), draws.clone())];
    }
    let mut named: Vec<String> = Vec::new();
    let mut parts: Vec<(String, Draws)> = groups
        .iter()
        .enumerate()
        .map(|(n, ((key, copied), calls))| {
            let set = draws.vertex_sets.iter().find(|set| key.iter().enumerate().all(|(slot, file)| set.buffers.get(&(slot as u32)).map(|b| &b.file) == file.as_ref() || file.is_none()));
            let said = set.and_then(|set| prefix(set.resources.values())).map(|p| match SectionKind::split(&p) {
                (SectionKind::Resource, rest) => rest.to_string(),
                _ => p.clone(),
            }).filter(|p| !p.is_empty());
            let mut name = said.unwrap_or_else(|| format!("set{}", n + 1));
            if named.contains(&name) {
                name = format!("{name}{}", n + 1);
            }
            named.push(name.clone());
            let mut part = part(draws, key, calls, n == 0);
            part.layers = draws.layers.iter().filter(|layer| keyed(layer) == (key.clone(), *copied)).cloned().collect();
            let from = copied.and_then(|(_, from)| draws.components.iter().find(|c| c.id == from));
            part.components.iter_mut().for_each(|c| c.copied = from.map(|from| Copied { hash: from.hash.clone(), first: from.match_first_index, count: from.match_index_count }));
            (name, part)
        })
        .collect();
    // What every name starts with is the mod's, not the object's: `claretbody` and `claretleg` are `body` and `leg`.
    let shared = parts.iter().skip(1).fold(parts[0].0.clone(), |had, (name, _)| had.chars().zip(name.chars()).take_while(|(a, b)| a == b).map(|(a, _)| a).collect::<String>());
    if shared.len() >= 3 && parts.iter().all(|(name, _)| name.len() > shared.len()) {
        for (name, _) in &mut parts {
            name.drain(..shared.len());
        }
    }
    parts
}

fn copied(draws: &Draws, call: &DrawCall) -> Option<u32> {
    let drawn = call.slots.iter().filter(|way| way.position != Slot::Nothing);
    let mut from = drawn.map(|way| match way.position {
        Slot::Copied(part) if part != call.component && draws.components.iter().any(|c| c.id == part && c.own.is_none()) => Some(part),
        _ => None,
    });
    let first = from.next()??;
    from.all(|part| part == Some(first)).then_some(first)
}

fn part(draws: &Draws, key: &[Option<String>], calls: &[usize], first: bool) -> Draws {
    let drawn: Vec<DrawCall> = calls.iter().map(|&at| draws.calls[at].clone()).collect();
    let by_file: BTreeMap<&str, &Buffer> = draws.vertex_sets.iter().flat_map(|set| set.buffers.values()).chain(draws.buffers.vertex.values()).map(|b| (b.file.as_str(), b)).collect();
    let vertex: BTreeMap<u32, Buffer> = key.iter().enumerate().filter_map(|(slot, file)| Some((slot as u32, (*by_file.get(file.as_deref()?)?).clone()))).collect();
    let mut counted: Vec<(&Buffer, usize)> = Vec::new();
    for index in drawn.iter().filter(|call| !call.condition.is_never()).filter_map(|call| call.source.index.as_ref()).filter(|b| draws.declared.name(b)) {
        match counted.iter_mut().find(|(had, _)| *had == index) {
            Some((_, times)) => *times += 1,
            None => counted.push((index, 1)),
        }
    }
    let index = counted.iter().max_by_key(|(_, times)| *times).map(|(b, _)| (*b).clone()).or_else(|| draws.buffers.index.clone());
    let components = draws.components.iter().filter(|c| drawn.iter().any(|call| call.component == c.id)).cloned().collect();
    let mut part = draws.clone();
    part.vertex_sets = draws.vertex_sets.iter().filter(|set| set.buffers.iter().all(|(slot, b)| vertex.get(slot) == Some(b))).cloned().collect();
    part.buffers.vertex = vertex;
    part.buffers.index = index;
    part.calls = drawn;
    part.components = components;
    if !first {
        part.removals.clear();
        part.skipped.clear();
    }
    part
}

fn dressed_apart(draws: &Draws) -> (Draws, Vec<(String, Draws)>) {
    let owned = |ids: &[u32], of: &[&ComponentInfo]| !ids.is_empty() && ids.iter().all(|id| of.iter().any(|c| c.id == *id));
    let theirs: Vec<&ComponentInfo> = draws.components.iter().filter(|c| c.own.is_some()).collect();
    let mut drawn = draws.clone();
    drawn.components.retain(|c| c.own.is_none());
    drawn.statements.retain(|said| !owned(&said.components, &theirs));
    drawn.textures.retain(|bound| !owned(&bound.components, &theirs));
    let mut parts: Vec<(String, Draws)> = Vec::new();
    for name in theirs.iter().filter_map(|c| c.own.as_deref()) {
        if parts.iter().any(|(had, _)| had == name) {
            continue;
        }
        let of: Vec<&ComponentInfo> = theirs.iter().copied().filter(|c| c.own.as_deref() == Some(name)).collect();
        let mut part = Draws { constants: draws.constants.clone(), hashes: draws.hashes.clone(), ..Draws::default() };
        part.components = of.iter().map(|c| (*c).clone()).collect();
        part.statements = draws.statements.iter().filter(|said| owned(&said.components, &of)).cloned().collect();
        part.textures = draws.textures.iter().filter(|bound| owned(&bound.components, &of)).cloned().collect();
        let number = |id: u32| of.iter().position(|c| c.id == id).map_or(id, |at| at as u32);
        for (at, c) in part.components.iter_mut().enumerate() {
            c.id = at as u32;
        }
        for said in &mut part.statements {
            said.components.iter_mut().for_each(|id| *id = number(*id));
        }
        for bound in &mut part.textures {
            bound.components.iter_mut().for_each(|id| *id = number(*id));
        }
        parts.push((name.to_string(), part));
    }
    (drawn, parts)
}
