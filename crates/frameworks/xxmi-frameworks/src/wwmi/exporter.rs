// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use serde::Deserialize;
use xxmi_framework_table::{Exporter, Extracted, Extraction};

pub(super) static WWMI_TOOLS: Exporter = Exporter { name: "WWMI-Tools", listing: "Metadata.json", read, object, part, key };

const COMPONENT: &str = "Component";

#[derive(Deserialize)]
struct Metadata {
    vertex_count: u32,
    components: Vec<Component>,
}

#[derive(Deserialize)]
struct Component {
    index_offset: u32,
    index_count: u32,
    vg_map: BTreeMap<u32, u32>,
}

fn read(text: &str) -> Result<Extraction, String> {
    let listed: Metadata = serde_json::from_str(text).map_err(|why| why.to_string())?;
    let parts = listed.components.into_iter().map(|c| Extracted { first: c.index_offset, count: c.index_count, groups: c.vg_map }).collect();
    Ok(Extraction { vertices: listed.vertex_count, parts })
}

// WWMI-Tools reads the last `component` and number of a name, so one the piece's own name holds would win.
fn part(name: &str) -> Option<u32> {
    let mut found = None;
    let mut rest = name;
    while let Some((_, number, after)) = component_in(rest) {
        found = number.parse().ok();
        rest = after;
    }
    found
}

fn object(part: u32, piece: &str) -> String {
    let mut own = String::new();
    let mut rest = piece;
    while let Some((before, _, after)) = component_in(rest) {
        own.push_str(before);
        rest = after;
    }
    own.push_str(rest);
    format!("{COMPONENT} {part} {}", own.trim()).trim_end().to_string()
}

fn component_in(name: &str) -> Option<(&str, &str, &str)> {
    let lower = name.to_ascii_lowercase();
    lower.match_indices("component").find_map(|(at, word)| {
        let after = name[at + word.len()..].trim_start_matches(['_', ' ', '-']);
        let rest = after.trim_start_matches(|c: char| c.is_ascii_digit());
        (rest.len() < after.len()).then(|| (&name[..at], &after[..after.len() - rest.len()], rest))
    })
}

fn key(number: u32) -> String {
    format!("Deform {number}")
}

#[cfg(test)]
#[path = "exporter_tests.rs"]
mod tests;
