// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a mod's files lie for the reading of its custom shaders (`xxmi-shaded`): the walk's resources, the copies
//! between them and the folders of the inis read together.

use std::collections::BTreeMap;
use std::sync::Arc;

pub(super) struct Placed<'a> {
    pub(super) files: &'a BTreeMap<Arc<str>, String>,
    pub(super) filled: &'a BTreeMap<String, String>,
    pub(super) declared: &'a BTreeMap<String, super::Buffer>,
    pub(super) namespace: Option<&'a str>,
    pub(super) inis: (&'a super::lists::Elsewhere<'a>, usize),
}

impl xxmi_shaded::Place for Placed<'_> {
    fn file(&self, resource: &str) -> Option<String> {
        super::filling(resource, self.filled).find_map(|at| self.files.get(at)).cloned()
    }

    fn buffer(&self, resource: &str) -> Option<xxmi_shaded::ShaderBuffer> {
        let declared = super::filling(resource, self.filled).find_map(|at| self.declared.get(at).or_else(|| self.inis.0.declared(at, self.namespace)))?;
        xxmi_shaded::ShaderBuffer::of(&declared.kind, &declared.format)
    }

    fn file_in(&self, program: usize, file: &str) -> String {
        self.inis.0.moved_here(program, self.inis.1, file)
    }

    fn own_of(&self, program: usize) -> Option<&xxmi_shaded::Own> {
        self.inis.0.owns.get(program)
    }

    fn composed(&self) -> BTreeMap<String, String> {
        self.inis.0.composes.textures(self.inis.1)
    }

    fn copied(&self, resource: &str) -> Vec<String> {
        super::filling(resource, self.filled).map(str::to_string).collect()
    }
}

#[cfg(test)]
mod tests;
