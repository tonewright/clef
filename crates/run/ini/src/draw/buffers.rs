// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The buffers an ini's `[Resource*]` sections declare, each found by the name a line binds, through whatever fills it.

use std::collections::BTreeMap;

use super::fills::filling;
use super::Buffer;

pub(super) struct Buffers {
    declared: BTreeMap<String, Buffer>,
    filled: BTreeMap<String, String>,
    described: BTreeMap<String, Buffer>,
}

impl Buffers {
    pub(super) fn new(declared: BTreeMap<String, Buffer>, filled: BTreeMap<String, String>) -> Self {
        let halved = declared.values().any(|buffer| buffer.format.is_empty() || buffer.stride == 0);
        let described = if halved { describes(&declared) } else { BTreeMap::new() };
        Self { declared, filled, described }
    }

    pub(super) fn every(&self) -> impl Iterator<Item = &Buffer> {
        self.declared.values()
    }

    pub(super) fn named(&self, section: &str) -> Option<&Buffer> {
        self.declared.get(section)
    }

    pub(super) fn links<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> {
        filling(name, &self.filled)
    }

    pub(super) fn declared(&self, name: &str) -> Option<&Buffer> {
        filling(name, &self.filled).find_map(|link| self.named(link))
    }

    pub(super) fn buffer(&self, name: &str) -> Option<Buffer> {
        let mut buffer = self.declared(name)?.clone();
        if !buffer.format.is_empty() && buffer.stride != 0 {
            return Some(buffer);
        }
        if let Some(said) = self.described.get(&buffer.file.to_ascii_lowercase()) {
            if buffer.format.is_empty() {
                buffer.format = said.format.clone();
            }
            if buffer.stride == 0 {
                buffer.stride = said.stride;
            }
        }
        Some(buffer)
    }
}

// A file declared twice is one file: WWMI's blend remapper binds the same `Blend.buf` with the stride left off, as a
// compute pass reads it raw, and hands its output to the draw, so the section bound may state half of what a vertex is.
fn describes(declared: &BTreeMap<String, Buffer>) -> BTreeMap<String, Buffer> {
    let mut out: BTreeMap<String, Buffer> = BTreeMap::new();
    for buffer in declared.values() {
        let said = out.entry(buffer.file.to_ascii_lowercase()).or_insert_with(|| buffer.clone());
        if said.format.is_empty() {
            said.format = buffer.format.clone();
        }
        if said.stride == 0 {
            said.stride = buffer.stride;
        }
    }
    out
}
