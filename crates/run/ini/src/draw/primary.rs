// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The buffers a mesh draws from when no line says otherwise.

use std::collections::{BTreeMap, BTreeSet};

use xxmi_syntax::Register;

use super::{buffer_of, Buffer, DrawSource, Draws, STREAMS};

// Each slot falls back on its own: `Lupa - KMS Regensburg` binds `vb4` inside `if ResourceBlendBufferOverride === null`,
// which is a condition on a resource nothing here can settle, so no run of it carries a blend buffer -- and a mesh
// with no blend buffer has no skeleton to move it by.
pub(super) fn primary(
    out: &mut Draws,
    bound: &BTreeMap<(Register, u32), Vec<(String, u32)>>,
    declared: &BTreeMap<String, Buffer>,
    filled: &BTreeMap<String, String>,
    described: &BTreeMap<String, Buffer>,
) {
    let voted = |of: &dyn Fn(&DrawSource) -> Option<&Buffer>, with: Option<&Buffer>| -> Option<Buffer> {
        let mut counted: Vec<(&Buffer, u32)> = Vec::new();
        let sources = out.calls.iter().map(|call| &call.source).filter(|s| with.is_none() || at(s, 0) == with);
        for buffer in sources.filter_map(of).filter(|b| out.declared.name(b)) {
            match counted.iter_mut().find(|(had, _)| *had == buffer) {
                Some((_, times)) => *times += 1,
                None => counted.push((buffer, 1)),
            }
        }
        counted
            .iter()
            .fold(None::<(&Buffer, u32)>, |best, &(b, n)| match best {
                Some((_, m)) if m >= n => best,
                _ => Some((b, n)),
            })
            .map(|(b, _)| b.clone())
    };
    let position = voted(&|s| at(s, 0), None);
    let most = |slot: (Register, u32), of: &dyn Fn(&DrawSource) -> Option<&Buffer>| -> Option<Buffer> {
        let drawn = position.as_ref().and_then(|p| voted(of, Some(p))).or_else(|| voted(of, None));
        if drawn.is_some() {
            return drawn;
        }
        bound
            .get(&slot)?
            .iter()
            .filter(|(name, _)| buffer_of(name, declared, filled, described).is_some())
            .fold(None::<(&String, u32)>, |best, (name, n)| match best {
                Some((_, m)) if m >= *n => best,
                _ => Some((name, *n)),
            })
            .and_then(|(name, _)| buffer_of(name, declared, filled, described))
    };
    out.buffers.index = most((Register::Index, 0), &|s| s.index.as_ref());
    for slot in (0..STREAMS as u32).chain(bound.keys().filter(|(held, _)| *held == Register::Vertex).map(|(_, at)| *at)).collect::<BTreeSet<u32>>() {
        if let Some(buffer) = most((Register::Vertex, slot), &|s| at(s, slot)) {
            out.buffers.vertex.insert(slot, buffer);
        }
    }
}

fn at(source: &DrawSource, slot: u32) -> Option<&Buffer> {
    source.vertex.get(slot as usize).and_then(Option::as_ref)
}

#[cfg(test)]
mod tests;
