// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_frameworks::WWMI;
use xxmi_ini::eval::load_set::Worked;
use xxmi_ini::eval::Seen;
use xxmi_ini::draw::Lane;
use xxmi_ini::kinds::{Drive, Weight};
use xxmi_ini::{read_together_named, Draws, Proven, Rows};
use xxmi_shaded::Param;
use xxmi_syntax::link::Registry;

const PART: &str = "namespace = Mine\n[Constants]\nglobal persist $wear = 1\n[KeyWear]\nkey = VK_F2\ntype = cycle\n$wear = 0,1\n\
[TextureOverrideComponent0]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 900\nhandling = skip\nib = ResourceIndex\nvb0 = ResourcePosition\nvb1 = ResourceVector\n\
run = CommandListApplyMorph\nif $wear == 1\n  drawindexed = 3, 0, 0\nendif\ndrawindexed = 6, 3, 0\n\
[ResourceIndex]\nformat = DXGI_FORMAT_R32_UINT\nfilename = Meshes/Index.buf\n[ResourcePosition]\nstride = 12\nfilename = Meshes/Position.buf\n[ResourceVector]\nstride = 8\nfilename = Meshes/Vector.buf\n";

const MORPH: &str = "namespace = Mine\n[Constants]\nglobal persist $morph = 1\nglobal $speed = 0.5\nglobal $strength = 1.0\nglobal $applied = 0\n\
[KeyMorph]\nkey = ctrl 9\ntype = cycle\n$morph = 0,1\n[Present]\n$applied = 0\n\
[CommandListApplyMorph]\nif $morph\n    if $applied == 0\n        local $saved\n        $saved = x115\n        x115 = time * $speed\n        y115 = $strength\n        run = CustomShaderPulse\n        x115 = $saved\n        $applied = 1\n    endif\n    vb0 = ResourceMorphedPosition\n    vb1 = ResourceMorphedVector\nendif\n\
[CustomShaderPulse]\ncs = Morph/Pulse.hlsl\ncs-t50 = ResourceDeltas\ncs-u6 = copy ResourceBasePosition\ncs-u7 = copy ResourceBaseVector\nResourceMorphedPosition = ref cs-u6\nResourceMorphedVector = ref cs-u7\ndispatch = 4, 1, 1\ncs-t50 = null\ncs-u6 = null\ncs-u7 = null\n\
[ResourceBasePosition]\ntype = Buffer\nstride = 12\nfilename = Meshes/Position.buf\n[ResourceBaseVector]\ntype = Buffer\nstride = 8\nfilename = Meshes/Vector.buf\n[ResourceMorphedPosition]\n[ResourceMorphedVector]\n\
[ResourceDeltas]\ntype = Buffer\nformat = R32G32B32_FLOAT\nstride = 12\nfilename = Morph/Deltas.buf\n";

fn read(morph: &str) -> Draws {
    let inis = [(r"Mods\M\mod.ini", PART)];
    let beside = [(r"Mods\M\Morph.ini", morph)];
    read_together_named(&WWMI, &[&Registry::default()], (&inis, &beside), (&Seen::default(), &Default::default()), &|_, _| None, (&Worked::default(), None), &Default::default()).draws.remove(0)
}

fn state(pairs: &[(&str, i32)]) -> BTreeMap<String, i32> {
    pairs.iter().map(|&(name, value)| (name.to_string(), value)).collect()
}

#[test]
fn a_draw_binding_a_pass_s_copy_of_its_own_file_draws_that_file_whichever_way_the_pass_runs() {
    let draws = read(MORPH);
    assert_eq!(draws.calls.len(), 2);
    for call in &draws.calls {
        assert_eq!(call.source.vertex[0].as_ref().map(|b| b.file.as_str()), Some("Meshes/Position.buf"));
        assert!(call.condition.holds(&state(&[(r"\mine\morph", 0), (r"\mine\wear", 1)])) && call.condition.holds(&state(&[(r"\mine\morph", 1), (r"\mine\wear", 1)])));
    }
}

#[test]
fn a_pass_another_ini_runs_once_a_frame_carries_its_switch_and_its_parameters_with_the_clock_scaled() {
    let reached = &read(MORPH).components[0].reached;
    assert_eq!(reached.len(), 1);
    let [(when, params)] = &reached[0].ran[..] else { panic!("{:?}", reached[0].ran) };
    assert_eq!((when.holds(&state(&[(r"\mine\morph", 0)])), when.holds(&state(&[(r"\mine\morph", 1)]))), (false, true));
    assert_eq!(params, &[(String::from("x115"), Rows::always(Param::Time(0.5))), (String::from("y115"), Rows::always(Param::Number(1.0)))]);
    let never = read(&MORPH.replace("[Present]\n$applied = 0\n", "[Present]\n"));
    assert!(never.components[0].reached[0].ran.iter().all(|(when, _)| when.is_never()));
}

const LANES: &str = "[Constants]\nglobal $seen = 0\nglobal $ready = 0\nglobal $any = 0\nglobal $reset = 1\n\
[Present]\n$ready = $seen\n$seen = 0\nif $any == 0\n    $reset = 1\nendif\n$any = 0\n\
[TextureOverrideComponent0]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 900\nhandling = skip\nib = ResourceIndex\nrun = CustomShaderSoft\n$any = 1\n$reset = 0\ndrawindexed = 3, 0, 0\n\
[TextureOverrideComponent1]\nhash = 0a0b0c0d\nmatch_first_index = 900\nmatch_index_count = 900\nhandling = skip\nib = ResourceIndex\n$seen = 1\n$any = 1\ndrawindexed = 3, 900, 0\n\
[CustomShaderSoft]\ncs = Soft.hlsl\nx1 = $ready\ny1 = $reset\nw1 = 2\nw2 = $ready + $reset\ndispatch = 1, 1, 1\n\
[ResourceIndex]\nformat = DXGI_FORMAT_R32_UINT\nfilename = Meshes/Index.buf\n";

#[test]
fn a_pass_s_parameter_following_what_the_body_drew_is_read_as_the_lane_it_follows_and_one_moving_otherwise_as_unknown() {
    let inis = [(r"Mods\M\mod.ini", LANES)];
    let draws = read_together_named(&WWMI, &[&Registry::default()], (&inis, &[]), (&Seen::default(), &Default::default()), &|_, _| None, (&Worked::default(), None), &Default::default()).draws.remove(0);
    let pass = &draws.components[0].computes[0];
    let [(_, params)] = &pass.ways[..] else { panic!("{:?}", draws.components[0].computes) };
    assert_eq!((params.as_slice(), pass.lanes.as_slice()), (&[(String::from("w1"), Rows::always(Param::Number(2.0))), (String::from("w2"), Rows::always(Param::Unknown))][..], &[(String::from("x1"), Lane::Before(vec![1])), (String::from("y1"), Lane::Fresh)][..]));
}

const LATCHED: &str = "namespace = Mine\n[Constants]\nglobal persist $x = 0\nglobal $other_x = 1\nglobal $form = 0\nglobal $draw = 0\n\
[KeyX]\nkey = VK_F1\ntype = cycle\n$x = 0,1\n[Present]\nif $x > 1\n    $x = 0\nendif\n\
[TextureOverrideComponent0]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 900\nhandling = skip\nib = ResourceIndex\nrun = CommandListSoft\ndrawindexed = 3, 0, 0\n\
[TextureOverrideComponent1]\nhash = 0a0b0c0d\nmatch_first_index = 900\nmatch_index_count = 900\nhandling = skip\nib = ResourceIndex\nrun = CommandListSoft\ndrawindexed = 3, 900, 0\n\
[CommandListSoft]\nif o0->format == 10\n    $form = 1\nendif\nif $form == 1\n    $draw = $other_x\nelse\n    $draw = $x\nendif\nrun = CustomShaderSoft\n\
[CustomShaderSoft]\ncs = Soft.hlsl\nx1 = $draw\ndispatch = 1, 1, 1\n\
[ResourceIndex]\nformat = DXGI_FORMAT_R32_UINT\nfilename = Meshes/Index.buf\n";

#[test]
fn a_pass_s_parameter_read_as_one_switch_on_every_run_keeps_it_unless_a_part_s_draw_writes_the_switch() {
    let read = |ini: &str| -> Vec<Param> {
        let inis = [(r"Mods\M\mod.ini", ini)];
        let draws = read_together_named(&WWMI, &[&Registry::default()], (&inis, &[]), (&Seen::default(), &Default::default()), &|_, _| None, (&Worked::default(), None), &Default::default()).draws.remove(0);
        draws.components.iter().flat_map(|c| &c.computes).flat_map(|pass| &pass.ways).flat_map(|(_, params)| params).flat_map(|(_, rows)| rows.rows()).map(|(_, param)| param.clone()).collect()
    };
    let drawn = LATCHED.replace("[Present]\nif $x > 1\n    $x = 0\nendif\n", "[Present]\n").replace("[CommandListSoft]\n", "[CommandListSoft]\nif $x > 1\n    $x = 0\nendif\n");
    assert_eq!((read(LATCHED), read(&drawn)), (vec![Param::Variable(String::from(r"\mine\x")); 2], vec![Param::Unknown; 2]));
}

const KEYED: &str = "namespace = Mine\n[Constants]\nglobal $grow = 0.0\nglobal $active = 0\nglobal $applied = 0\n\
[Present]\npost $active = 0\npost x100 = $grow\nif $grow != 0\n    post $active = 1\nendif\npost $applied = 0\n\
[TextureOverrideComponent0]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 900\nhandling = skip\nib = ResourceIndex\nrun = CommandListResolve\ndrawindexed = 3, 0, 0\n\
[CommandListResolve]\nif $active == 1\n    if $applied == 0\n        run = CommandListApply\n    endif\n    vb0 = ResourceKeyed\nelse\n    vb0 = ResourcePosition\nendif\n\
[CommandListApply]\nrun = CustomShaderKeys\n$applied = 1\n\
[CustomShaderKeys]\ncs = Keys.hlsl\ncs-t50 = ResourceStarts\ncs-u6 = copy ResourceBase\nResourceKeyed = ref cs-u6\ndispatch = 1, 1, 1\ncs-u6 = null\n\
[ResourceIndex]\nformat = DXGI_FORMAT_R32_UINT\nfilename = Meshes/Index.buf\n[ResourcePosition]\nstride = 12\nfilename = Meshes/Position.buf\n\
[ResourceBase]\ntype = Buffer\nstride = 12\nfilename = Meshes/Position.buf\n[ResourceKeyed]\n\
[ResourceStarts]\ntype = Buffer\nformat = DXGI_FORMAT_R32_UINT\nstride = 4\nfilename = Meshes/Starts.buf\n";

fn keyed(ini: &str) -> (Vec<String>, Vec<Option<String>>) {
    let inis = [(r"Mods\M\mod.ini", ini)];
    let draws = read_together_named(&WWMI, &[&Registry::default()], (&inis, &[]), (&Seen::default(), &Default::default()), &|_, _| None, (&Worked::default(), None), &Default::default()).draws.remove(0);
    let passes = draws.components.iter().flat_map(|c| c.computes.iter().map(|p| p.pass.clone()).chain(c.reached.iter().map(|p| p.pass.clone()))).collect();
    (passes, draws.calls.iter().map(|call| call.source.vertex[0].as_ref().map(|b| b.file.clone())).collect())
}

#[test]
fn a_pass_behind_a_gate_only_its_lanes_being_moved_set_is_reached_and_the_draw_binds_what_it_binds_at_rest() {
    let (passes, drawn) = keyed(KEYED);
    assert_eq!((passes, drawn), (vec![String::from("CustomShaderKeys")], vec![Some(String::from("Meshes/Position.buf"))]));
}

#[test]
fn a_gate_set_otherwise_from_what_no_lane_is_written_from_or_whose_else_leaves_what_its_arm_binds_is_left_as_it_is() {
    let past = KEYED.replace("if $grow != 0", "if $grow > 0.5");
    let unbound = KEYED.replace("else\n    vb0 = ResourcePosition\n", "vb0 = ResourcePosition\nelse\n");
    let unlaned = KEYED.replace("post x100 = $grow\n", "");
    for ini in [past, unbound, unlaned] {
        assert!(keyed(&ini).0.is_empty(), "{ini}");
    }
}

#[test]
fn a_lane_of_a_pass_the_table_proves_is_a_write_of_its_own_key_and_otherwise_a_shader_parameter() {
    let pressed = KEYED.replace("[CommandListResolve]", "[KeyGrow]\nkey = VK_F1\ntype = cycle\n$grow = 0,1\n[CommandListResolve]");
    let inis = [(r"Mods\M\mod.ini", pressed.as_str())];
    let drives = |proven: Option<&Proven>| {
        let read = read_together_named(&WWMI, &[&Registry::default()], (&inis, &[]), (&Seen::default(), &Default::default()), &|_, _| None, (&Worked::default(), proven), &Default::default());
        read.variables.iter().find(|v| v.name.ends_with("grow")).map(|v| v.drives.clone()).unwrap_or_default()
    };
    let lanes: xxmi_ini::Lanes = std::sync::Arc::new(|_: &str, shader: &str| (shader == "Keys.hlsl").then_some(xxmi_ini::Weighs { first: 392, step: 4, within: false }));
    assert_eq!(drives(Some(&Proven { at_rest: None, lays: None, lanes: Some(lanes), refines: None })), [Drive::OwnKey(2)]);
    assert_eq!(drives(None), [Drive::Shader]);
}

#[test]
fn passes_weighing_one_key_by_two_values_leave_both_unread_and_by_one_value_weigh_it() {
    let drives = |second: &str| {
        let ini = format!("[Constants]\nglobal persist $wide = 0\nglobal persist $slim = 0\n[KeyWide]\nkey = VK_F1\ntype = cycle\n$wide = 0,1\n[KeySlim]\nkey = VK_F2\ntype = cycle\n$slim = 0,1\n[TextureOverrideBody]\nhash = 12345678\nrun = CustomShaderOne\nrun = CustomShaderTwo\n[CustomShaderOne]\ncs = Shapes.hlsl\nx88 = $wide\ndispatch = 1, 1, 1\n[CustomShaderTwo]\ncs = Shapes.hlsl\nx88 = {second}\ndispatch = 1, 1, 1\n");
        let inis = [(r"Mods\M\mod.ini", ini.as_str())];
        let lanes: xxmi_ini::Lanes = std::sync::Arc::new(|_: &str, shader: &str| (shader == "Shapes.hlsl").then_some(xxmi_ini::Weighs { first: 352, step: 1, within: true }));
        let read = read_together_named(&WWMI, &[&Registry::default()], (&inis, &[]), (&Seen::default(), &Default::default()), &|_, _| None, (&Worked::default(), Some(&Proven { at_rest: None, lays: None, lanes: Some(lanes), refines: None })), &Default::default());
        read.variables.iter().find(|v| v.name.ends_with("wide")).map(|v| v.drives.clone()).unwrap_or_default()
    };
    assert_eq!([drives("$wide"), drives("$slim")], [vec![Drive::OwnKey(0)], vec![Drive::Shader]]);
}

#[test]
fn a_value_the_mod_s_menu_moves_weighs_its_own_key_through_a_lane() {
    let menu = KEYED
        .replace("global $grow = 0.0\n", "global persist $shape = 0\nglobal persist $grow = 0\nglobal $clicked = 0\n[KeyClick]\nkey = VK_LBUTTON\ntype = hold\n$clicked = 1\n")
        .replace("[Present]\n", "[Present]\nif $clicked == 1 && cursor_x > 0.5\n    $shape = 1\nendif\nif $clicked == 1 && cursor_x < 0.2\n    $grow = 1\nendif\nrun = CommandListLinked\n")
        .replace("[CommandListApply]", "[CommandListLinked]\n$grow = $shape * 0.5\n[CommandListApply]");
    let inis = [(r"Mods\M\mod.ini", menu.as_str())];
    let lanes: xxmi_ini::Lanes = std::sync::Arc::new(|_: &str, shader: &str| (shader == "Keys.hlsl").then_some(xxmi_ini::Weighs { first: 400, step: 4, within: false }));
    let read = read_together_named(&WWMI, &[&Registry::default()], (&inis, &[]), (&Seen::default(), &Default::default()), &|_, _| None, (&Worked::default(), Some(&Proven { at_rest: None, lays: None, lanes: Some(lanes), refines: None })), &Default::default());
    let weights = read.variables.iter().find(|v| v.name.ends_with("shape")).map(|v| v.weights.clone()).unwrap_or_default();
    assert_eq!(weights, [Weight { drive: Drive::OwnKey(0), at: vec![(0.0, 0.0), (1.0, 0.5)] }], "{:?}", read.variables);
}

const PIECES: &str = "namespace = Mine\n[Constants]\nglobal $head = 0\nglobal persist $wear = 0\n[KeyWear]\nkey = VK_F2\ntype = cycle\n$wear = 0,1\n\
[TextureOverrideComponent0]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 900\nhandling = skip\nib = ResourceIndex\nrun = CommandListBangs\ndrawindexed = 3, 0, 0\n\
[TextureOverrideComponent1]\nhash = 0a0b0c0d\nmatch_first_index = 900\nmatch_index_count = 900\nhandling = skip\nib = ResourceIndex\nrun = CommandListBack\ndrawindexed = 3, 900, 0\n\
[TextureOverrideComponent2]\nhash = 0a0b0c0d\nmatch_first_index = 1800\nmatch_index_count = 900\nhandling = skip\nib = ResourceIndex\nif $wear == 1\n  run = CommandListTie\nendif\ndrawindexed = 3, 1800, 0\n\
[CommandListBangs]\n$head = 4\nrun = CommandListBind\n[CommandListBack]\n$head = 0\nrun = CommandListBind\n[CommandListTie]\n$head = 84\nrun = CommandListBind\n\
[CommandListBind]\ncs-cb8 = ref vs-cb4\ncs-u6 = ResourceOut\nrun = CustomShaderHair\n\
[CustomShaderHair]\ncs = Hair.hlsl\nx0 = $head\ndispatch = 1, 1, 1\n\
[ResourceOut]\n[ResourceIndex]\nformat = DXGI_FORMAT_R32_UINT\nfilename = Meshes/Index.buf\n";

#[test]
fn a_pass_s_parameter_each_part_sets_to_its_own_number_keeps_that_number_on_the_part_s_runs_even_where_none_runs_at_rest() {
    let inis = [(r"Mods\M\mod.ini", PIECES)];
    let draws = read_together_named(&WWMI, &[&Registry::default()], (&inis, &[]), (&Seen::default(), &Default::default()), &|_, _| None, (&Worked::default(), None), &Default::default()).draws.remove(0);
    let read: Vec<Vec<Param>> = draws.components.iter().map(|c| c.computes.iter().flat_map(|p| &p.ways).flat_map(|(_, params)| params).flat_map(|(_, rows)| rows.rows()).map(|(_, param)| param.clone()).collect()).collect();
    assert_eq!(read, [vec![Param::Number(4.0)], vec![Param::Number(0.0)], vec![Param::Number(84.0)]]);
}

const LEANING: &str = "[TextureOverrideComponent0]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 900\nvs-cb4 = ref ResourceHairPalette\ndrawindexed = 3, 0, 0\n\
[Present]\nResourceMerged = copy ResourceMergedRW\ncs-t37 = ResourceForward\ncs-t38 = ResourceMerged\ncs-u5 = ResourcePaletteRW\n$\\WWMIv1\\blend_remap_id = 4\n$\\WWMIv1\\vg_count = 75\nrun = CustomShaderSkeletonRemapper1024\nResourceHairPalette = copy ResourcePaletteRW\n\
[CustomShaderSkeletonRemapper1024]\ncs = Lean.hlsl\ndispatch = 1, 1, 1\n\
[ResourceMerged]\n[ResourceMergedRW]\n[ResourcePaletteRW]\n[ResourceHairPalette]\n[ResourceForward]\nformat = R16_UINT\nfilename = Forward.buf\n";

#[test]
fn a_map_a_remapper_of_the_mods_own_builds_in_order_is_asked_of_the_table_by_its_shader() {
    let refines: xxmi_ini::Refines = std::sync::Arc::new(|ini: &str, shader: &str, map: u32| (ini.ends_with("mod.ini") && shader == "Lean.hlsl" && map == 4).then(|| String::from("its sway")));
    let gathers = |ini: &str, proven: Option<&Proven>| {
        let read = read_together_named(&WWMI, &[(WWMI.names)()], (&[(r"Mods\M\mod.ini", ini)], &[]), (&Seen::default(), &Default::default()), &|_, _| None, (&Worked::default(), proven), &Default::default()).draws.remove(0);
        read.remaps.gathers.into_iter().map(|g| (g.slots, g.refines)).collect::<Vec<_>>()
    };
    let proven = Proven { at_rest: None, lays: None, lanes: None, refines: Some(refines) };
    assert_eq!(gathers(LEANING, Some(&proven)), [(Some(75), Some(String::from("its sway")))]);
    assert_eq!(gathers(&LEANING.replace("blend_remap_id = 4", "blend_remap_id = 1"), Some(&proven)), [(Some(75), None)]);
    assert_eq!(gathers(LEANING, None), [(Some(75), None)]);
}
