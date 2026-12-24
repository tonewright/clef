// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

/// The Blender add-on a framework's mods are exported with: what it reads of a character beside the scene, and the
/// names it finds a piece and a shape key by.
#[derive(Debug)]
pub struct Exporter {
    /// Its name, as a person knows it.
    pub name: &'static str,
    /// The file of an extraction's folder that lists a character's parts.
    pub listing: &'static str,
    /// Reads the text of `listing`.
    pub read: fn(&str) -> Result<Extraction, String>,
    /// The name of an object it takes as a piece of part `n` of the extraction, from the piece's own name.
    pub object: fn(u32, &str) -> String,
    /// The part of the extraction it takes an object of this name as a piece of; none for one it takes as none.
    pub part: fn(&str) -> Option<u32>,
    /// The name of a shape key it takes as the game's key `n`.
    pub key: fn(u32) -> String,
}

/// A character's mesh as an exporter extracted it from the game: its first level's vertices and its parts in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extraction {
    pub vertices: u32,
    pub parts: Vec<Extracted>,
}

/// A part of an [`Extraction`]: its range of the game's indices, and the vertex group each bone of its palette is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extracted {
    pub first: u32,
    pub count: u32,
    pub groups: BTreeMap<u32, u32>,
}
