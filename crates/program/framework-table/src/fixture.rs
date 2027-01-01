// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The loader's own framework, which the tests of this crate and of the crates that read a mod under one run under.

use super::{Framework, Importer, Library, Merger, Pass, Remapped, Remapper, Slot, Writes};

/// The loader's own framework, with a library of slots, as tests run under it.
pub const LOADER: Framework = Framework {
    names: Framework::NONE.names,
    filters: None,
    namespaces: &["loader"],
    flags: &["object_detected", "mod_enabled", "mod_id", "active", "activecharacter", "state_id"],
    enabled: Some("mod_enabled"),
    constants: &[(r"\loader\mod_id", 0.0)],
    drives: &[
        (r"\loader\shapekey_id", Writes::ShapeKeyId),
        (r"\loader\shapekey_value", Writes::ShapeKeyValue),
        (r"\loader\custom_mesh_scale", Writes::MeshScale),
    ],
    importers: &[
        Pass { names: &["blendremapper"], register: 34, reads: Importer::BlendReverse },
        Pass { names: &["blendremapper"], register: 35, reads: Importer::BlendRemap },
        Pass { names: &["skeletonremapper"], register: 37, reads: Importer::BlendForward },
    ],
    merger: Some(Merger { names: &["skeletonmerger"], reads: "cs-cb8", writes: "cs-u6", offset: r"\loader\vg_offset", count: r"\loader\vg_count", read_at: "vs-cb4", bone_rows: 3, bone_buffer: Some(0xf02b_af77), marked_at: &["vs-cb4", "vs-cb3"], skeleton: "mergedskeleton", bone_map: "ResourceDrawBoneMapComponent" }),
    remapper: Some(Remapper {
        map: r"\loader\blend_remap_id",
        count: r"\loader\vg_count",
        length: (r"\loader\blend_remap_bone_count", 512.0),
        weights: r"\loader\weights_per_vertex_count",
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
    libraries: &[
        Library { namespace: "manager", slot: Some(Slot { declared: "managed_slot_id", active: "active_slot" }), spellings: &[], lists: &[] },
    ],
    composites: &[],
    dresses: false,
    pixel_registers: None,
    after_scene: &[],
};

/// An ult ring's ini: a flag its own override sets while it draws and `[Present]` clears.
pub const RING: &str = r"
namespace = ring
[Constants]
global $object_detected = 0
global persist $ultactive = 0
global $glow = 0

[Present]
post $object_detected = 0
if $object_detected == 0
    $ultactive = 0
else
    $ultactive = 1
endif
if $ultactive == 1
    $glow = 1
else
    $glow = 0
endif

[TextureOverrideRing]
hash = 703ef664
match_first_index = 0
match_index_count = 3
$object_detected = 1
drawindexed = 3, 0, 0
";
