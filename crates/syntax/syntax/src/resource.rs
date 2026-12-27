// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a `[Resource*]` section declares, each key read as the loader reads a setting.

use crate::Document;
pub use xxmi_answer::resource::{Resource, Rows, Texture};

/// The declaration of the kept section `section` of `document`.
pub fn resource_at(document: &Document, section: u32) -> Resource {
    let said = |key: &str| document.value(section, key).map(str::trim).filter(|value| !value.is_empty()).map(str::to_string);
    Resource {
        kind: said("type"),
        format: said("format"),
        file: said("filename"),
        stride: said("stride"),
        array: said("array"),
        width: said("width"),
        height: said("height"),
        data: said("data"),
        bind_flags: said("bind_flags"),
        color_space: said("color_space"),
    }
}

/// The declaration of the kept section headed `name`, any case.
pub fn resource_named(document: &Document, name: &str) -> Option<Resource> {
    document.section_named(name.as_bytes()).map(|at| resource_at(document, at))
}
