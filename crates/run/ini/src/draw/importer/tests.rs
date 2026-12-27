// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::super::Buffer;

#[test]
fn a_blend_a_remap_pass_rewrites_through_tables_of_its_own_is_read_with_them() {
    let ini = "\
[ResourceSkinBlend]
type = Buffer
format = DXGI_FORMAT_R8_UINT
filename = Meshes/SkinB08_Blend.buf

[ResourceSkinVG]
type = Buffer
format = DXGI_FORMAT_R16_UINT
filename = Meshes/SkinB08_BlendRemapVertexVG.buf

[ResourceSkinSlots]
type = Buffer
format = DXGI_FORMAT_R16_UINT
filename = Meshes/Skin_BlendRemapReverse.buf

[ResourceSkinRW]

[CommandListSkin]
cs-t34 = ref ResourceSkinSlots
cs-t35 = ref ResourceSkinVG
ResourceSkinRW = copy ResourceSkinBlend
cs-u4 = ResourceSkinRW
run = CustomShader\\WWMIv1\\BlendRemapper
";
    let found = crate::fixture::draws(ini).buffers;
    let blend = Buffer { file: String::from("Meshes/SkinB08_Blend.buf"), ..Buffer::default() };
    assert_eq!(found.blend_remaps.get("meshes/skinb08_blend.buf").map(|b| b.file.as_str()), Some("Meshes/SkinB08_BlendRemapVertexVG.buf"));
    assert_eq!(found.blend_reverse_of(&blend).map(|b| b.file.as_str()), Some("Meshes/Skin_BlendRemapReverse.buf"));
    let shared = ini.replace("run = CustomShader", "run = CustomShader\\WWMIv1\\BlendRemapper\ncs-t34 = ref ResourceSkinVG\nrun = CustomShader");
    assert_eq!(crate::fixture::draws(&shared).buffers.blend_reverse_of(&blend), None);
}

#[test]
fn the_meshs_own_table_is_the_one_its_own_blend_is_rewritten_through_whichever_pass_runs_first() {
    let ini = r"
[TextureOverrideComponent0]
hash = 0266ab77
vb4 = ResourceOwnBlend
drawindexed = 12, 0, 0

[ResourceOwnBlend]
type = Buffer
format = DXGI_FORMAT_R8_UINT
filename = Meshes/Blend.buf

[ResourceOwnVG]
type = Buffer
format = DXGI_FORMAT_R16_UINT
filename = Meshes/BlendRemapVertexVG.buf

[ResourceSkinBlend]
type = Buffer
format = DXGI_FORMAT_R8_UINT
filename = Meshes/Skin_Blend.buf

[ResourceSkinVG]
type = Buffer
format = DXGI_FORMAT_R16_UINT
filename = Meshes/Skin_BlendRemapVertexVG.buf

[ResourceSkinRW]
[ResourceOwnRW]

[Present]
cs-t35 = ref ResourceSkinVG
ResourceSkinRW = copy ResourceSkinBlend
cs-u4 = ResourceSkinRW
run = CustomShader\WWMIv1\BlendRemapper
cs-t35 = ref ResourceOwnVG
ResourceOwnRW = copy ResourceOwnBlend
cs-u4 = ResourceOwnRW
run = CustomShader\WWMIv1\BlendRemapper
";
    let found = crate::fixture::draws(ini).buffers;
    assert_eq!(found.own_blend_remap().map(|b| b.file.as_str()), Some("Meshes/BlendRemapVertexVG.buf"));
}

#[test]
fn blends_a_mod_rewrites_in_turn_in_one_scratch_buffer_are_each_read_through_the_table_of_their_own_pass() {
    let resource = |name: &str, file: &str| format!("[Resource{name}]\ntype = Buffer\nformat = DXGI_FORMAT_R8_UINT\nfilename = {file}.buf\n");
    let rewrite = |of: &str| format!("cs-t34 = ref Resource{of}Slots\ncs-t35 = ref Resource{of}VG\nResourceRW = copy Resource{of}Blend\ncs-u4 = ref ResourceRW\nrun = CustomShader\\WWMIv1\\BlendRemapper\nResource{of}Remapped = copy ResourceRW\n");
    let files: String = ["Body", "Shoes"].iter().flat_map(|of| ["Blend", "VG", "Slots"].map(|what| resource(&format!("{of}{what}"), &format!("{of}{what}")))).collect();
    let found = crate::fixture::draws(&format!("{files}[ResourceRW]\n[ResourceBodyRemapped]\n[ResourceShoesRemapped]\n[Present]\n{}{}", rewrite("Body"), rewrite("Shoes"))).buffers;
    let read = |of: &str| {
        let blend = Buffer { file: format!("{of}Blend.buf"), ..Buffer::default() };
        [found.blend_remap_of(&blend), found.blend_reverse_of(&blend)].map(|table| table.map(|b| b.file.clone()))
    };
    assert_eq!(read("Body"), [Some(String::from("BodyVG.buf")), Some(String::from("BodySlots.buf"))]);
    assert_eq!(read("Shoes"), [Some(String::from("ShoesVG.buf")), Some(String::from("ShoesSlots.buf"))]);
}
