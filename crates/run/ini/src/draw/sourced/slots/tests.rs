// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use crate::draw::{DrawCall, Skeleton, Slot, Slots};
use crate::fixture::{draws, draws_of};

fn mine(lines: &str) -> String {
    format!(
        "namespace = Mine\n[TextureOverrideComponent0]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 900\n{lines}\nhandling = skip\nrun = CommandListBuild\ndrawindexed = 3, 0, 0\n\
         [CommandListBuild]\ncs-u6 = ResourceWritten\nrun = CustomShaderBuild\n[CustomShaderBuild]\ncs = B.hlsl\ndispatch = 1, 1, 1\n[ResourceWritten]\n\
         [ResourceOwn]\nformat = DXGI_FORMAT_R32_UINT\nfilename = I.buf\n[Constants]\nglobal persist $x = 0\n[KeyX]\nkey = VK_F1\ntype = cycle\n$x = 0,1\n"
    )
}

const OTHER: &str = "namespace = Other\n[ResourceFar]\nformat = DXGI_FORMAT_R32_UINT\nfilename = F.buf\n";

fn ways(lines: &str) -> Vec<Slots> {
    draws(&mine(lines)).calls[0].slots.clone()
}

#[test]
fn a_slot_says_whose_file_it_holds_or_why_it_holds_none() {
    assert_eq!(ways("ib = ResourceOwn")[0].index, Slot::File);
    assert_eq!(ways("vb0 = ResourceOwn")[0].position, Slot::File);
    assert_eq!(ways("")[0].index, Slot::Game);
    assert_eq!(ways("ib = null")[0].index, Slot::Nothing);
    assert_eq!(ways("ib = ResourceNothing")[0].index, Slot::Nothing);
    assert_eq!(ways("ib = ResourceWritten\nvb0 = ResourceOwn")[0].index, Slot::Computed(String::from("resourcewritten")));
}

#[test]
fn a_resource_spelled_in_another_ini_s_namespace_is_named_beside_and_drawn_from_by_a_draw_in_any_shader() {
    let read = draws_of(&[&mine(r"ib = Resource\Other\Far"), OTHER]);
    assert_eq!(read[0].calls[0].slots[0].index, Slot::Beside(String::from(r"resource\other\far")));
    assert_eq!(read[0].calls[0].source.index.as_ref().map(|b| b.file.as_str()), Some("F.buf"));
    let veil = format!("{OTHER}[CustomShaderVeil]\nps = V.hlsl\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\nib = ResourceFar\ndrawindexed = 3, 0, 0\n");
    let read = draws_of(&[&mine("run = CustomShader\\Other\\Veil"), &veil]);
    let veil = read[0].calls.iter().chain(&read[0].layers).find(|c| c.shaded.is_some()).expect("the veil is read");
    assert_eq!(veil.source.index.as_ref().map(|b| b.file.as_str()), Some("F.buf"));
}

#[test]
fn a_draw_says_each_way_to_it_once() {
    let index = |lines: &str| ways(lines).into_iter().map(|way| way.index).collect::<Vec<_>>();
    let both = index("vb0 = ResourceOwn\nif $x == 0\nib = null\nelse\nib = ResourceWritten\nendif");
    assert!(both.len() == 2 && both.contains(&Slot::Nothing) && both.contains(&Slot::Computed(String::from("resourcewritten"))), "{both:?}");
    assert_eq!(index("if $x == 0\nib = null\nelse\nib = ResourceNothing\nendif"), [Slot::Nothing]);
}

#[test]
fn a_draw_split_by_its_buffers_keeps_what_each_way_holds_wears_and_reads() {
    let read = draws(&mine("if $x == 0\nib = ResourceOwn\nvs-cb4 = ResourceSkelA\nps-t0 = ResourceSheetA\nelse\nib = null\nvs-cb4 = ResourceSkelB\nps-t0 = ResourceSheetB\nendif"));
    let way = |index: Slot| read.calls.iter().find(|call| call.slots[0].index == index).expect("a call for each way");
    let (own, none) = (way(Slot::File), way(Slot::Nothing));
    assert_eq!((own.skeleton.as_deref(), none.skeleton.as_deref()), (Some("resourceskela"), Some("resourceskelb")));
    let sheet = |call: &DrawCall| call.bound.as_ref().and_then(|ways| ways[0].registers.first().cloned()).and_then(|(_, held)| held);
    assert_eq!((sheet(own).as_deref(), sheet(none).as_deref()), (Some("resourcesheeta"), Some("resourcesheetb")));
}

#[test]
fn a_draw_reads_at_another_of_the_game_s_palette_registers_the_mod_s_palette_each_way_to_it_binds_there() {
    let at = |lines: &str, x: i32| -> Vec<Vec<(String, Skeleton)>> {
        let held = BTreeMap::from([(String::from(r"\mine\x"), x)]);
        draws(&mine(lines)).calls.into_iter().filter(|call| call.condition.holds(&held)).map(|call| call.palettes).collect()
    };
    let prev = |name: &str| vec![(String::from("vs-cb3"), Skeleton::Mod(name.to_string()))];
    assert_eq!(at("vs-cb3 = ResourcePrev", 0), [prev("resourceprev")]);
    let either = "if $x == 0\nvs-cb3 = ResourcePrevA\nelse\nvs-cb3 = ResourcePrevB\nendif";
    assert_eq!((at(either, 0), at(either, 1)), (vec![prev("resourcepreva")], vec![prev("resourceprevb")]));
    let unknown = "ResourceHeld = ref vs-cb5\nvs-cb3 = ResourcePrev\nif $x == 0\nvs-cb3 = ref ResourceHeld\nendif";
    assert_eq!((at(unknown, 0), at(unknown, 1)), (vec![prev("resourceprev")], vec![prev("resourceprev")]));
    assert_eq!(at("vs-cb4 = ResourceSkel", 0), [Vec::new()]);
    let split = draws(&mine("if $x == 0\nib = ResourceOwn\nelse\nib = null\nendif\nvs-cb3 = ResourcePrev"));
    assert!(split.calls.len() == 2 && split.calls.iter().all(|call| call.palettes == prev("resourceprev")), "{:?}", split.calls);
}

#[test]
fn a_buffer_another_ini_declares_is_never_the_mesh_s_own_however_many_draws_read_it() {
    let pos = "[ResourcePos]\nformat = DXGI_FORMAT_R32G32B32_FLOAT\nstride = 12\nfilename = P.buf\n";
    let spare = "[ResourceSpare]\nformat = DXGI_FORMAT_R32G32B32_FLOAT\nstride = 12\nfilename = FP.buf\n";
    for (run, garter, own) in [("CustomShader", "[CustomShaderGarter]\nps = G.hlsl\n", ""), ("CommandList", "[CommandListGarter]\n", spare)] {
        let far = format!("{OTHER}[ResourceFarPos]\nformat = DXGI_FORMAT_R32G32B32_FLOAT\nstride = 12\nfilename = FP.buf\n{garter}vb0 = ResourceFarPos\nib = ResourceFar\ndrawindexed = 3, 0, 0\ndrawindexed = 3, 3, 0\n");
        let read = draws_of(&[&(mine(&format!("ib = ResourceOwn\nvb0 = ResourcePos\nrun = {run}\\Other\\Garter")) + pos + own), &far]);
        assert_eq!(read[0].buffers.index.as_ref().map(|b| b.file.as_str()), Some("I.buf"), "{run}");
        assert_eq!(read[0].buffers.vertex.get(&0).map(|b| b.file.as_str()), Some("P.buf"), "{run}");
    }
}

