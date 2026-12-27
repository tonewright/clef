// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use super::super::walked::{self, Entered, Walked};
use super::super::{DrawCall, Slot, Slots};
use crate::fixture::draws_of;

const SKIN: &str = "[Constants]\nglobal persist $skin = 0\n[KeySkin]\nkey = VK_F1\ntype = cycle\n$skin = 0,1\n";

fn worn(call: &DrawCall, skin: i32) -> Vec<&str> {
    let at = BTreeMap::from([(String::from("skin"), skin)]);
    let bound = call.bound.as_ref().expect("its ways followed");
    bound.iter().filter(|b| b.condition.holds(&at)).flat_map(|b| &b.registers).filter_map(|(_, r)| r.as_deref()).collect()
}

#[test]
fn a_draw_no_way_binds_a_sheet_at_wears_nothing_alone_or_drawn_in_several_branches() {
    let ini = format!(
        "{SKIN}[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nps-t0 = ResourceOwn\ndrawindexed = 3, 100, 0\n\
         [TextureOverrideComponent4]\nhash = aa\nmatch_first_index = 200\nhandling = skip\ndrawindexed = 3, 200, 0\n\
         [TextureOverrideComponent5]\nhash = aa\nmatch_first_index = 300\nhandling = skip\nif $skin == 0\n    drawindexed = 3, 300, 0\nelse\n    drawindexed = 3, 300, 0\nendif\n\
         [ResourceOwn]\nfilename = own.dds\n"
    );
    let calls = &draws_of(&[&ini])[0].calls;
    let bound = |first: u32| calls.iter().find(|c| c.first_index == first).and_then(|c| c.bound.clone());
    assert_eq!((bound(200), bound(300)), (Some(Vec::new()), Some(Vec::new())));
}

#[test]
fn each_draw_wears_what_its_ways_bound_before_it() {
    let ini = format!(
        "{SKIN}[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nps-t0 = ResourceOwn\ndrawindexed = 3, 100, 0\nrun = CommandListMaterials\ndrawindexed = 3, 103, 0\nrun = CommandListLate\n\
         [CommandListMaterials]\nif $skin == 0\n    ps-t0 = ResourceA\nelse\n    ps-t0 = ResourceB\nendif\n[CommandListLate]\nps-t0 = ResourceLate\n\
         [ResourceOwn]\nfilename = own.dds\n[ResourceA]\nfilename = a.dds\n[ResourceB]\nfilename = b.dds\n[ResourceLate]\nfilename = late.dds\n"
    );
    let calls = &draws_of(&[&ini])[0].calls;
    assert_eq!((worn(&calls[0], 0), worn(&calls[0], 1)), (vec!["resourceown"], vec!["resourceown"]));
    assert_eq!((worn(&calls[1], 0), worn(&calls[1], 1)), (vec!["resourcea"], vec!["resourceb"]));
}

#[test]
fn each_draw_wears_the_roles_a_librarys_list_last_set_or_its_registers_last_bound_before_it_and_none_before_the_first() {
    let ini = format!(
        "{SKIN}[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nResourceSaved = ref ps-t60\ndrawindexed = 3, 100, 0\n\
         Resource\\RabbitFX\\Diffuse = ref ResourceBody\nrun = CommandList\\RabbitFX\\SetTextures\ndrawindexed = 3, 103, 0\n\
         if $skin == 1\n    Resource\\RabbitFX\\Diffuse = ref ResourceJacket\n    run = CommandList\\RabbitFX\\SetTextures\nendif\ndrawindexed = 3, 106, 0\n\
         ps-t60 = ref ResourceSaved\ndrawindexed = 3, 109, 0\nps-t60 = ResourceBody\ndrawindexed = 3, 112, 0\n\
         [ResourceBody]\nfilename = body.dds\n[ResourceJacket]\nfilename = jacket.dds\n[ResourceSaved]\n"
    );
    let calls = &draws_of(&[&ini])[0].calls;
    let roles = |call: &DrawCall, skin: i32| -> Vec<String> {
        let at = BTreeMap::from([(String::from("skin"), skin)]);
        let bound = call.bound.as_ref().expect("its ways followed");
        bound.iter().filter(|b| b.condition.holds(&at)).flat_map(|b| &b.roles).filter_map(|(_, r)| r.clone()).collect()
    };
    assert!(roles(&calls[0], 0).is_empty());
    assert_eq!((roles(&calls[1], 0), roles(&calls[1], 1)), (vec![String::from("resourcebody")], vec![String::from("resourcebody")]));
    assert_eq!((roles(&calls[2], 0), roles(&calls[2], 1)), (vec![String::from("resourcebody")], vec![String::from("resourcejacket")]));
    assert!(roles(&calls[3], 0).is_empty() && roles(&calls[3], 1).is_empty());
    assert_eq!(roles(&calls[4], 1), [String::from("resourcebody")]);
}

#[test]
fn the_draws_after_a_list_another_ini_runs_wear_what_that_list_leaves_bound() {
    let part = "namespace = Mine\n[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nps-t0 = ResourceA\ndrawindexed = 3, 100, 0\nrun = CommandListRoute\ndrawindexed = 3, 103, 0\nps-t0 = ResourceB\ndrawindexed = 3, 106, 0\n[ResourceA]\nfilename = a.dds\n[ResourceB]\nfilename = b.dds\n";
    let routes = "namespace = Mine\n[CommandListRoute]\nResourceHeld = ref ps-t0\nps-t0 = ResourceMask\nrun = CustomShaderWater\nps-t0 = ResourceHeld\nps-t1 = ResourceMask\n[CustomShaderWater]\nps = water.hlsl\ndrawindexed = 3, 0, 0\n[ResourceMask]\nfilename = mask.dds\n[ResourceHeld]\n";
    let read = &draws_of(&[part, routes])[0];
    let worn = |first: u32| -> Vec<(u32, Option<String>)> {
        let call = read.calls.iter().find(|c| c.first_index == first).expect("drawn");
        call.bound.iter().flatten().flat_map(|way| way.registers.clone()).collect()
    };
    assert_eq!(worn(100), [(0, Some("resourcea".into()))]);
    assert_eq!(worn(103), [(0, Some("resourcea".into())), (1, Some(r"resource\mine\mask".into()))]);
    assert_eq!(worn(106), [(0, Some("resourceb".into())), (1, Some(r"resource\mine\mask".into()))]);
}

#[test]
fn a_draw_on_a_palette_its_mod_builds_draws_each_file_set_another_ini_declares_under_its_way_and_nothing_where_a_way_binds_nothing() {
    let part = "namespace = Mine\n[Constants]\nglobal persist $v = 0\n[KeyV]\nkey = VK_F1\ntype = cycle\n$v = 0,1,2\n[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandList\\Theirs\\Build\nrun = CommandListPick\nvs-cb4 = ref Resource\\Theirs\\Current\ndrawindexed = 3, 0, 0\n\
         [CommandListPick]\nif $v == 0\n    ib = Resource\\Theirs\\I0\n    vb0 = Resource\\Theirs\\P0\nelif $v == 1\n    ib = Resource\\Theirs\\I1\n    vb0 = Resource\\Theirs\\P1\nelse\n    ib = null\n    vb0 = Resource\\Theirs\\P1\nendif\n";
    let theirs = "namespace = Theirs\n[CommandListBuild]\ncs-u0 = ResourceCurrent\nrun = CustomShaderB\n[CustomShaderB]\ncs = b.hlsl\ndispatch = 1, 1, 1\n[ResourceCurrent]\n\
         [ResourceI0]\nformat = DXGI_FORMAT_R32_UINT\nfilename = I0.buf\n[ResourceI1]\nformat = DXGI_FORMAT_R32_UINT\nfilename = I1.buf\n[ResourceP0]\nstride = 12\nfilename = P0.buf\n[ResourceP1]\nstride = 12\nfilename = P1.buf\n";
    let every = part.replace("elif $v == 1", "else").replace("else\n    ib = null\n    vb0 = Resource\\Theirs\\P1\nendif", "endif");
    for part in [part, &every] {
        let read = crate::read_together_beside(&crate::fixture::WWMI, &[(crate::fixture::WWMI.names)()], &[(r"Mods\A\Part\part.ini", part), (r"Mods\A\Rig\theirs.ini", theirs)], &[], &Default::default(), &Default::default());
        let mut files: Vec<(String, String)> = read.draws[0].calls.iter().map(|c| (c.source.index.as_ref().unwrap().file.clone(), c.source.vertex[0].as_ref().unwrap().file.clone())).collect();
        files.sort();
        assert_eq!(files, [(String::from("../Rig/I0.buf"), String::from("../Rig/P0.buf")), (String::from("../Rig/I1.buf"), String::from("../Rig/P1.buf"))]);
    }
}

fn picked(pick: &str) -> Vec<DrawCall> {
    let part = format!("namespace = Mine\n[Constants]\nglobal persist $v = 0\n[KeyV]\nkey = VK_F1\ntype = cycle\n$v = 0,1\n[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandList\\Theirs\\Build\nrun = CommandListPick\nvs-cb4 = ref Resource\\Theirs\\Current\ndrawindexed = 3, 0, 0\n[CommandListPick]\n{pick}\n[ResourceOwnI]\nformat = DXGI_FORMAT_R32_UINT\nfilename = O.buf\n[ResourceOwnP]\nstride = 12\nfilename = P.buf\n");
    let theirs = "namespace = Theirs\n[CommandListBuild]\ncs-u0 = ResourceCurrent\nrun = CustomShaderB\n[CustomShaderB]\ncs = b.hlsl\ndispatch = 1, 1, 1\n[ResourceCurrent]\n";
    draws_of(&[&part, theirs]).swap_remove(0).calls
}

#[test]
fn a_way_binding_nothing_is_left_out_of_a_draw_on_a_built_palette_whatever_its_other_ways_bind() {
    let at = |v: i32| BTreeMap::from([(String::from(r"\mine\v"), v)]);
    for pick in ["if $v == 0\n    ib = null\nendif", "if $v == 0\n    vb0 = null\nendif", "if $v == 0\n    ib = null\nelse\n    ib = ResourceOwnI\n    vb0 = ResourceOwnP\nendif"] {
        let calls = picked(pick);
        assert_eq!(calls.len(), 1, "{pick}");
        assert_eq!((calls[0].condition.holds(&at(0)), calls[0].condition.holds(&at(1))), (false, true), "{pick}");
    }
}

#[test]
fn a_draw_on_a_built_palette_whose_buffers_are_not_to_be_read_is_counted() {
    let entered = Entered { entry: None, line: 0, beside: None, filed: None };
    let drawn = |position: Slot| Walked::new(DrawCall { slots: vec![Slots { index: Slot::File, position }], ..DrawCall::drawn(0, 0, 3, None) }, (0, 0), entered, Vec::new());
    let mut read = super::super::Draws::default();
    read.remaps.built.push(String::from("bones"));
    walked::given_out(&mut read, vec![drawn(Slot::Unread), drawn(Slot::File)], Vec::new());
    assert_eq!(read.remaps.undrawn, 1);
}

#[test]
fn each_draw_of_a_list_another_ini_holds_wears_what_is_bound_when_it_draws_under_that_inis_constants() {
    let part = "namespace = Mine\n[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandList\\Theirs\\Draw\n";
    let theirs = "namespace = Theirs\n[Constants]\nglobal persist $enabled = 1\n[CommandListDraw]\nif $enabled == 1\n    ps-t0 = ResourceHair\n    drawindexed = 3, 100, 0\n    ps-t0 = ResourceFace\n    drawindexed = 3, 103, 0\nendif\n[ResourceHair]\nfilename = hair.dds\n[ResourceFace]\nfilename = face.dds\n";
    let read = &draws_of(&[part, theirs])[0];
    let worn: Vec<_> = read.calls.iter().map(|c| (c.first_index, c.bound.iter().flatten().flat_map(|way| way.registers.clone()).collect::<Vec<_>>())).collect();
    assert_eq!(worn, [(100, vec![(0, Some(r"resource\theirs\hair".into()))]), (103, vec![(0, Some(r"resource\theirs\face".into()))])]);
}

const FILLED: [&str; 3] = [
    "namespace = Draw\n[CommandListBody]\nps-t3 = Resource\\Images\\BodyMorphed\ndrawindexed = 3, 100, 0\n",
    "namespace = Images\n[ResourceBody]\nfilename = body.dds\n[ResourceSkin]\nfilename = skin.dds\n[ResourceHair]\nfilename = hair.dds\n[ResourceBodyMorphed]\ntype = Texture2D\nmode = uav\n[ResourceHairMorphed]\nfilename = stale.dds\n",
    "namespace = Main\n[Constants]\nglobal persist $skin = 0\nglobal $init = 0\n[KeySkin]\nkey = VK_F1\ntype = cycle\n$skin = 0,1\n[Present]\nif $init == 0\n    run = CommandListInit\n    $init = 1\nendif\n\
     [CommandListInit]\nResource\\Images\\HairMorphed = copy Resource\\Images\\Hair\nif $skin == 0\n    Resource\\Images\\BodyMorphed = copy Resource\\Images\\Body\nelse\n    Resource\\Images\\BodyMorphed = copy Resource\\Images\\Skin\nendif\n",
];

#[test]
fn a_draw_wears_the_file_another_inis_present_copies_into_the_resource_it_binds_at_each_value_of_a_switch() {
    let part = "namespace = Mine\n[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandList\\Draw\\Body\n";
    let read = &draws_of(&[part, FILLED[0], FILLED[1], FILLED[2]])[0];
    let bound = read.calls[0].bound.as_ref().expect("its ways followed");
    let worn = |skin: i32| -> Vec<&str> {
        let at = BTreeMap::from([(String::from(r"\main\skin"), skin)]);
        bound.iter().filter(|b| b.condition.holds(&at)).flat_map(|b| &b.registers).filter_map(|(_, r)| r.as_deref()).collect()
    };
    assert_eq!((worn(0), worn(1)), (vec![r"resource\images\body"], vec![r"resource\images\skin"]));
}

#[test]
fn a_resource_an_ini_with_no_namespace_fills_is_its_own_and_no_other_inis_of_the_same_name() {
    let filler = "[ResourceTex]\n[ResourceSrc]\nfilename = a.dds\n[Present]\nResourceTex = copy ResourceSrc\n";
    let part = "[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nps-t0 = ResourceTex\ndrawindexed = 3, 100, 0\n[ResourceTex]\nfilename = b.dds\n";
    let read = &draws_of(&[part, filler])[0];
    let worn: Vec<_> = read.calls[0].bound.iter().flatten().flat_map(|way| way.registers.clone()).collect();
    assert_eq!(worn, [(0, Some(String::from("resourcetex")))]);
}

#[test]
fn a_hash_swap_of_a_resource_another_ini_fills_by_a_copy_swaps_in_the_copied_file() {
    let part = "namespace = Mine\n[TextureOverrideHair]\nhash = 000000bb\nthis = Resource\\Images\\HairMorphed\n";
    let read = &draws_of(&[part, FILLED[0], FILLED[1], FILLED[2]])[0];
    let swapped: Vec<(&str, Option<&str>)> = read.textures.iter().map(|t| (t.file.as_str(), t.hash.as_deref())).collect();
    assert_eq!(swapped, [("hair.dds", Some("000000bb"))]);
}

const SCREEN: [&str; 3] = [
    "namespace = Mine\n[Constants]\nglobal $object_detected = 0\n[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\n$object_detected = 1\nrun = CommandList\\Draw\\Body\n",
    "namespace = Draw\n[CommandListBody]\nps-t3 = ResourceWorld\nif $\\Vars\\screen == 1\n    ps-t3 = ResourceScreen\nendif\ndrawindexed = 3, 100, 0\n[ResourceWorld]\nfilename = world.dds\n[ResourceScreen]\nfilename = screen.dds\n",
    "namespace = Vars\n[Constants]\nglobal $screen\n",
];

fn worn_under(main: &str) -> Vec<(u32, Option<String>)> {
    let read = &draws_of(&[SCREEN[0], SCREEN[1], SCREEN[2], main])[0];
    read.calls[0].bound.iter().flatten().flat_map(|way| way.registers.clone()).collect()
}

#[test]
fn a_value_another_ini_computes_is_what_a_list_a_third_ini_holds_reads_in_the_draw_that_runs_it() {
    let main = "namespace = Main\n[Present]\n$\\Vars\\screen = 0\n";
    assert_eq!(worn_under(main), [(3, Some(String::from(r"resource\draw\world")))]);
}

#[test]
fn a_branch_that_only_moves_bound_sheets_between_registers_is_another_shaders_layout_and_read_without() {
    let part = "[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\n$screen = 1\nps-t3 = ResourceBody\nps-t2 = ResourceMaterial\nif $screen == 1\nBODY\nendif\ndrawindexed = 3, 100, 0\n[ResourceBody]\nfilename = body.dds\n[ResourceMaterial]\nfilename = material.dds\n[ResourceTemp]\n";
    let worn = |body: &str| -> Vec<(u32, Option<String>)> {
        let read = &draws_of(&[&part.replace("BODY", body)])[0];
        read.calls[0].bound.iter().flatten().flat_map(|way| way.registers.clone()).collect()
    };
    let (body, material) = (Some(String::from("resourcebody")), Some(String::from("resourcematerial")));
    assert_eq!(worn("ResourceTemp = ps-t2\nps-t2 = ps-t3\nps-t3 = ResourceTemp\nps-t5 = null"), [(2, material.clone()), (3, body.clone())]);
    assert_eq!(worn("ResourceTemp = ps-t2\nps-t2 = ps-t3\nps-t3 = ResourceTemp\nendif\nps-t2 = ResourceTemp\nif $screen == 1"), [(2, material.clone()), (3, body.clone())]);
    assert_eq!(worn("ps-t2 = ps-t3"), [(2, body.clone()), (3, body.clone())]);
    assert_eq!(worn("ResourceTemp = ps-t2\nps-t2 = ps-t3\npost ps-t3 = ResourceTemp"), [(2, body.clone()), (3, body)]);
}

#[test]
fn a_draw_of_a_list_another_ini_holds_wears_what_it_binds_at_each_value_of_a_switch_only_that_ini_declares() {
    let part = "namespace = Mine\n[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandList\\Theirs\\Draw\n";
    let theirs = "namespace = Theirs\n[Constants]\nglobal persist $hat = 0\n[KeyHat]\nkey = VK_F1\ntype = cycle\n$hat = 0,1\n[CommandListDraw]\nif $hat == 0\n    ps-t0 = ResourceBare\nelse\n    ps-t0 = ResourceHat\nendif\ndrawindexed = 3, 100, 0\n[ResourceBare]\nfilename = bare.dds\n[ResourceHat]\nfilename = hat.dds\n";
    let read = &draws_of(&[part, theirs])[0];
    let bound = read.calls[0].bound.as_ref().expect("its ways followed");
    let worn = |hat: i32| -> Vec<&str> {
        let at = BTreeMap::from([(String::from(r"\theirs\hat"), hat)]);
        bound.iter().filter(|b| b.condition.holds(&at)).flat_map(|b| &b.registers).filter_map(|(_, r)| r.as_deref()).collect()
    };
    assert_eq!((worn(0), worn(1)), (vec![r"resource\theirs\bare"], vec![r"resource\theirs\hat"]));
}
