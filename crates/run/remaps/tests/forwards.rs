// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

fn part(component: u32, palette: u32, blend: &str) -> String {
    format!("[TextureOverrideComponent{component}]\nhash = 0a0b0c0d\nmatch_first_index = {}\nmatch_index_count = 6\nib = ResourceIndex\nvb0 = ResourcePosition\n{}", component * 6, draw(palette, blend))
}

fn draw(palette: u32, blend: &str) -> String {
    format!("vb4 = {blend}\nvs-cb4 = ref ResourceRemappedSkeletonComponent{palette}\ndrawindexed = 6, 0, 0\n")
}

fn forward(map: u32) -> String {
    format!("$\\WWMIv1\\blend_remap_id = {map}\n$\\WWMIv1\\vg_count = {}\nrun = CustomShader\\WWMIv1\\SkeletonRemapper\nResourceRemappedSkeletonComponent{map} = copy ResourcePaletteRW\n", 100 + map)
}

fn read(parts: &str) -> xxmi_answer::draws::Draws {
    read_by(r"CustomShader\WWMIv1\BlendRemapper", parts)
}

fn read_by(blender: &str, parts: &str) -> xxmi_answer::draws::Draws {
    crate::fixture::draws(&ini(blender, parts))
}

fn ini(blender: &str, parts: &str) -> String {
    let rewrite = |map: u32| format!("cs-t34 = ResourceReverse\ncs-t35 = ResourceVertices\nResourceBlendRW = copy ResourceBlend\ncs-u4 = ResourceBlendRW\n$\\WWMIv1\\blend_remap_id = {map}\nrun = {blender}\n");
    format!(
        "{parts}\n[Present]\ncs-u6 = ResourceMergedRW\nrun = CustomShader\\WWMIv1\\SkeletonMerger\nResourceMerged = copy ResourceMergedRW\n\
         {}{}\
         cs-t37 = ResourceForward\ncs-t38 = ResourceMerged\ncs-u5 = ResourcePaletteRW\n{}{}\n\
         [CustomShaderMine]\ncs = mine.hlsl\ndispatch = 1, 1, 1\n[ResourceMerged]\n[ResourceMergedRW]\n[ResourcePaletteRW]\n[ResourceBlendRW]\n[ResourceRemappedSkeletonComponent1]\n[ResourceRemappedSkeletonComponent2]\n\
         [ResourceForward]\nformat = R16_UINT\nfilename = Forward.buf\n[ResourceReverse]\nformat = R16_UINT\nfilename = Reverse.buf\n[ResourceVertices]\nformat = R16_UINT\nfilename = Vertices.buf\n\
         [ResourceIndex]\nformat = R32_UINT\nfilename = Index.buf\n[ResourcePosition]\nstride = 12\nfilename = Position.buf\n\
         [ResourceBlend]\nformat = R8_UINT\nstride = 16\nfilename = Blend.buf\n[ResourceOwnBlend]\nformat = R8_UINT\nstride = 16\nfilename = Own.buf\n",
        rewrite(1),
        rewrite(2),
        forward(1),
        forward(2),
    )
}

fn gathers(read: &xxmi_answer::draws::Draws) -> Vec<(&str, u32)> {
    read.remaps.gathers.iter().filter_map(|g| Some((g.name.as_str(), g.map?.0))).collect()
}

fn gathered(read: &xxmi_answer::draws::Draws) -> Vec<bool> {
    read.calls.iter().map(|call| gathers(read).iter().any(|(name, _)| call.skeleton.as_deref() == Some(*name))).collect()
}

#[test]
fn a_draw_by_ids_no_blend_pass_rewrote_gathers_at_a_map_one_rewrote() {
    let parts = part(1, 1, "ResourceOwnBlend") + &draw(1, "ResourceBlend");
    for blender in [r"CustomShader\WWMIv1\BlendRemapper", "CustomShaderMine"] {
        let mixed = read_by(blender, &parts);
        assert!(matches!(gathers(&mixed)[..], [(_, 1)]), "{blender}");
        assert_eq!(gathered(&mixed), [true, false], "{blender}");
        assert_eq!(mixed.calls.iter().map(|call| call.remapped).collect::<Vec<_>>(), [Some(false), Some(true)], "{blender}");
        assert_eq!(mixed.remaps.groups, BTreeMap::from([(1, (1, 101)), (2, (2, 102))]), "{blender}");
    }
}

#[test]
fn a_draw_reached_by_two_blends_is_said_to_go_through_the_remap_only_where_its_own_ids_were_rewritten() {
    let both = part(1, 1, "ResourceBlend").replace("vb4 = ResourceBlend\n", "vb4 = ResourceOwnBlend\nif $x == 1\nvb4 = ResourceBlend\nendif\n");
    let read = read(&(both + "[Constants]\nglobal persist $x = 0\n[KeyX]\nkey = x\ntype = cycle\n$x = 0, 1\n"));
    let ways: BTreeMap<Option<&str>, Option<bool>> = read.calls.iter().map(|call| (call.source.vertex[4].as_ref().map(|blend| blend.file.as_str()), call.remapped)).collect();
    assert_eq!(ways, BTreeMap::from([(Some("Blend.buf"), Some(true)), (Some("Own.buf"), Some(false))]));
}

#[test]
fn a_later_section_of_a_remapped_draw_binding_no_palette_is_not_said_to_read_the_skeleton_itself() {
    let later = "[TextureOverrideComponent1.Ribbon]\nhash = 0a0b0c0d\nmatch_first_index = 6\nmatch_index_count = 6\nmatch_priority = 1\ndrawindexed = 3, 0, 0\n";
    let remapped = |parts: &str| read(parts).calls.iter().map(|call| call.remapped).collect::<Vec<_>>();
    assert_eq!(remapped(&(part(1, 1, "ResourceBlend") + later)), [Some(true), None]);
}

#[test]
fn a_part_is_remapped_at_the_map_its_rewritten_draws_bind_and_at_none_where_every_draw_gathers() {
    let read = read(&(part(1, 2, "ResourceBlend") + &part(2, 1, "ResourceOwnBlend")));
    assert_eq!(read.remaps.groups, BTreeMap::from([(1, (2, 102))]));
    assert_eq!(read.remaps.lengths.get(&2), Some(&vec![512]));
}

#[test]
fn a_part_drawing_a_gather_and_the_merged_skeleton_is_remapped_at_none() {
    let merged = "vs-cb4 = ref ResourceMerged\ndrawindexed = 3, 0, 0\n";
    assert_eq!(read(&(part(1, 1, "ResourceOwnBlend") + merged)).remaps.groups, BTreeMap::from([(2, (2, 102))]));
}

#[test]
fn a_part_is_read_through_the_table_the_run_that_built_its_palette_bound() {
    let own = part(1, 1, "ResourceBlend") + &part(2, 2, "ResourceBlend");
    let shared = read(&own).remaps.tables;
    assert_eq!(shared, BTreeMap::from([(1, String::from("Forward.buf")), (2, String::from("Forward.buf"))]));
    let apart = own + "[ResourceSecond]\nformat = R16_UINT\nfilename = Second.buf\n";
    let second = crate::fixture::draws(&ini(r"CustomShader\WWMIv1\BlendRemapper", &apart).replace(&forward(2), &format!("cs-t37 = ResourceSecond\n{}", forward(2)))).remaps;
    assert_eq!(second.tables, BTreeMap::from([(1, String::from("Forward.buf")), (2, String::from("Second.buf"))]));
    assert_eq!(second.groups, BTreeMap::from([(1, (1, 101)), (2, (2, 102))]));
}
