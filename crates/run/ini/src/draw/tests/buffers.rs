// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_buffer_a_draw_binds_keeps_its_file_format_and_stride() {
    let ini = "\
[TextureOverrideComponent0]
hash = 8d8097bc
vb0 = ResourceMesh
drawindexed = 3, 0, 0

[ResourceMesh]
type = Buffer
format = DXGI_FORMAT_R32G32B32_FLOAT
stride = 12
filename = 3f198ec6-7032-456b-8e13-8e2207ca9529.assets
";
    let position = draws(ini).buffers.vertex[&0].clone();
    assert_eq!(position.file, "3f198ec6-7032-456b-8e13-8e2207ca9529.assets");
    assert_eq!(position.format, "DXGI_FORMAT_R32G32B32_FLOAT");
    assert_eq!(position.stride, 12);
}

#[test]
fn a_missing_stride_is_reported_as_zero_rather_than_guessed() {
    let ini = "\
[TextureOverrideComponent0]
hash = 8d8097bc
ib = ResourceIndexBuffer
drawindexed = 3, 0, 0

[ResourceIndexBuffer]
type = Buffer
format = DXGI_FORMAT_R32_UINT
filename = Meshes/Index.buf
";
    assert_eq!(draws(ini).buffers.index.unwrap().stride, 0);
}

#[test]
fn every_slot_a_draw_binds_is_the_buffer_of_its_role_whatever_the_section_is_called() {
    let ini = "\
[TextureOverrideComponent0]
hash = 8d8097bc
ib = ResourceB
vb0 = ResourceA
vb1 = ResourceC
vb2 = ResourceD
vb12 = ResourceF
vb4 = ResourceE
drawindexed = 3, 0, 0

[ResourceA]
filename = a
[ResourceB]
filename = b
[ResourceC]
filename = c
[ResourceD]
filename = d
[ResourceE]
filename = e
[ResourceF]
filename = f
";
    let buffers = draws(ini).buffers;
    assert_eq!(buffers.vertex.get(&0).unwrap().file, "a");
    assert_eq!(buffers.index.unwrap().file, "b");
    assert_eq!(buffers.vertex.get(&1).unwrap().file, "c");
    assert_eq!(buffers.vertex.get(&2).unwrap().file, "d");
    assert_eq!(buffers.vertex.get(&12).unwrap().file, "f");
    assert_eq!(buffers.vertex.get(&4).unwrap().file, "e");
}

#[test]
fn a_buffer_nothing_binds_is_not_the_meshes_whatever_it_is_called() {
    let ini = "\
[TextureOverrideComponent0]
hash = 8d8097bc
vb4 = ResourceBlendBuffer
drawindexed = 3, 0, 0

[ResourceBlendBuffer]
format = DXGI_FORMAT_R8_UINT
stride = 16
filename = Meshes/Blend.buf
[ResourceBlendBufferNoStride]
format = DXGI_FORMAT_R8_UINT
filename = Meshes/Blend.buf
[ResourceIndexBuffer]
type = Buffer
stride = 12
filename = Meshes/Index.buf
";
    let buffers = draws(ini).buffers;
    assert_eq!(buffers.vertex.get(&4).unwrap().stride, 16);
    assert!(buffers.index.is_none());
}

#[test]
fn a_draw_between_a_rebind_and_its_restore_is_its_own_call_with_its_own_buffers() {
    let ini = "\
[Constants]
global persist $skirt = 0

[KeySkirt]
key = 1
$skirt = 0,1

[TextureOverrideComponent0]
hash = 8d8097bc
match_first_index = 0
match_index_count = 100
run = CommandListShared
if $skirt == 0
    drawindexed = 5, 0, 0
else
    vb0 = ResourceMiniPosition
    ib = ResourceMiniIndex
    drawindexed = 3, 0, 0
    vb0 = ResourcePosition
    ib = ResourceIndex
endif
drawindexed = 4, 5, 0

[CommandListShared]
ib = ResourceIndex
vb0 = ResourcePosition

[ResourceIndex]
filename = Meshes/Index.buf
[ResourcePosition]
filename = Meshes/Position.buf
[ResourceMiniIndex]
filename = Meshes/MiniIndex.buf
[ResourceMiniPosition]
filename = Meshes/MiniPosition.buf
";
    let found = draws(ini);
    let file = |buffer: &Option<Buffer>| buffer.as_ref().map(|b| b.file.clone());
    let calls: Vec<(u32, u32, Option<String>, Option<String>)> =
        found.calls.iter().map(|c| (c.count, c.first_index, file(&c.source.index), file(&c.source.vertex[0]))).collect();
    assert_eq!(
        calls,
        [
            (5, 0, Some("Meshes/Index.buf".into()), Some("Meshes/Position.buf".into())),
            (3, 0, Some("Meshes/MiniIndex.buf".into()), Some("Meshes/MiniPosition.buf".into())),
            (4, 5, Some("Meshes/Index.buf".into()), Some("Meshes/Position.buf".into())),
        ]
    );
    assert_eq!(found.buffers.index.unwrap().file, "Meshes/Index.buf");
    assert_eq!(found.buffers.vertex.get(&0).unwrap().file, "Meshes/Position.buf");
}

#[test]
fn one_line_whose_runs_bind_two_buffers_is_two_calls_each_under_its_own_condition() {
    let ini = "\
[Constants]
global persist $lod = 0

[KeyLod]
key = 1
$lod = 0,1

[TextureOverrideComponent0]
hash = 8d8097bc
if $lod == 0
    ib = ResourceHigh
else
    ib = ResourceLow
endif
drawindexed = 3, 0, 0

[ResourceHigh]
filename = Meshes/High.buf
[ResourceLow]
filename = Meshes/Low.buf
";
    let found = draws(ini);
    let mut calls: Vec<(String, Condition)> = found
        .calls
        .iter()
        .map(|c| (c.source.index.as_ref().unwrap().file.clone(), c.condition.clone()))
        .collect();
    calls.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(calls, [("Meshes/High.buf".to_string(), Condition::term("lod", Compare::Eq, 0)), ("Meshes/Low.buf".to_string(), Condition::term("lod", Compare::Ne, 0))]);
}

#[test]
fn a_resource_section_with_no_filename_declares_nothing() {
    let ini = "[ResourcePositionBuffer]\ntype = Buffer\nstride = 12\n";
    assert!(!draws(ini).buffers.vertex.contains_key(&0));
}

#[test]
fn the_importers_tables_are_the_ones_its_passes_read() {
    let ini = "\
[Resource_1f2e]
type = Buffer
format = DXGI_FORMAT_R16_UINT
filename = Meshes/a4b1.assets

[Resource_88aa]
type = Buffer
format = DXGI_FORMAT_R16_UINT
filename = Meshes/7c20.assets

[CommandListRemap]
cs-t34 = ref Resource_88aa
cs-t35 = ref Resource_1f2e
run = CustomShader\\WWMIv1\\BlendRemapper

[CommandListKeys]
cs-t0 = ResourceShapeKeyVertexIdBuffer
cs-t1 = ResourceShapeKeyVertexOffsetBuffer
run = CustomShader\\WWMIv1\\ShapeKeyLoader

[ResourceShapeKeyVertexIdBuffer]
type = Buffer
filename = Meshes/ids.buf

[ResourceShapeKeyVertexOffsetBuffer]
type = Buffer
filename = Meshes/deltas.buf
";
    let found = draws(ini).buffers;

    assert_eq!(found.blend_remap.map(|b| b.file), Some(String::from("Meshes/a4b1.assets")));
    assert_eq!(found.blend_reverse.map(|b| b.file), Some(String::from("Meshes/7c20.assets")));
    assert_eq!(found.shape_vertex_id.map(|b| b.file), Some(String::from("Meshes/ids.buf")));
    assert_eq!(found.shape_vertex_offset.map(|b| b.file), Some(String::from("Meshes/deltas.buf")));
    assert_eq!(found.blend_forward, None, "no pass reads a forward table here");
}

#[test]
fn a_table_no_pass_reads_is_not_carried() {
    let ini = "\
[ResourceBlendRemapVertexVGBuffer]
type = Buffer
format = DXGI_FORMAT_R16_UINT
filename = Meshes/BlendRemapVertexVG.buf
";
    assert_eq!(draws(ini).buffers.blend_remap, None);
}

#[test]
fn a_buffer_is_what_the_slot_binds_it_as() {
    let ini = "\
[TextureOverrideComponent0]
hash = c7aae00c
match_first_index = 0
match_index_count = 3
run = CommandListOverrideSharedResources
drawindexed = 3, 0, 0

[CommandListOverrideSharedResources]
ib = Resource_a8164aa08f
vb0 = Resource_52cda44115

[Resource_a8164aa08f]
type = Buffer
format = DXGI_FORMAT_R32_UINT
stride = 12
filename = Data/0f/d72ab396ae20.buf

[Resource_52cda44115]
type = Buffer
format = DXGI_FORMAT_R32G32B32_FLOAT
stride = 12
filename = Data/c9/ab4e61452fce.buf
";
    let buffers = draws(ini).buffers;
    assert_eq!(buffers.index.unwrap().file, "Data/0f/d72ab396ae20.buf");
    assert_eq!(buffers.vertex.get(&0).unwrap().file, "Data/c9/ab4e61452fce.buf");
}

#[test]
fn a_picture_named_like_a_colour_buffer_does_not_become_one() {
    let ini = "\
[CommandListOverrideSharedResources]
vb3 = ResourceColorBuffer

[ResourceColorBuffer]
type = Buffer
stride = 4
filename = Meshes/Color.buf

[ResourceBorderColor]
filename = res/Border.png
";
    assert_eq!(draws(ini).buffers.vertex.get(&3).unwrap().file, "Meshes/Color.buf");
}

#[test]
fn restoring_a_saved_slot_is_not_a_binding() {
    let ini = "\
[CommandListOverrideSharedResources]
ResourceBypassVB0 = ref vb0
vb0 = ResourcePositionBuffer

[CommandListCleanupSharedResources]
vb0 = ref ResourceBypassVB0

[ResourcePositionBuffer]
type = Buffer
stride = 12
filename = Meshes/Position.buf
";
    assert_eq!(draws(ini).buffers.vertex.get(&0).unwrap().file, "Meshes/Position.buf");
}

#[test]
fn a_slot_bound_twice_to_the_same_resource_is_one_answer() {
    let ini = "\
[CommandListOverrideSharedResources]
ib = Resource_a8164aa08f

[CommandListSomethingElse]
ib = Resource_a8164aa08f

[Resource_a8164aa08f]
type = Buffer
stride = 12
filename = Data/0f/d72ab396ae20.buf
";
    assert_eq!(draws(ini).buffers.index.unwrap().file, "Data/0f/d72ab396ae20.buf");
}
