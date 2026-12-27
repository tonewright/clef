// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A `[Resource*]` section's buffer, as it declares it.

pub use xxmi_answer::draws::{Array, Declared};

pub(super) fn named<T>(document: &xxmi_syntax::Document, section: u32, declares: fn(&xxmi_syntax::Resource) -> Option<T>) -> Option<(String, T)> {
    let declared = declares(&xxmi_syntax::resource_at(document, section))?;
    let spelled = String::from_utf8_lossy(document.text(document.sections()[section as usize].name)).into_owned();
    Some((xxmi_syntax::SectionKind::split(&spelled).1.to_string(), declared))
}
