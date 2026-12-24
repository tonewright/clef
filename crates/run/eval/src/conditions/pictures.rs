// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The picture filter each binding a run binds a picture at stands for.

use xxmi_program::{picture_of, PictureFilter};

use super::Conditions;

impl Conditions {
    /// Each binding's picture filter, by its position among the program's bindings: the `[Filter*]` whose first bind
    /// since the snapshot a run keeps there, `None` for any other binding.
    pub fn sheet_pictures(&self) -> Vec<Option<&PictureFilter>> {
        let filter = |name: &str| picture_of(name).and_then(|section| self.pictures.iter().find(|p| p.section == section));
        self.bindings().map(|name| filter(name)).collect()
    }
}
