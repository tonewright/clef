// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a mod's ini says of the mod: the game object it targets, who made it, what it can be toggled into and
//! whether it is an entry point. Nothing here writes an ini.
//!
//! [`parse`] is permissive and lossy. Unknown sections are skipped, the dialect drifts between forks, and the caller
//! hands it `String::from_utf8_lossy` output because some exports are UTF-16 or a local codepage and only the ASCII
//! keywords matter.

mod parse;

#[cfg(test)]
mod tests;

pub use parse::parse;

/// What one ini says of its mod.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ModIni {
    /// `$object_guid` — identifies the game object the mod replaces.
    pub object_guid: Option<u32>,
    pub mesh_vertex_count: Option<u32>,
    pub shapekey_vertex_count: Option<u32>,

    /// From `[ResourceModName]` and friends. `None` when the author left the
    /// exporter's placeholders in place, which is the common case.
    pub name: Option<String>,
    pub author: Option<String>,
    pub description: Option<String>,
    pub link: Option<String>,

    /// `global persist $Foo` declarations — the variables toggles drive.
    pub variables: Vec<String>,

    /// The namespace the ini declares, verbatim and empty included ([`xxmi_syntax::Document::declared_namespace`]);
    /// `None` where it declares none.
    pub namespace: Option<String>,

    /// Whether any `[TextureOverride*]`, `[ShaderOverride*]` or `[ShaderRegex*]` section was seen.
    pub has_overrides: bool,
}

impl ModIni {
    /// Whether this looks like a mod's entry point rather than an include, a
    /// texture-only fragment, or a backup.
    pub fn is_entry_point(&self) -> bool {
        self.object_guid.is_some() || self.has_overrides
    }
}

