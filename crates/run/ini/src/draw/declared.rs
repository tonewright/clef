// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A `[Resource*]` section's buffer, as it declares it.

use std::collections::{BTreeMap, BTreeSet};

use super::Buffer;

/// The files an ini's own `[Resource*]` sections name, by which a buffer is the ini's own or another's.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Declared(BTreeSet<String>);

impl Declared {
    pub(super) fn of(declared: &BTreeMap<String, Buffer>) -> Self {
        Self(declared.values().map(|buffer| buffer.file.to_ascii_lowercase()).collect())
    }

    /// Whether `buffer` is a file of the ini's own.
    pub fn name(&self, buffer: &Buffer) -> bool {
        self.0.contains(&buffer.file.to_ascii_lowercase())
    }
}

pub(super) fn file_of<'a>(name: &str, declared: &'a BTreeMap<String, Buffer>, filled: &BTreeMap<String, String>) -> Option<&'a Buffer> {
    super::filling(name, filled).find_map(|at| declared.get(at))
}

/// An array a `[Resource*]` section declares: how many elements, of the format it states.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Array {
    /// Its `array`.
    pub elements: u32,
    /// Its `format`, verbatim; empty where it states none.
    pub format: String,
}

pub(super) fn named<T>(document: &xxmi_syntax::Document, section: u32, declares: fn(&xxmi_program::Resource) -> Option<T>) -> Option<(String, T)> {
    let declared = declares(&xxmi_program::Resource::declared(document, section))?;
    let spelled = String::from_utf8_lossy(document.text(document.sections()[section as usize].name)).into_owned();
    Some((xxmi_syntax::SectionKind::split(&spelled).1.to_string(), declared))
}

impl Array {
    pub(super) fn declared_by(document: &xxmi_syntax::Document, name: &str) -> Option<Self> {
        Self::of(&xxmi_program::Resource::named(document, name)?)
    }

    pub(super) fn declared(document: &xxmi_syntax::Document, section: u32) -> Option<Self> {
        Self::of(&xxmi_program::Resource::declared(document, section))
    }

    fn of(resource: &xxmi_program::Resource) -> Option<Self> {
        Some(Array { elements: resource.array()?, format: resource.format.clone().unwrap_or_default() })
    }
}

impl Buffer {
    pub(super) fn declared_by(document: &xxmi_syntax::Document, name: &str) -> Option<Self> {
        xxmi_program::Resource::named(document, name).map(|resource| Self::of(&resource)).filter(|buffer| !buffer.file.is_empty())
    }

    pub(super) fn declared(document: &xxmi_syntax::Document, section: u32) -> Self {
        Self::of(&xxmi_program::Resource::declared(document, section))
    }

    fn of(resource: &xxmi_program::Resource) -> Self {
        Buffer { file: resource.file.clone().unwrap_or_default(), format: resource.format.clone().unwrap_or_default(), stride: resource.stride(), kind: resource.kind.clone().unwrap_or_default() }
    }
}
