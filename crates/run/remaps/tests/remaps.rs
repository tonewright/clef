// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_remaps::{Length, Remaps};

fn remapped(head: &str, list: &str) -> Remaps {
    crate::fixture::draws(&format!("{head}\n[Present]\nrun = CommandListRemap\n\n[CommandListRemap]\n{list}")).remaps
}

fn palette(map: u32, count: u32, length: &str) -> String {
    let stated = if length.is_empty() { String::new() } else { format!("$\\WWMIv1\\blend_remap_bone_count = {length}\n") };
    format!(
        "$\\WWMIv1\\blend_remap_id = {map}\n$\\WWMIv1\\vg_count = {count}\n{stated}run = CustomShader\\WWMIv1\\SkeletonRemapper\n\
         ResourceRemappedSkeletonComponent{map} = copy ResourceRemappedSkeletonRW\n{stated}run = CustomShader\\WWMIv1\\SkeletonRemapper\n\
         ResourceExtraRemappedSkeletonComponent{map} = copy ResourceExtraRemappedSkeletonRW\n"
    )
}

#[test]
fn a_map_is_as_long_as_the_length_its_skeleton_remapper_ran_at_before_its_palette_was_copied() {
    let read = remapped("", &(palette(0, 3, "539") + &palette(1, 4, "1024.0") + &palette(2, 5, "")));
    assert_eq!(read.lengths, BTreeMap::from([(0, vec![539]), (1, vec![1024]), (2, vec![512])]));
    assert_eq!(read.groups, BTreeMap::from([(0, (0, 3)), (1, (1, 4)), (2, (2, 5))]));
    assert!(!read.unread);
    let spelled = remapped("", &palette(0, 3, "539").replace("ResourceRemapped", "resourceremapped"));
    assert_eq!(spelled.groups, BTreeMap::from([(0, (0, 3))]), "a name is one however its letters are cased");
    let theirs = remapped("", &palette(0, 3, "539").replace("WWMIv1\\blend_remap_bone_count", "Mine\\blend_remap_bone_count"));
    assert_eq!(theirs.lengths, BTreeMap::from([(0, vec![512])]));
    let left = remapped("[TextureOverrideLeft]\nhash = 0a0b0c0d\n$\\WWMIv1\\blend_remap_bone_count = 1024\n", &palette(0, 3, ""));
    assert_eq!(left.lengths, BTreeMap::from([(0, vec![512])]));
}

#[test]
fn a_palette_copied_after_a_run_nothing_reaches_names_no_map() {
    let never = "[CommandListNever]\n$\\WWMIv1\\blend_remap_id = 1\nrun = CustomShader\\WWMIv1\\SkeletonRemapper\nResourceRemappedSkeletonComponent1 = copy ResourceRemappedSkeletonRW\n";
    let read = remapped(never, &palette(0, 3, ""));
    assert_eq!((read.groups, read.unread), (BTreeMap::from([(0, (0, 3))]), true));
    let uncopied = crate::fixture::draws("[Present]\n$\\WWMIv1\\weights_per_vertex_count = 8\nrun = CustomShader\\WWMIv1\\BlendRemapper\n");
    assert_eq!(uncopied.remaps, Remaps::default());
}

#[test]
fn a_map_length_is_the_value_the_loader_computes_at_the_run() {
    let global = remapped("[Constants]\nglobal $size = 544\n", &palette(0, 3, "$size"));
    let expression = remapped("[Constants]\nglobal $size = 272\n", &palette(0, 3, "$size * 2"));
    let elsewhere = remapped("[CommandListSize]\n$\\WWMIv1\\blend_remap_bone_count = 544\n", &palette(0, 3, "").replacen("run = CustomShader", "run = CommandListSize\nrun = CustomShader", 1));
    let namespaced = remapped("namespace = Slap\n[Constants]\nglobal $size = 544\n", &palette(0, 3, "$size"));
    for read in [global, expression, elsewhere, namespaced] {
        assert_eq!((read.lengths, read.unread), (BTreeMap::from([(0, vec![544])]), false));
    }
    let switched = remapped("[Constants]\nglobal persist $size = 539\n[KeySize]\nkey = VK_F1\ntype = cycle\n$size = 539,544\n", &palette(0, 3, "$size"));
    assert_eq!((switched.lengths, switched.unread), (BTreeMap::from([(0, vec![539, 544])]), false));
}

#[test]
fn the_component_a_palette_belongs_to_is_the_one_it_is_copied_to_or_drawn_under() {
    let list = r"
$\WWMIv1\blend_remap_id = 0
$\WWMIv1\vg_count = 196
run = CustomShader\WWMIv1\SkeletonRemapper
ResourceRemappedSkeletonComponent3 = copy ResourceRemappedSkeletonRW
$\WWMIv1\blend_remap_id = 1
$\WWMIv1\vg_count = 34
run = CustomShader\WWMIv1\SkeletonRemapper
ResourceRemappedSkeletonComponent5 = copy ResourceRemappedSkeletonRW
[textureoverridecomponent4] ; the hands
resourcemergedskeletonoverride = ref ResourceRemappedSkeletonComponent5
[TextureOverrideComponent5]
ResourceMergedSkeletonOverride = ref ResourceRemappedSkeletonComponent5
";
    assert_eq!(remapped("", list).groups, BTreeMap::from([(3, (0, 196)), (4, (1, 34)), (5, (1, 34))]));
}

#[test]
fn a_blend_remapper_of_the_mods_own_lays_its_maps_out_as_its_tables_do() {
    let blend = |run: &str| {
        let list = format!("$\\WWMIv1\\blend_remap_id = 0\nrun = {run}\n$\\WWMIv1\\blend_remap_id = 2\nrun = {run}\n") + &palette(0, 3, "");
        remapped("[CustomShaderWWMIExtendedBlendRemapper]\ncs = x.hlsl\ndispatch = 1, 1, 1\n", &list)
    };
    let (theirs, own, copied) = (blend(r"CustomShader\WWMIv1\BlendRemapper"), blend(r"CustomShader\Mine\BlendRemapper"), blend("CustomShaderWWMIExtendedBlendRemapper"));
    assert!(!theirs.own && own.own && copied.own);
    assert_eq!((theirs.maps, own.maps, copied.maps), (3, 3, 3));
    assert_eq!((theirs.rewritten, own.rewritten, remapped("", &palette(0, 3, "")).rewritten), (3, 3, 0));
    assert_eq!(theirs.blends, BTreeMap::from([(0, vec![512]), (2, vec![512])]));
    let unread = remapped("", &(String::from("$\\WWMIv1\\blend_remap_bone_count = 1.5\n$\\WWMIv1\\blend_remap_id = 0\nrun = CustomShader\\WWMIv1\\BlendRemapper\n") + &palette(0, 3, "")));
    assert_eq!(unread.blends, BTreeMap::new());
}

#[test]
fn a_remapper_another_of_the_mods_inis_declares_is_read_at_its_runs() {
    let core = "namespace = UnnamedModCore\n[CustomShaderBlendRemapper]\ncs = b.hlsl\ndispatch = 1, 1, 1\n[CustomShaderSkeletonRemapper]\ncs = s.hlsl\ndispatch = 1, 1, 1\n";
    let list = "$\\WWMIv1\\blend_remap_id = 1\nrun = CustomShader\\WWMIv1\\BlendRemapper\n".replace("WWMIv1\\Blend", "UnnamedModCore\\Blend") + &palette(1, 47, "").replace("WWMIv1\\Skeleton", "UnnamedModCore\\Skeleton");
    let ini = format!("[Present]\nrun = CommandListRemap\n\n[CommandListRemap]\n{list}");
    let read = &crate::fixture::draws_of(&[&ini, core])[0].remaps;
    assert_eq!((read.own, read.maps, &read.groups), (true, 2, &BTreeMap::from([(1, (1, 47))])));
}

#[test]
fn a_gather_of_the_mods_own_is_known_by_its_registers_and_read_with_the_table_it_gathers_a_drawn_palette_through_else_marks_its_part_unread() {
    let ini = r"
[TextureOverrideComponent0]
hash = 0a0b0c0d
match_first_index = 0
match_index_count = 6
ib = ResourceIndexBuffer
vb0 = ResourcePositionBuffer
vs-cb4 = ResourceBodyPalette
drawindexed = 6, 0, 0

[Present]
ResourceMerged = copy ResourceMergedRW
cs-t37 = ResourceBodyMap
cs-t38 = ResourceMerged
cs-u5 = ResourceBodyPaletteRW
run = CustomShaderBodyGather
ResourceBodyPalette = copy ResourceBodyPaletteRW

[CustomShaderBodyGather]
cs = Shaders/Gather.hlsl
dispatch = 4, 1, 1

[ResourceMerged]
[ResourceMergedRW]
type = RWBuffer
format = R32G32B32A32_FLOAT
array = 768
[ResourceBodyMap]
type = Buffer
format = R16_UINT
filename = Meshes/Body/Palette.buf
[ResourceBodyPalette]
[ResourceBodyPaletteRW]
type = RWBuffer
format = R32G32B32A32_FLOAT
array = 768
[ResourceIndexBuffer]
format = DXGI_FORMAT_R32_UINT
filename = Meshes/Index.buf
[ResourcePositionBuffer]
stride = 12
filename = Meshes/Position.buf
";
    let read = crate::fixture::draws(ini);
    let gathers: Vec<_> = read.remaps.gathers.iter().map(|g| (g.palette.as_str(), g.skeleton.as_str(), g.table.file.as_deref().unwrap_or_default(), g.table.format.as_deref().unwrap_or_default())).collect();
    assert_eq!(gathers, [("resourcebodypaletterw", "resourcemergedrw", "Meshes/Body/Palette.buf", "R16_UINT")]);
    assert_eq!(read.calls[0].skeleton.as_deref(), Some("resourcebodypalette"));
    let unread = |ini: &str| {
        let read = crate::fixture::draws(ini);
        (read.remaps.gathers.len(), read.remaps.unread_gathers, read.components[0].unread_bones.is_some())
    };
    assert_eq!(unread(ini), (1, vec![], false));
    assert_eq!(unread(&ini.replace("cs-t38 = ResourceMerged\n", "")), (0, vec![], false));
    assert_eq!(unread(&ini.replace("filename = Meshes/Body/Palette.buf\n", "")), (0, vec![String::from("resourcebodypalette")], true));
}

const TRANSPLANT: &str = r"
[TextureOverrideComponent3]
hash = 0a0b0c0d
match_first_index = 0
match_index_count = 6
ResourceMergedSkeletonOverride = ref ResourceRemappedSkeletonComponent3
vb4 = ResourceUniformBlend
vs-cb4 = ref ResourceMergedSkeletonOverride
ib = ResourceIndexBuffer
vb0 = ResourcePositionBuffer
drawindexed = 6, 0, 0

[Present]
cs-u6 = ResourceMergedSkeletonRW
run = CustomShader\WWMIv1\SkeletonMerger
ResourceMergedSkeletonRemap = copy ResourceMergedSkeletonRW
ResourceRemappedSkeletonRW = copy ResourceMergedSkeletonRW
cs-t37 = ResourceUniformForward
$\WWMIv1\blend_remap_id = 1
$\WWMIv1\vg_count = 122
cs-t38 = ResourceMergedSkeletonRemap
cs-u5 = ResourceRemappedSkeletonRW
run = CustomShader\WWMIv1\SkeletonRemapper
ResourceRemappedSkeletonComponent3 = copy ResourceRemappedSkeletonRW

[ResourceMergedSkeletonOverride]
[ResourceRemappedSkeletonComponent3]
[ResourceMergedSkeletonRemap]
[ResourceRemappedSkeletonRW]
type = RWBuffer
format = R32G32B32A32_FLOAT
array = 1536
[ResourceMergedSkeletonRW]
type = RWBuffer
format = R32G32B32A32_FLOAT
array = 1536
[ResourceUniformForward]
type = Buffer
format = DXGI_FORMAT_R16_UINT
filename = Meshes/Forward.buf
[ResourceUniformBlend]
format = DXGI_FORMAT_R8_UINT
stride = 16
filename = Meshes/Blend.buf
[ResourceIndexBuffer]
format = DXGI_FORMAT_R32_UINT
filename = Meshes/Index.buf
[ResourcePositionBuffer]
stride = 12
filename = Meshes/Position.buf
";

#[test]
fn a_skeleton_remap_no_blend_pass_rewrote_ids_for_is_a_gather_its_draws_read_through_the_copy_they_bind() {
    let read = crate::fixture::draws(TRANSPLANT);
    let gathers: Vec<_> = read.remaps.gathers.iter().map(|g| (g.name.as_str(), g.palette.as_str(), g.skeleton.as_str(), g.table.file.as_deref().unwrap_or_default(), g.map)).collect();
    assert_eq!(gathers, [("resourceremappedskeletoncomponent3", "resourceremappedskeletonrw", "resourcemergedskeletonrw", "Meshes/Forward.buf", Some((1, Length::Stated(512))))]);
    assert_eq!(read.calls[0].skeleton.as_deref(), Some("resourceremappedskeletoncomponent3"));
    assert_eq!(read.remaps.groups, BTreeMap::new());
}

#[test]
fn two_runs_writing_one_palette_are_two_gathers_each_at_its_own_map() {
    let second = "ResourceRemappedSkeletonComponent3 = copy ResourceRemappedSkeletonRW\n$\\WWMIv1\\blend_remap_id = 0\nrun = CustomShader\\WWMIv1\\SkeletonRemapper\nResourceRemappedSkeletonComponent4 = copy ResourceRemappedSkeletonRW\n";
    let two = crate::fixture::draws(&TRANSPLANT.replace("ResourceRemappedSkeletonComponent3 = copy ResourceRemappedSkeletonRW\n", second));
    let each: Vec<_> = two.remaps.gathers.iter().map(|g| (g.name.as_str(), g.map)).collect();
    assert_eq!(each, [("resourceremappedskeletoncomponent3", Some((1, Length::Stated(512)))), ("resourceremappedskeletoncomponent4", Some((0, Length::Stated(512))))]);
    let shared = crate::fixture::draws(&TRANSPLANT.replace("ResourceRemappedSkeletonComponent3 = copy ResourceRemappedSkeletonRW\n", "$\\WWMIv1\\blend_remap_id = 0\nrun = CustomShader\\WWMIv1\\SkeletonRemapper\n"));
    assert_eq!(shared.remaps.gathers.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["resourceremappedskeletonrw", "resourceremappedskeletonrw at line 25"]);
}

#[test]
fn a_gather_reads_its_map_at_the_length_its_run_states() {
    let stated = crate::fixture::draws(&TRANSPLANT.replace("$\\WWMIv1\\vg_count = 122\n", "$\\WWMIv1\\vg_count = 122\n$\\WWMIv1\\blend_remap_bone_count = 300\n"));
    assert_eq!(stated.remaps.gathers.iter().map(|g| g.map).collect::<Vec<_>>(), [Some((1, Length::Stated(300)))]);
}

#[test]
fn a_skeleton_remap_whose_map_a_blend_remap_rewrote_is_read_through_the_mod_s_tables() {
    let rewritten = TRANSPLANT.replace("cs-t37 = ResourceUniformForward\n", "cs-t37 = ResourceUniformForward\nrun = CustomShader\\WWMIv1\\BlendRemapper\n");
    let wwmi = crate::fixture::draws(&rewritten);
    assert!(wwmi.remaps.gathers.is_empty());
    assert_eq!(wwmi.remaps.groups, BTreeMap::from([(3, (1, 122))]));
    let other = TRANSPLANT.replace("cs-t37 = ResourceUniformForward\n", "cs-t37 = ResourceUniformForward\n$\\WWMIv1\\blend_remap_id = 0\nrun = CustomShader\\WWMIv1\\BlendRemapper\n");
    assert_eq!(crate::fixture::draws(&other).remaps.gathers.iter().map(|g| g.map).collect::<Vec<_>>(), [Some((1, Length::Stated(512)))]);
}

#[test]
fn a_gather_whose_map_takes_several_values_leaves_its_part_unread() {
    let keyed = TRANSPLANT.replace("$\\WWMIv1\\blend_remap_id = 1\n", "$\\WWMIv1\\blend_remap_id = $outfit\n") + "[Constants]\nglobal $outfit = 0\n[KeyOutfit]\nkey = VK_F5\ntype = cycle\n$outfit = 0,1\n";
    let read = crate::fixture::draws(&keyed);
    assert_eq!((read.remaps.gathers.len(), read.remaps.unread_gathers.len(), read.components.iter().any(|c| c.unread_bones.is_some())), (0, 1, true));
    let second = "ResourceRemappedSkeletonComponent3 = copy ResourceRemappedSkeletonRW\nrun = CustomShader\\WWMIv1\\SkeletonRemapper\nResourceRemappedSkeletonComponent4 = copy ResourceRemappedSkeletonRW\n";
    let two = crate::fixture::draws(&keyed.replace("ResourceRemappedSkeletonComponent3 = copy ResourceRemappedSkeletonRW\n", second));
    assert_eq!(two.remaps.unread_gathers, ["resourceremappedskeletoncomponent3", "resourceremappedskeletoncomponent4"]);
}

#[test]
fn the_influence_count_is_the_one_the_first_blend_run_reads() {
    let weights = |set: &str| {
        let list = format!("{set}\n$\\WWMIv1\\blend_remap_id = 0\nrun = CustomShader\\WWMIv1\\BlendRemapper\n$\\WWMIv1\\weights_per_vertex_count = 4\nrun = CustomShader\\WWMIv1\\BlendRemapper\n");
        remapped("", &(list + &palette(0, 3, ""))).weights
    };
    assert_eq!(weights(r"$\WWMIv1\weights_per_vertex_count = 8"), 8);
    assert_eq!(weights(r"$\Mine\weights_per_vertex_count = 8"), 4);
}

#[test]
fn tables_lay_a_map_as_their_length_over_the_maps_and_no_maps_lay_none() {
    assert_eq!(Remaps { maps: 2, ..Remaps::default() }.laid(1024).next(), Some(512));
    assert_eq!(Remaps::default().laid(1024).next(), None);
}

#[test]
fn a_parts_blend_override_names_the_map_the_blend_pass_wrote_it_with_and_only_one() {
    let pass = |map: u32, part: u32| {
        format!("$\\WWMIv1\\blend_remap_id = {map}\nrun = CustomShader\\WWMIv1\\BlendRemapper\nResourceRemappedBlendBufferComponent{part} = copy ResourceRemappedBlendBufferRW\n")
    };
    let part = |id: u32, overrides: &str| format!("[TextureOverrideComponent{id}]\nhash = 0a0b0c0d\n{overrides}\n");
    let named = |of: u32| format!("ResourceBlendBufferOverride = ref ResourceRemappedBlendBufferComponent{of}\n");
    let heads = part(3, &named(1)) + &part(4, &(named(1) + &named(2))) + &part(5, &named(9));
    let read = remapped(&heads, &(pass(0, 1) + &pass(1, 2)));
    assert_eq!(read.blended, BTreeMap::from([(3, 0)]));
    let copy = |part: u32| format!("ResourceRemappedBlendBufferComponent{part} = copy ResourceRemappedBlendBufferRW\n");
    let left = remapped(&(part(3, &named(1)) + &part(6, &named(7))), &(pass(0, 1) + &copy(7)));
    assert_eq!(left.blended, BTreeMap::from([(3, 0)]), "a copy whose own pass is gone names no map");
    let elsewhere = remapped(&part(6, &named(7)), &(pass(0, 1) + "[CommandListOther]\n" + &copy(7)));
    assert_eq!(elsewhere.blended, BTreeMap::new(), "a pass says nothing of a copy in another section");
    let own = "$\\WWMIv1\\blend_remap_id = 0\ncs-t34 = ResourceReverse\ncs-t35 = ResourceVG\ncs-u4 = ResourceRW\nrun = CustomShaderMine\nResourceRemappedBlendBufferComponent1 = copy ResourceRW\n";
    assert_eq!(remapped(&format!("{}[CustomShaderMine]\ncs = mine.hlsl\n", part(3, &named(1))), own).blended, BTreeMap::new());
}

#[test]
fn a_table_a_remapper_of_the_mods_own_reads_holds_every_map_it_is_run_at() {
    let core = "namespace = Mine\n[CustomShaderSkeletonRemapper]\ncs = s.hlsl\ndispatch = 1, 1, 1\n";
    let second = "ResourceRemappedSkeletonComponent3 = copy ResourceRemappedSkeletonRW\n$\\WWMIv1\\blend_remap_id = 6\nrun = CustomShader\\WWMIv1\\SkeletonRemapper\n";
    let ini = TRANSPLANT.replace("ResourceRemappedSkeletonComponent3 = copy ResourceRemappedSkeletonRW\n", second);
    let maps = |ini: &str| crate::fixture::draws_of(&[ini, core])[0].remaps.gathers.iter().filter_map(|g| Some(g.map?.1)).collect::<Vec<_>>();
    assert_eq!(maps(&ini.replace("WWMIv1\\Skeleton", "Mine\\Skeleton")), [Length::Over(7, 0), Length::Over(7, 0)]);
    assert_eq!(maps(&ini), [Length::Stated(512), Length::Stated(512)]);
}

#[test]
fn a_tables_length_is_shared_by_the_maps_its_runs_name_else_by_those_a_blend_run_names() {
    let laid = |maps: usize, rewritten: usize| Remaps { maps, rewritten, ..Remaps::default() }.laid(4096).collect::<Vec<_>>();
    assert_eq!((laid(2, 4), laid(6, 4), laid(6, 0), laid(6, 5)), (vec![2048, 1024, 2048], vec![1024, 682], vec![682], vec![682]));
    assert_eq!((laid(0, 4), laid(0, 0)), (vec![1024], vec![]));
}

#[test]
fn a_tables_own_maps_lay_it_out_where_a_mod_ships_several() {
    let of = |tables: &[(u32, &str)]| Remaps {
        maps: 4,
        rewritten: 4,
        maps_of: tables.iter().map(|&(maps, file)| (file.to_string(), maps)).collect(),
        groups: BTreeMap::from([(0, (1, 3)), (1, (3, 3))]),
        tables: BTreeMap::from([(0, String::from("Day.buf")), (1, String::from("Night.buf"))]),
        ..Remaps::default()
    };
    let both = of(&[(2, "Day.buf"), (6, "Night.buf")]);
    assert_eq!([0, 1, 2].map(|part| both.over(part)), [Some(Length::Over(2, 2)), Some(Length::Over(6, 4)), None]);
    assert_eq!(of(&[(2, "Day.buf")]).over(0), None);
}
