// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The block of the merged skeleton each part takes, by the bone tables a mod declares part by part: each bone of a part
//! beside the slot it is merged at.

use std::collections::BTreeMap;

use dxgi_family::Element;
use xxmi_program::Resource;
use xxmi_syntax::{Document, Fate};

const BONE_MAP: &str = "resourcedrawbonemapcomponent";

/// Each part's first slot and bone count, by the part's number.
pub type Placed = BTreeMap<u32, (u32, u32)>;

/// Where the bone tables `source` declares place each part, `parts` naming each section's part; why, where they place none
/// so, and `None` where it declares none.
pub fn tabled(source: &str, document: &Document, parts: &BTreeMap<String, u32>) -> Option<Result<Placed, String>> {
    let maps = bone_maps(source, document);
    (!maps.is_empty()).then(|| ranges(maps, parts))
}

fn bone_maps(source: &str, document: &Document) -> BTreeMap<u32, Result<Vec<(u32, u32)>, String>> {
    let mut out = BTreeMap::new();
    for (at, section) in document.sections().iter().enumerate().filter(|(_, s)| s.fate == Fate::Kept) {
        let name = &source[section.name.from as usize..section.name.to as usize];
        let Some(n) = name.get(BONE_MAP.len()..).filter(|_| name[..BONE_MAP.len().min(name.len())].eq_ignore_ascii_case(BONE_MAP)).and_then(|n| n.parse().ok()) else { continue };
        let declared = Resource::declared(document, at as u32);
        let format = declared.format.as_deref().and_then(Element::parse);
        let numbers: Option<Vec<u32>> = declared.data.map(|data| data.split_ascii_whitespace().map(|n| n.parse().ok()).collect()).unwrap_or(None);
        let read = match numbers {
            _ if format.map(Element::word) != Some("R32G32_UINT") => Err(format!("[{name}] is not a table of R32G32_UINT pairs")),
            Some(numbers) if numbers.len() % 2 == 0 => Ok(numbers.as_chunks::<2>().0.iter().map(|pair| (pair[0], pair[1])).collect()),
            _ => Err(format!("[{name}] holds no whole pairs of numbers")),
        };
        out.insert(n, read);
    }
    out
}

fn ranges(maps: BTreeMap<u32, Result<Vec<(u32, u32)>, String>>, parts: &BTreeMap<String, u32>) -> Result<Placed, String> {
    let mut out = BTreeMap::new();
    let mut offset = 0u32;
    for (n, map) in maps {
        let map = map?;
        let part = parts.get(&format!("textureoverridecomponent{n}")).ok_or_else(|| format!("[ResourceDrawBoneMapComponent{n}] names a component no section draws"))?;
        let mut locals: Vec<u32> = map.iter().map(|&(local, _)| local).collect();
        locals.sort_unstable();
        if locals.iter().enumerate().any(|(at, &local)| local as usize != at) {
            return Err(format!("[ResourceDrawBoneMapComponent{n}] does not place each of its bones once"));
        }
        if let Some(&(local, slot)) = map.iter().find(|&&(local, slot)| slot != offset + local && slot >= offset) {
            return Err(format!("[ResourceDrawBoneMapComponent{n}] places bone {local} at {slot}, neither its own slot {} nor an earlier component's", offset + local));
        }
        out.insert(*part, (offset, map.len() as u32));
        offset += map.len() as u32;
    }
    Ok(out)
}
