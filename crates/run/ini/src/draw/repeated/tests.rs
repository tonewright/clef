// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::fixture::draws;

fn ini(bind: &str, file: &str) -> String {
    format!(
        "[ShaderOverrideFix]\nhash = 5773acbe4d2a8c46\nfilter_index = 1000\n[TextureOverrideComponent2]\nhash = aaaaaaaa\nmatch_first_index = 0\nmatch_index_count = 30\nhandling = skip\nrun = CommandListFix\ndrawindexed = 30, 0, 0\n\
         [CommandListFix]\n{bind}\n{SWAP}[ResourceTexture7]\nfilename = Textures/{file}\n"
    )
}

const SWAP: &str = "[TextureOverrideTexture7]\nhash = bbbbbbbb\nthis = ResourceTexture7\n";
const ARM: &str = "if ps == 1000\n    ps-t1 = ResourceTexture7\nendif";
const ELSEWHERE: &str = "Components-4 t=bbbbbbbb.dds";
const TWICE: &str = "[TextureOverrideComponent3]\nhash = aaaaaaaa\nmatch_first_index = 30\nmatch_index_count = 30\nhandling = skip\nrun = CommandListFix\ndrawindexed = 30, 30, 0\n";

fn stated(ini: &str) -> bool {
    let read = draws(ini);
    let bound = read.calls.iter().flat_map(|c| c.bound.iter().flatten()).any(|way| way.registers.iter().any(|(_, r)| r.as_deref() == Some("resourcetexture7")));
    bound || read.statements.iter().any(|s| s.resource == "resourcetexture7" && s.register.is_some())
}

#[test]
fn a_shader_arm_binding_another_parts_swap_states_nothing_about_this_part() {
    assert!(!stated(&ini(ARM, ELSEWHERE)));
}

#[test]
fn a_shader_arm_binding_this_parts_own_file_or_a_resource_swapped_by_no_hash_stands() {
    assert!(stated(&ini(ARM, "Components-1-2 t=bbbbbbbb.dds")));
    assert!(stated(&(ini(ARM, "Body.dds").replace(SWAP, "") + TWICE)));
}

#[test]
fn a_shader_arm_binding_a_swap_whose_file_numbers_no_part_states_nothing_where_bound_on_several_parts() {
    assert!(!stated(&(ini(ARM, "Components-D t=bbbbbbbb.dds") + TWICE)));
    assert!(stated(&ini(ARM, "Body.dds")));
}

#[test]
fn an_arm_of_a_value_a_shader_test_gives_binding_a_file_swapped_by_no_hash_states_nothing_where_the_part_binds_another_there_outside_every_arm() {
    const GIVEN: &str = "if $pass == 2\n    ps-t1 = ResourceTexture7\nendif\n[Constants]\nglobal $pass\n[CommandListPass]\nif ps == 1000\n    $pass = 2\nendif";
    let beside = |arm: &str, register: u32| ini(&format!("run = CommandListPass\nps-t{register} = ResourceOther\n{arm}"), "Body.dds").replace(SWAP, "[ResourceOther]\nfilename = Textures/Other.dds\n");
    assert!(!stated(&beside(GIVEN, 1)));
    assert!(stated(&beside(GIVEN, 2)));
    assert!(stated(&beside(ARM, 1)));
}

fn armed(ini: &str) -> Vec<(u32, bool)> {
    draws(ini).components.iter().map(|c| (c.id, c.armed.iter().any(|r| r.ends_with("texture7")))).collect()
}

fn plain(ini: &str) -> Vec<(u32, bool)> {
    draws(ini).components.iter().map(|c| (c.id, c.plain.iter().any(|r| r.ends_with("texture7")))).collect()
}

#[test]
fn a_shader_arms_bind_of_a_swap_is_armed_on_the_part_running_it_and_not_on_a_part_that_also_binds_it_plainly() {
    let plain = TWICE.replace("drawindexed", "ps-t1 = ResourceTexture7\ndrawindexed");
    let both = ini(ARM, "Components-2-3 t=bbbbbbbb.dds") + &plain;
    assert_eq!((armed(&both), self::plain(&both)), (vec![(2, true), (3, false)], vec![(2, false), (3, true)]));
    let vertex = ini(&format!("{ARM}\nvs-t1 = ResourceTexture7"), "Components-2 t=bbbbbbbb.dds");
    assert_eq!((armed(&vertex), self::plain(&vertex)), (vec![(2, true)], vec![(2, false)]));
    for runs in ["if ps == 1000\n    run = CommandListBind\nendif\nrun = CommandListBind", "run = CommandListBind\nif ps == 1000\n    run = CommandListBind\nendif"] {
        assert_eq!(armed(&ini(&format!("{runs}\n[CommandListBind]\nps-t1 = ResourceTexture7"), "Components-2 t=bbbbbbbb.dds")), [(2, false)], "{runs}");
    }
}

#[test]
fn a_list_as_deep_as_the_loader_runs_is_walked() {
    let chain: String = (1..=15).map(|n| format!("[CommandListL{n}]\n{}\n", if n == 15 { String::from("ps-t1 = ResourceTexture7") } else { format!("run = CommandListL{}", n + 1) })).collect();
    assert_eq!(armed(&ini(&format!("if ps == 1000\n    run = CommandListL1\nendif\n{chain}"), "Components-2 t=bbbbbbbb.dds")), [(2, true)]);
}

#[test]
fn a_branch_that_needs_what_the_game_binds_at_a_pixel_register_is_the_parts_own_pass_though_it_follows_a_shader_test() {
    let pinned = |test: &str| format!("if ps == 1000\n    ps-t2 = ResourceOther\nelif {test}\n    ps-t1 = ResourceTexture7\nendif");
    for test in ["(ps-t0 == 1718.3 || ps-t0 == 1718.6) && ps-t1 == 7750002", "$on == 1 && ps-t1 == 7750002"] {
        assert_eq!(armed(&ini(&pinned(test), "Components-2 t=bbbbbbbb.dds")), [(2, false)], "{test}");
        assert!(stated(&(ini(&pinned(test), "Components-D t=bbbbbbbb.dds") + TWICE)), "{test}");
    }
    for test in ["ps-t0 == 1718.3 || $on == 1", "ps-t0 != 1718.3", "vs-t0 == 1718.3", "vs == 2000 && ps-t0 == 1718.3"] {
        assert_eq!(armed(&ini(&pinned(test), "Components-2 t=bbbbbbbb.dds")), [(2, true)], "{test}");
    }
}

#[test]
fn a_bind_is_armed_under_any_spelling_of_a_pixel_or_vertex_shader_test_and_in_a_list_run_under_one_and_not_under_another_stages() {
    let arms = [
        "if $on == 1\nelse if ps==1000\n    ps-t1 = ResourceTexture7\nendif",
        "if $on == 1 && (ps == 1000)\n    ps-t1 = ResourceTexture7\nendif",
        "if !(ps == 1000)\n    ps-t1 = ResourceTexture7\nendif",
        "if $on == 1\n    ps-t2 = ResourceOther\nelse if ps == 1000\n    ps-t1 = ResourceTexture7\nendif",
        "if ps == 1000\n    run = CommandListBind\nendif\n[CommandListBind]\nps-t1 = ResourceTexture7",
    ];
    let stages = ["VS", "Ps"].map(|stage| format!("if {stage} == 1000\n    ps-t1 = ResourceTexture7\nendif"));
    for arm in arms.into_iter().map(String::from).chain(stages) {
        assert_eq!(armed(&ini(&arm, "Components-2 t=bbbbbbbb.dds")), [(2, true)], "{arm}");
    }
    for other in ["hs", "ds", "gs", "cs"] {
        let arm = format!("if {other} == 3381.3333 && ps == 1000 || {other} == 3381.4444\n    ps-t1 = ResourceTexture7\nendif");
        assert_eq!(armed(&ini(&arm, "Components-2 t=bbbbbbbb.dds")), [(2, true)], "{arm}");
        let alone = format!("if {other} == 3381.3333\n    ps-t1 = ResourceTexture7\nelse\n    ps-t2 = ResourceTexture7\nendif\nif ps == 1000\nendif");
        assert_eq!(armed(&ini(&alone, "Components-2 t=bbbbbbbb.dds")), [(2, false)], "{alone}");
    }
}

#[test]
fn a_test_of_a_number_a_variable_is_given_only_under_a_shader_test_is_an_arm_and_of_one_it_is_given_plainly_too_is_not() {
    let given = |plain: &str| format!("run = CommandListPass\nif $pass == 2\n    ps-t1 = ResourceTexture7\nendif\n[Constants]\nglobal $pass\n[CommandListPass]\nif ps == 1000\n    $pass = 2\nendif\n{plain}");
    assert_eq!(armed(&ini(&given(""), "Components-2 t=bbbbbbbb.dds")), [(2, true)]);
    assert_eq!(armed(&ini(&given("$pass = 2\n"), "Components-2 t=bbbbbbbb.dds")), [(2, false)]);
    assert_eq!(armed(&ini(&given("$pass = $pass + 1\n"), "Components-2 t=bbbbbbbb.dds")), [(2, false)]);
    assert_eq!(armed(&ini(&given("[KeyPass]\nkey = x\ntype = cycle\n$pass = 0,1\n"), "Components-2 t=bbbbbbbb.dds")), [(2, false)]);
}

#[test]
fn a_list_run_by_its_namespaced_name_is_walked_as_the_loader_walks_it() {
    let runs = |arm: &str, plain: &str| format!("namespace = Mine\n{}", ini(&format!("{arm}\n{plain}\n[CommandListBind]\nps-t1 = ResourceTexture7"), "Components-2 t=bbbbbbbb.dds"));
    let arm = "if ps == 1000\n    run = CommandList\\Mine\\Bind\nendif";
    assert_eq!(armed(&runs(arm, "")), [(2, true)]);
    assert_eq!(armed(&runs(ARM, "run = CommandList\\Mine\\Bind")), [(2, false)]);
}

#[test]
fn a_shader_arms_bind_on_a_section_that_dresses_the_games_part_is_armed_there() {
    let ini = format!("[ShaderOverrideFix]\nhash = 5773acbe4d2a8c46\nfilter_index = 1000\n[TextureOverrideEvelynFaceIB]\nhash = ddf4efa6\n{ARM}\n{SWAP}[ResourceTexture7]\nfilename = Textures/Face.dds\n");
    let read = crate::draws(&xxmi_frameworks::ZZMI, &ini);
    assert_eq!(read.components.iter().map(|c| (c.own.is_some(), c.armed.contains("resourcetexture7"))).collect::<Vec<_>>(), [(true, true)]);
}

#[test]
fn a_test_of_the_frameworks_own_shader_tag_is_no_arm_and_its_else_is_one() {
    let tagged = "if ps == 1718.1\n    ps-t1 = ResourceTexture7\nendif";
    let other = "if ps == 1718.1\n    ps-t2 = ResourceOther\nelse\n    ps-t1 = ResourceTexture7\nendif";
    assert_eq!([armed(&ini(tagged, "Components-2 t=bbbbbbbb.dds")), armed(&ini(other, "Components-2 t=bbbbbbbb.dds"))], [[(2, false)], [(2, true)]]);
}

#[test]
fn a_bind_under_no_shader_test_stands_in_an_ini_that_tags_shaders() {
    assert!(stated(&ini("ps-t1 = ResourceTexture7", ELSEWHERE)));
    assert!(stated(&ini("if vs-cb4 == 3381.7777\n    ps-t1 = ResourceTexture7\nendif", ELSEWHERE)));
    assert!(stated(&ini("if $on == 1\n    ps-t1 = ResourceTexture7\nelif ps == 1000\n    ps-t2 = ResourceOther\nendif", ELSEWHERE)));
    assert!(stated(&ini("if $on == 1\n    ps-t2 = ResourceOther\nelse\n    ps-t1 = ResourceTexture7\nendif\nif ps == 1000\nendif", ELSEWHERE)));
}

#[test]
fn an_elif_on_a_shader_and_the_else_past_it_are_arms_and_endif_closes_them() {
    let chain = "if $on == 1\n    ps-t2 = ResourceOther\nelif vs == 1000\n    ps-t3 = ResourceOther\nelse\n    ps-t1 = ResourceTexture7\nendif";
    assert!(!stated(&ini(chain, ELSEWHERE)));
    assert!(!stated(&ini("if !(ps == 1000)\n    ps-t2 = ResourceOther\nelse\n    ps-t1 = ResourceTexture7\nendif", ELSEWHERE)));
    let closed = "if ps == 1000\n    ps-t2 = ResourceOther\nendif\nps-t1 = ResourceTexture7";
    assert!(stated(&ini(closed, ELSEWHERE)));
}
