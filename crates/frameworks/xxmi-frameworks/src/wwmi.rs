// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::OnceLock;

use xxmi_framework_table::{AfterScene, Framework, Importer, Merger, Pass, Remapped, Remapper, Writes};
use xxmi_tags::Filters;
use xxmi_syntax::link::{Registry, BUILT_IN, MAIN};

use crate::build::{filters as read_filters, registry, Ini};
use crate::{manager, rabbitfx, single_layer};

mod names;

/// WWMI: the loader Wuthering Waves mods are written for, with RabbitFX and ModManagerAGL beside it.
pub static WWMI: Framework = Framework {
    names,
    filters: Some(filters),
    namespaces: &["wwmiv1", r"shaderfixes\help.ini"],
    flags: &["object_detected", "mod_enabled", "mod_id", "active", "activecharacter", "state_id"],
    enabled: Some("mod_enabled"),
    // Core fires no mod's overrides while `enable_mods` is 0, its toggle of every mod: a mod is drawn only at 1.
    constants: &[(r"\wwmiv1\mod_id", 0.0), (r"\wwmiv1\enable_mods", 1.0)],
    drives: &[
        (r"\wwmiv1\shapekey_id", Writes::ShapeKeyId),
        (r"\wwmiv1\shapekey_value", Writes::ShapeKeyValue),
        (r"\wwmiv1\custom_mesh_scale", Writes::MeshScale),
    ],
    // Read by register, never by the resources' names: a mod that suffixes them (`ResourceShapeKeyOffsetBuffer1`)
    // was carried by nothing.
    importers: &[
        Pass { names: &["blendremapper"], register: 34, reads: Importer::BlendReverse },
        Pass { names: &["blendremapper"], register: 35, reads: Importer::BlendRemap },
        Pass { names: &["skeletonremapper"], register: 37, reads: Importer::BlendForward },
        Pass { names: &["shapekeyoverrider", "shapekeybatchoverrider"], register: 33, reads: Importer::ShapeOffsets },
        Pass { names: &["shapekeyloader", "loadshapekeys", "loadshapekeysbatch"], register: 0, reads: Importer::ShapeVertexIds },
        Pass { names: &["shapekeyloader", "loadshapekeys", "loadshapekeysbatch"], register: 1, reads: Importer::ShapeVertexOffsets },
    ],
    merger: Some(Merger { names: &["skeletonmerger"], reads: "cs-cb8", writes: "cs-u6", offset: r"\wwmiv1\vg_offset", count: r"\wwmiv1\vg_count", read_at: "vs-cb4", bone_rows: 3, bone_buffer: Some(0xf02b_af77), marked_at: &["vs-cb4", "vs-cb3"], skeleton: "mergedskeleton", bone_map: "ResourceDrawBoneMapComponent" }),
    remapper: Some(Remapper {
        map: r"\wwmiv1\blend_remap_id",
        count: r"\wwmiv1\vg_count",
        length: (r"\wwmiv1\blend_remap_bone_count", 512.0),
        weights: r"\wwmiv1\weights_per_vertex_count",
        skeleton: "cs-t38",
        palette: "cs-u5",
        ids: "vb4",
        exports: Remapped {
            palette: "ResourceRemappedSkeletonComponent",
            blend: "ResourceRemappedBlendBufferComponent",
            palette_worn: "ResourceMergedSkeletonOverride",
            blend_worn: "ResourceBlendBufferOverride",
        },
    }),
    libraries: &[rabbitfx::LIBRARY, manager::LIBRARY],
    composites: &[single_layer::COMPOSITE],
    dresses: false,
    // Every pixel range the game's root signatures declare is 64 wide; a ShaderRegex adds its own
    // registers past it, `t116` and up.
    pixel_registers: Some(64),
    after_scene: &[AfterScene { hash: 0xd1e5_c8a9_ecda_12e1, colour: "o0", depth: Some("ps-t1") }],
};

const INIS: [Ini; 4] = [
    Ini { path: MAIN, text: names::MAIN, main: true },
    Ini { path: "", text: BUILT_IN, main: true },
    Ini { path: r"Core\WWMI\WuWa-Model-Importer.ini", text: names::CORE, main: false },
    Ini { path: r"Core\WWMI\help.ini", text: crate::help::HELP, main: false },
];

fn names() -> &'static Registry {
    static NAMES: OnceLock<Registry> = OnceLock::new();
    NAMES.get_or_init(|| registry(&[&INIS, &rabbitfx::INIS]))
}

fn filters() -> &'static Filters {
    static FILTERS: OnceLock<Filters> = OnceLock::new();
    FILTERS.get_or_init(|| read_filters(&[&INIS, &rabbitfx::WUWA_FILTERS]))
}
