// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use crate::fixture::draws_of;

const PART: &str = "namespace = Mine\n[Constants]\nglobal persist $top = 0\n[KeyTop]\nkey = VK_F1\ntype = cycle\n$top = 0,1\n[TextureOverrideComponent4]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nif $top == 0\n    run = CommandList\\Theirs\\DrawComp4\nendif\n";

#[test]
fn a_part_draws_what_a_list_another_ini_of_the_mod_declares_in_its_namespace_draws() {
    let lists = "namespace = Theirs\n[CommandListDrawComp4]\nif ps == 1001\n    ps-t1 = ResourceFace\nendif\ndrawindexed = 30, 100, 0\nrun = CustomShaderLace\n[CustomShaderLace]\ndrawindexed = 6, 130, 0\n[ResourceFace]\n";
    let read = draws_of(&[PART, lists]);
    let calls: Vec<_> = read[0].calls.iter().map(|c| (c.component, c.first_index, c.count)).collect();
    assert_eq!(calls, [(4, 100, 30), (4, 130, 6)]);
    let at = |top: i32| read[0].calls[0].condition.holds(&BTreeMap::from([(String::from(r"\mine\top"), top)]));
    assert!(at(0) && !at(1));
    assert!(read[1].calls.is_empty());
    assert!(draws_of(&[PART, &lists.replace("namespace = Theirs", "namespace = Other")])[0].calls.is_empty());
    let body = format!("{PART}[TextureOverrideComponent4.Body]\nhash = aa\nmatch_first_index = 100\nmatch_priority = 10\nrun = CommandList\\Theirs\\Body\n");
    let read = draws_of(&[&body, &format!("{lists}[CommandListBody]\nrun = CommandListBodyDraw\n[CommandListBodyDraw]\ndrawindexed = 12, 200, 0\n")]);
    assert!(read[0].calls.iter().any(|c| (c.first_index, c.count) == (200, 12)));
}

const SKIN: &str = "[Constants]\nglobal persist $skin = 0\n[KeySkin]\nkey = VK_F1\ntype = cycle\n$skin = 0,1\n";

#[test]
fn a_role_a_list_states_is_every_part_whose_section_reaches_that_list_and_its_draws_wear_it() {
    let part = format!(
        "namespace = Mine\n{SKIN}global $layout = 0\n\
         [TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandListProbe\nrun = CommandListDrawUpper\n\
         [TextureOverrideComponent5]\nhash = aa\nmatch_first_index = 200\nhandling = skip\nrun = CommandListMaterialUpper\ndrawindexed = 30, 200, 0\n\
         [TextureOverrideComponent6]\nhash = aa\nmatch_first_index = 300\nhandling = skip\nrun = CommandListBind\ndrawindexed = 30, 300, 0\n\
         [CommandListProbe]\n$layout = 0\nif ps-t1 == 83.5\n    $layout = 1\nendif\n\
         [CommandListDrawUpper]\nrun = CommandListMaterialUpper\ndrawindexed = 30, 100, 0\n\
         [CommandListMaterialUpper]\nif $skin == 0\n    Resource\\RabbitFX\\Diffuse = ref Resource\\Shared\\Blue\nelse\n    Resource\\RabbitFX\\Diffuse = ref Resource\\Shared\\White\nendif\nrun = CommandListBind\n\
         [CommandListBind]\nif $layout == 1\n    ps-t3 = ref Resource\\RabbitFX\\Diffuse\nendif\nrun = CommandList\\RabbitFX\\SetTextures\n"
    );
    let tags = "namespace = Tags\n[TextureOverrideUpperBC3]\nmatch_first_index = 100\nmatch_index_count = 30\nmatch_type = Texture2D\nmatch_format = BC3_UNORM\nfilter_index = 83.5\n";
    let sheets = "namespace = Shared\n[ResourceBlue]\nfilename = blue.dds\n[ResourceWhite]\nfilename = white.dds\n";
    let read = &draws_of(&[&part, tags, sheets])[0];
    let worn = |resource: &str, skin: i32| {
        let at = BTreeMap::from([(String::from(r"\mine\skin"), skin)]);
        let stated = read.statements.iter().filter(|s| s.resource == resource && s.role == Some(xxmi_program::Role::new("diffuse")));
        stated.map(|s| (s.components.clone(), s.binds && s.condition.holds(&at))).collect::<Vec<_>>()
    };
    assert_eq!(worn(r"resource\shared\blue", 0), [(vec![3, 5], true)]);
    assert_eq!(worn(r"resource\shared\blue", 1), [(vec![3, 5], false)]);
    assert_eq!(worn(r"resource\shared\white", 1), [(vec![3, 5], true)]);
}

#[test]
fn a_role_a_list_sets_through_a_resource_it_points_is_stated_as_the_file_that_resource_points_at() {
    let ini = format!(
        "{SKIN}[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandListDress\ndrawindexed = 3, 100, 0\n\
         [CommandListDress]\nif $skin == 0\n    ResourceHeld = ref ResourceA\nelse\n    ResourceHeld = ref ResourceB\nendif\nResource\\RabbitFX\\Diffuse = ref ResourceHeld\nrun = CommandList\\RabbitFX\\SetTextures\n\
         [ResourceHeld]\n[ResourceA]\nfilename = a.dds\n[ResourceB]\nfilename = b.dds\n"
    );
    let read = &draws_of(&[&ini])[0];
    let worn = |resource: &str, skin: i32| {
        let at = BTreeMap::from([(String::from("skin"), skin)]);
        read.statements.iter().filter(|s| s.resource == resource && s.binds && s.condition.holds(&at)).map(|s| (s.role.map(|r| r.word()), s.components.clone())).collect::<Vec<_>>()
    };
    let diffuse = vec![(Some("diffuse"), vec![3])];
    assert_eq!((worn("resourcea", 0), worn("resourcea", 1)), (diffuse.clone(), vec![]));
    assert_eq!((worn("resourceb", 0), worn("resourceb", 1)), (vec![], diffuse));
    assert!(read.textures.iter().any(|t| t.file == "a.dds" && t.components == [3]));
}

fn stated(read: &crate::Draws, resource: &str, component: u32, at: &[(&str, i32)]) -> bool {
    let at: BTreeMap<String, i32> = at.iter().map(|(k, v)| (k.to_string(), *v)).collect();
    read.statements.iter().any(|s| s.resource == resource && s.register == Some(0) && s.components == [component] && s.condition.holds(&at))
}

#[test]
fn a_register_a_list_binds_is_its_runners_statement_under_the_lists_branch() {
    let ini = format!(
        "{SKIN}[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nps-t0 = ResourceOwn\ndrawindexed = 3, 100, 0\nrun = CommandListMaterials\ndrawindexed = 3, 103, 0\n\
         [CommandListMaterials]\nif $skin == 0\n    ps-t0 = ResourceA\nelse\n    ps-t0 = ResourceB\nendif\n\
         [ResourceOwn]\nfilename = own.dds\n[ResourceA]\nfilename = a.dds\n[ResourceB]\nfilename = b.dds\n"
    );
    let read = &draws_of(&[&ini])[0];
    assert!(stated(read, "resourcea", 3, &[("skin", 0)]) && !stated(read, "resourcea", 3, &[("skin", 1)]));
    assert!(stated(read, "resourceb", 3, &[("skin", 1)]) && !stated(read, "resourceb", 3, &[("skin", 0)]));
    assert!(stated(read, "resourceown", 3, &[("skin", 0)]) && stated(read, "resourceown", 3, &[("skin", 1)]));
}

#[test]
fn a_hash_swap_swaps_in_what_a_list_its_run_reaches_sets_this_to_under_both_branches() {
    let ini = format!(
        "{SKIN}[TextureOverrideHair]\nhash = 263b6f70\nif $skin == 0\n    run = CommandListHair\nendif\n\
         [CommandListHair]\nrun = CommandListPick\n\
         [CommandListPick]\nif $skin == 0\n    this = ResourceA\nelse\n    this = ResourceB\nendif\n\
         [ResourceA]\nfilename = a.dds\n[ResourceB]\nfilename = b.dds\n"
    );
    let read = &draws_of(&[&ini])[0];
    let swapped = |file: &str, skin: i32| {
        let at = BTreeMap::from([(String::from("skin"), skin)]);
        read.textures.iter().any(|t| t.file == file && t.hash.as_deref() == Some("263b6f70") && t.condition.holds(&at))
    };
    assert!(swapped("a.dds", 0) && !swapped("a.dds", 1));
    assert!(!read.textures.iter().any(|t| t.file == "b.dds"), "{:?}", read.textures);
}

#[test]
fn a_hash_swap_swaps_in_what_a_list_another_ini_declares_sets_this_to() {
    let mine = format!("namespace = Mine\n{SKIN}[TextureOverrideEyes]\nhash = 58329a59\nrun = CommandList\\Theirs\\SetEyes\n");
    let theirs = "namespace = Theirs\n[CommandListSetEyes]\nif $\\mine\\skin == 1\n    this = Resource\\Img\\Heart\nelse\n    this = ResourceEyes\nendif\n[ResourceEyes]\nfilename = eyes.dds\n";
    let img = "namespace = Img\n[ResourceHeart]\nfilename = heart.dds\n";
    let read = &draws_of(&[&mine, theirs, img])[0];
    let swapped = |file: &str, skin: i32| {
        let at = BTreeMap::from([(String::from(r"\mine\skin"), skin)]);
        read.textures.iter().any(|t| t.file == file && t.hash.as_deref() == Some("58329a59") && t.condition.holds(&at))
    };
    assert!(swapped("eyes.dds", 0) && !swapped("eyes.dds", 1), "{:?}", read.textures);
    assert!(swapped("heart.dds", 1) && !swapped("heart.dds", 0), "{:?}", read.textures);
}

#[test]
fn a_register_bound_through_a_resource_a_list_points_is_the_file_it_points_at() {
    let ini = format!(
        "{SKIN}[TextureOverrideComponent3]
hash = aa
match_first_index = 100
handling = skip
run = CommandListPick
drawindexed = 3, 100, 0
             [CommandListPick]
ResourceHeld = ref ps-t0
run = CommandListResolve
ps-t0 = ref ResourceHeld
             [CommandListResolve]
if $skin == 0
    ResourceHeld = ref ResourceA
else
    ResourceHeld = ref ResourceB
endif
             [ResourceHeld]
[ResourceA]
filename = a.dds
[ResourceB]
filename = b.dds
"
    );
    let read = &draws_of(&[&ini])[0];
    assert!(stated(read, "resourcea", 3, &[("skin", 0)]) && !stated(read, "resourcea", 3, &[("skin", 1)]));
    assert!(stated(read, "resourceb", 3, &[("skin", 1)]) && !stated(read, "resourceb", 3, &[("skin", 0)]));
    let swapped = format!("{ini}[TextureOverrideSwap]\nhash = bbbbbbbb\nthis = ResourceA\n");
    let read = &draws_of(&[&swapped])[0];
    assert!(!stated(read, "resourcea", 3, &[("skin", 0)]) && stated(read, "resourceb", 3, &[("skin", 1)]));
}

#[test]
fn a_list_binds_for_each_runner_under_the_values_that_runner_sets() {
    let part = |n: u32, tex: u32| format!("[TextureOverrideComponent{n}]\nhash = aa\nmatch_first_index = {n}00\nhandling = skip\n$tex = {tex}\nrun = CommandListPick\ndrawindexed = 3, {n}00, 0\n");
    let ini = format!(
        "[Constants]\nglobal $tex = 0\n{}{}[CommandListPick]\nif $tex == 0\n    ps-t0 = ResourceA\nelse\n    ps-t0 = ResourceB\nendif\n[ResourceA]\nfilename = a.dds\n[ResourceB]\nfilename = b.dds\n",
        part(1, 0),
        part(2, 1)
    );
    let read = &draws_of(&[&ini])[0];
    assert!(stated(read, "resourcea", 1, &[]) && !stated(read, "resourceb", 1, &[]));
    assert!(stated(read, "resourceb", 2, &[]) && !stated(read, "resourcea", 2, &[]));
    assert!(!read.textures.iter().any(|t| t.file == "a.dds" && t.components == [2]));
}

#[test]
fn a_list_another_ini_declares_binds_its_sheets_for_the_parts_that_run_it() {
    let lists = "namespace = Theirs\n[CommandListDrawComp4]\nps-t1 = ResourceHair\ndrawindexed = 30, 100, 0\n[ResourceHair]\nformat = BC7_UNORM\nfilename = Textures/hair.dds\n";
    let read = &draws_of(&[PART, lists])[0];
    let hair =read.statements.iter().find(|s| s.resource == r"resource\theirs\hair").expect("stated for the part");
    assert_eq!((hair.register, hair.components.as_slice()), (Some(1), &[4][..]));
    let at = |top: i32| hair.condition.holds(&BTreeMap::from([(String::from(r"\mine\top"), top)]));
    assert!(at(0) && !at(1));
    assert!(read.textures.iter().any(|t| t.file == "Textures/hair.dds" && t.slot == Some(1) && t.components == [4]));
}

#[test]
fn a_bare_name_reaches_the_lists_and_resources_another_ini_of_its_namespace_declares() {
    let part = "namespace = Mine\n[TextureOverrideComponent4]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nps-t0 = ref ResourceFace\nrun = CommandListDrawComp4\n";
    let lists = "namespace = Mine\n[CommandListDrawComp4]\nps-t1 = ResourceHair\ndrawindexed = 30, 100, 0\n[ResourceHair]\nfilename = Textures/hair.dds\n[ResourceFace]\nfilename = Textures/face.dds\n";
    let read = &draws_of(&[part, lists])[0];
    assert_eq!(read.calls.iter().map(|c| (c.component, c.first_index, c.count)).collect::<Vec<_>>(), [(4, 100, 30)]);
    for (file, slot) in [("Textures/face.dds", 0), ("Textures/hair.dds", 1)] {
        assert!(read.textures.iter().any(|t| t.file == file && t.slot == Some(slot) && t.components == [4]), "{file}: {:?}", read.textures);
    }
    assert!(!draws_of(&[part, &lists.replace("namespace = Mine", "namespace = Other")])[0].textures.iter().any(|t| t.file.ends_with("face.dds")));
    let through = "namespace = Mine\n[TextureOverrideComponent4]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandListOwn\nrun = CommandListFace\n[CommandListOwn]\nrun = CommandListDrawComp4\n";
    let more = format!("{lists}[CommandListFace]\nps-t0 = ResourceFace\n");
    let read = &draws_of(&[through, &more])[0];
    assert_eq!(read.calls.iter().map(|c| (c.component, c.first_index, c.count)).collect::<Vec<_>>(), [(4, 100, 30)]);
    for (file, slot) in [("Textures/face.dds", 0), ("Textures/hair.dds", 1)] {
        assert!(read.textures.iter().any(|t| t.file == file && t.slot == Some(slot) && t.components == [4]), "{file}: {:?}", read.textures);
    }
}

#[test]
fn a_list_another_ini_declares_draws_and_binds_under_every_run_on_the_way_to_it() {
    let part = "namespace = Mine\n[Constants]\nglobal persist $x = 0\n[KeyX]\nkey = VK_F1\ntype = cycle\n$x = 0,1\n[TextureOverrideComponent4]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandListOwn\n[CommandListOwn]\nif $x == 1\n    run = CommandListDrawComp4\nendif\n";
    let lists = "namespace = Mine\n[CommandListDrawComp4]\nps-t0 = ResourceHair\ndrawindexed = 30, 100, 0\nrun = CommandListMore\n[CommandListMore]\nif $x == 1\n    ps-t1 = ResourceHair\nendif\n[ResourceHair]\nfilename = hair.dds\n";
    let read = &draws_of(&[part, lists])[0];
    let at = |x: i32| BTreeMap::from([(String::from(r"\mine\x"), x)]);
    let calls: Vec<_> = read.calls.iter().map(|c| (c.first_index, c.count, c.condition.holds(&at(0)), c.condition.holds(&at(1)))).collect();
    assert_eq!(calls, [(100, 30, false, true)]);
    for slot in [0, 1] {
        let hair = read.statements.iter().find(|s| s.resource == r"resource\mine\hair" && s.register == Some(slot)).expect("stated for the part");
        assert!(!hair.condition.holds(&at(0)) && hair.condition.holds(&at(1)), "t{slot}");
    }
}

#[test]
fn of_one_section_two_inis_of_a_namespace_declare_the_first_loaded_holds_it() {
    let part = "namespace = Mine\n[TextureOverrideComponent4]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nps-t0 = ref ResourceFace\nrun = CommandListDraw\n[ResourceFace]\nfilename = own.dds\n";
    let first = "namespace = Mine\n[ResourceFace]\nfilename = first.dds\n[CommandListDraw]\nps-t1 = ResourceFace\ndrawindexed = 30, 100, 0\n";
    let second = "namespace = Mine\n[ResourceFace]\nfilename = second.dds\n[CommandListDraw]\nps-t2 = ResourceFace\ndrawindexed = 6, 130, 0\n";
    let read = &draws_of(&[first, part, second])[1];
    assert_eq!(read.calls.iter().map(|c| (c.component, c.first_index, c.count)).collect::<Vec<_>>(), [(4, 100, 30)]);
    let mut bound: Vec<_> = read.textures.iter().filter_map(|t| Some((t.file.as_str(), t.slot?))).collect();
    bound.sort();
    assert_eq!(bound, [("first.dds", 0), ("first.dds", 1)], "{:?}", read.textures);
}
