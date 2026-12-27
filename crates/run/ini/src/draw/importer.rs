// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The importer's own tables, from the registers the passes that read them declare.
//!
//! A mod binds its remap and shape-key tables to a compute shader's registers and runs that shader; which register
//! is which belongs to the shader, so it is asked of the host, and a pass the host knows nothing about leaves its
//! buffers where they are -- bound, and read by nothing here. A resource that holds no file of its own is followed
//! the same way a draw's buffers are, because the tables are routinely copied once before the pass reads them. What a
//! pass rewrites is what its section last filled its output from: a mod may rewrite each stream in one scratch buffer.

use std::collections::BTreeMap;

use xxmi_framework_table::Importer;

use super::{buffer_of, Buffer, BufferSet, Draws};

impl BufferSet {
    /// The table of full bone ids a remap pass rewrites `blend` through, where one does.
    pub fn blend_remap_of(&self, blend: &Buffer) -> Option<&Buffer> {
        self.blend_remaps.get(&keyed(&blend.file))
    }

    /// The table of slots a remap pass rewrites `blend` through, where one does and none through another.
    pub fn blend_reverse_of(&self, blend: &Buffer) -> Option<&Buffer> {
        self.blend_reverses.get(&keyed(&blend.file))?.as_ref()
    }

    /// The table the mesh's own blend stream is rewritten through: the one a pass rewrites its own buffer through,
    /// else the first any remap pass binds.
    pub fn own_blend_remap(&self) -> Option<&Buffer> {
        self.vertex.values().find_map(|own| self.blend_remap_of(own)).or(self.blend_remap.as_ref())
    }
}

fn keyed(file: &str) -> String {
    file.to_ascii_lowercase()
}

pub(super) type Pass = (String, Vec<(u32, String)>, Vec<String>);

pub(super) fn importer_buffers(
    out: &mut Draws,
    passes: &[Pass],
    host: &dyn xxmi_host::Host,
    declared: &BTreeMap<String, Buffer>,
    filled: &BTreeMap<String, String>,
    described: &BTreeMap<String, Buffer>,
) {
    for (pass, bound, written) in passes {
        for (register, target) in bound {
            let Some(role) = host.framework().importer(pass, *register) else { continue };
            let Some(buffer) = buffer_of(target, declared, filled, described) else { continue };
            for blend in written.iter().filter_map(|written| buffer_of(written, declared, filled, described)) {
                match role {
                    Importer::BlendRemap => _ = out.buffers.blend_remaps.entry(keyed(&blend.file)).or_insert_with(|| buffer.clone()),
                    Importer::BlendReverse => {
                        let had = out.buffers.blend_reverses.entry(keyed(&blend.file)).or_insert_with(|| Some(buffer.clone()));
                        had.take_if(|had| !had.file.eq_ignore_ascii_case(&buffer.file));
                    }
                    _ => {}
                }
            }
            let slot = match role {
                Importer::BlendRemap => &mut out.buffers.blend_remap,
                Importer::BlendForward => &mut out.buffers.blend_forward,
                Importer::BlendReverse => &mut out.buffers.blend_reverse,
                Importer::ShapeOffsets => &mut out.buffers.shape_offset,
                Importer::ShapeVertexIds => &mut out.buffers.shape_vertex_id,
                Importer::ShapeVertexOffsets => &mut out.buffers.shape_vertex_offset,
            };
            // First wins, as a repeated declaration does: a mod runs the same pass once per component, binding
            // the same tables each time.
            slot.get_or_insert(buffer);
        }
    }
}

#[cfg(test)]
mod tests;
