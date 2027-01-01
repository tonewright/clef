// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a mod's files lie for the reading of its custom shaders (`xxmi-shaded`): the walk's resources, the copies
//! between them and the folders of the inis read together.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::buffers::Buffers;
use super::ini::Ini;

pub(super) struct Placed<'a> {
    pub(super) files: &'a BTreeMap<Arc<str>, String>,
    pub(super) buffers: &'a Buffers,
    pub(super) ini: Ini<'a>,
}

impl xxmi_shaded::Place for Placed<'_> {
    fn file(&self, resource: &str) -> Option<String> {
        self.buffers.links(resource).find_map(|at| self.files.get(at)).cloned()
    }

    fn buffer(&self, resource: &str) -> Option<xxmi_shaded::ShaderBuffer> {
        let declared = self.buffers.links(resource).find_map(|at| self.buffers.named(at).or_else(|| self.ini.elsewhere.resources.declared(at, self.ini.namespace)))?;
        xxmi_shaded::ShaderBuffer::of(&declared.kind, &declared.format, declared.stride)
    }

    fn file_in(&self, program: usize, file: &str) -> String {
        self.ini.elsewhere.resources.moved_here(program, self.ini.here, file)
    }

    fn own_of(&self, program: usize) -> Option<&xxmi_shaded::Own> {
        self.ini.elsewhere.owns.get(program)
    }

    fn composed(&self) -> BTreeMap<String, String> {
        self.ini.elsewhere.composes.textures(self.ini.here)
    }

    fn copied(&self, resource: &str) -> Vec<String> {
        self.buffers.links(resource).map(str::to_string).collect()
    }
}

#[cfg(test)]
mod tests;
