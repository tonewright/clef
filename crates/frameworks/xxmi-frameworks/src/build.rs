// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_program::Filters;
use xxmi_syntax::link::{File, LoadSet, Registry};
use xxmi_syntax::{Document, Origin};

/// One ini of a framework, as the loader names it: the names it declares are all a registry keeps of it.
pub(crate) struct Ini {
    pub(crate) path: &'static str,
    pub(crate) text: &'static str,
    pub(crate) main: bool,
}

/// The tags the inis' sections give shaders and textures, read as a mod's own are.
pub(crate) fn filters(inis: &[&[Ini]]) -> Filters {
    Filters::read(&inis.iter().flat_map(|group| group.iter()).map(|ini| ini.text).collect::<Vec<_>>())
}

/// The names the inis declare, registered as the loader registers them.
pub(crate) fn registry(inis: &[&[Ini]]) -> Registry {
    let files = inis
        .iter()
        .flat_map(|group| group.iter())
        .map(|ini| {
            let origin = if ini.main { Origin::Main } else { Origin::Included };
            File { path: ini.path.to_string(), document: Document::parse(ini.text.as_bytes(), origin), origin }
        })
        .collect();
    Registry::of(&LoadSet::new(files))
}
