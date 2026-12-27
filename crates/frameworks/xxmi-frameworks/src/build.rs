// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_program::Filters;
use xxmi_syntax::link::{File, LoadSet, Registry};
use xxmi_syntax::{Document, Origin};

pub(crate) struct Ini {
    pub(crate) path: &'static str,
    pub(crate) text: &'static str,
    pub(crate) main: bool,
}

pub(crate) fn filters(inis: &[&[Ini]]) -> Filters {
    Filters::read(&inis.iter().flat_map(|group| group.iter()).map(|ini| ini.text).collect::<Vec<_>>())
}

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
