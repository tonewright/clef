// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use crate::fixture::draws;

const CHAIN: &str = "[Constants]\nglobal persist $gloves = 0\n[KeyGloves]\nkey = VK_F1\ntype = cycle\n$gloves = 0,1\n\
[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 900\nhandling = skip\ndrawindexed = 3, 0, 0\nrun = CustomShaderGloves\n\
[CustomShaderGloves]\nblend = ADD BLEND_FACTOR INV_BLEND_FACTOR\nblend_factor[0] = 0.65\nblend_factor[1] = 0.65\nblend_factor[2] = 0.65\n\
if $gloves == 0\n    drawindexed = 6, 3, 0\nendif\nrun = CustomShaderSocks\n\
[CustomShaderSocks]\nif $gloves == 1\n    drawindexed = 9, 9, 0\nendif\nrun = CustomShaderGloves\n";

#[test]
fn a_draw_a_shader_reaches_through_another_it_runs_is_drawn_under_both_and_blends_as_the_one_that_says_how() {
    let found = draws(CHAIN);
    let calls: Vec<_> = found.calls.iter().map(|c| (c.first_index, c.count, c.opacity)).collect();
    assert_eq!(calls, [(0, 3, None), (3, 6, Some(0.65)), (9, 9, Some(0.65))]);
    let at = |gloves: i32| BTreeMap::from([(String::from("gloves"), gloves)]);
    assert!(found.calls[2].condition.holds(&at(1)) && !found.calls[2].condition.holds(&at(0)));
}

#[test]
fn a_chain_is_cut_as_deep_as_the_loader_runs_however_many_shaders_one_list_runs() {
    let mut ini = String::from("[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 900\nhandling = skip\nrun = CommandListParts\nrun = CustomShaderDeep1\n[CommandListParts]\n");
    (1..=17).for_each(|at| ini.push_str(&format!("run = CustomShaderWide{at}\n")));
    (1..=17).for_each(|at| ini.push_str(&format!("[CustomShaderWide{at}]\ndrawindexed = 1, {at}, 0\n")));
    (1..=17).for_each(|at| ini.push_str(&format!("[CustomShaderDeep{at}]\ndrawindexed = 1, {}, 0\nrun = CustomShaderDeep{}\n", 100 + at, at + 1)));
    let firsts: Vec<u32> = draws(&ini).calls.iter().map(|c| c.first_index).collect();
    assert!((1..=17).all(|at| firsts.contains(&at)), "{firsts:?}");
    assert!(firsts.contains(&116) && !firsts.contains(&117), "{firsts:?}");
}

#[test]
fn a_range_handed_through_a_shader_is_drawn_under_the_conditions_inside_it() {
    let ini = "[Constants]\nglobal persist $outline = 0\n[KeyOutline]\nkey = VK_F2\ntype = cycle\n$outline = 0,1\n\
[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 900\nhandling = skip\n$_1 = 30\n$_2 = 60\nrun = CustomShaderA\n\
[CustomShaderA]\nif $outline == 1\n    run = CustomShaderB\nendif\n[CustomShaderB]\ncull = front\ndrawindexed = $_1, $_2, 0\n";
    let calls = draws(ini).calls;
    assert_eq!(calls.iter().map(|c| (c.first_index, c.count)).collect::<Vec<_>>(), [(60, 30)]);
    let at = |outline: i32| BTreeMap::from([(String::from("outline"), outline)]);
    assert!(calls[0].condition.holds(&at(1)) && !calls[0].condition.holds(&at(0)));
}

#[test]
fn a_draw_takes_any_base_vertex_and_needs_all_three_arguments() {
    let ini = "[TextureOverrideComponent0]
hash = aa
match_first_index = 0
match_index_count = 900
handling = skip
drawindexed = 12, 18
run = CustomShaderA
[CustomShaderA]
drawindexed = 6, 3, -1
run = CustomShaderB
[CustomShaderB]
drawindexed = 9, 9
";
    let calls: Vec<_> = draws(ini).calls.iter().map(|c| (c.first_index, c.count)).collect();
    assert_eq!(calls, [(3, 6)]);
}

#[test]
fn a_run_with_a_comment_after_its_name_runs_nothing() {
    let ini = "[TextureOverrideComponent0]
hash = aa
match_first_index = 0
match_index_count = 900
handling = skip
run = CustomShaderA
run = CommandListL ; the lace
[CustomShaderA]
drawindexed = 6, 3, 0
run = CustomShaderB ; the outline
[CustomShaderB]
drawindexed = 9, 9, 0
[CommandListL]
drawindexed = 12, 18, 0
";
    let calls: Vec<_> = draws(ini).calls.iter().map(|c| (c.first_index, c.count)).collect();
    assert_eq!(calls, [(3, 6)]);
}

#[test]
fn a_run_before_or_after_the_sections_own_draw_is_followed_as_any_run_is() {
    let ini = "[TextureOverrideComponent0]
hash = aa
match_first_index = 0
match_index_count = 900
handling = skip
Post Run = CommandListDonor
pre run = CustomShaderA
[CommandListDonor]
drawindexed = 6, 3, 0
[CustomShaderA]
drawindexed = 9, 9, 0
";
    let mut calls: Vec<_> = draws(ini).calls.iter().map(|c| (c.first_index, c.count)).collect();
    calls.sort_unstable();
    assert_eq!(calls, [(3, 6), (9, 9)]);
}

#[test]
fn a_shader_with_a_pixel_shader_of_its_own_drawing_past_what_its_part_draws_is_a_run_blended_as_it_asks() {
    let ini = "[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 900\nhandling = skip\ndrawindexed = 3, 0, 0\nrun = CustomShaderWater\n\
[CustomShaderWater]\nps = Water.hlsl\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\nib = ResourceWaterIndex\ndrawindexed = 6, 0, 0\n";
    let read = draws(ini);
    let drawn = |calls: &[crate::DrawCall]| calls.iter().map(|c| (c.first_index, c.count, c.fade)).collect::<Vec<_>>();
    assert_eq!((drawn(&read.calls), drawn(&read.layers)), (vec![(0, 3, None), (0, 6, Some(crate::Fade::SourceAlpha))], vec![]));
}

#[test]
fn a_draw_fades_as_the_first_render_target_that_blends_does_its_own_line_over_every_targets() {
    let drawn = |blends: &str| {
        let ini = format!("[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 900\nhandling = skip\nrun = CustomShaderSheer\n[CustomShaderSheer]\n{blends}\nblend_factor[0] = 0.5\nblend_factor[1] = 0.5\nblend_factor[2] = 0.5\ndrawindexed = 6, 3, 0\n");
        draws(&ini).calls.iter().map(|c| c.fade).collect::<Vec<_>>()
    };
    let half = [Some(crate::Fade::Constant(0.5))];
    assert_eq!(drawn("blend = ADD ONE ZERO\nblend[0] = ADD BLEND_FACTOR INV_BLEND_FACTOR\nblend[2] = ADD BLEND_FACTOR INV_BLEND_FACTOR"), half);
    assert_eq!(drawn("Blend[2] = ADD BLEND_FACTOR INV_BLEND_FACTOR\nblend = ADD ONE ZERO"), half);
    assert_eq!(drawn("blend = ADD BLEND_FACTOR INV_BLEND_FACTOR\nblend[1] = disable"), half);
    assert_eq!(drawn("blend = ADD BLEND_FACTOR INV_BLEND_FACTOR\nblend[0] = ADD ONE ONE"), [None]);
}

fn part(lines: &str, lists: &str) -> crate::Draws {
    draws(&format!("[Constants]\nglobal persist $hat = 0\n[KeyHat]\nkey = h\ntype = cycle\n$hat = 0,1\n[ResourceA]\nfilename = a.dds\n[ResourceB]\nfilename = b.dds\n[CommandListHat]\ndrawindexed = 3, 27, 0\n{lists}\n[TextureOverrideComponent0]\nhash = 11111111\nmatch_first_index = 0\nmatch_index_count = 30\n{lines}\n"))
}

#[test]
fn a_list_two_arms_run_is_drawn_where_each_arm_runs_it() {
    let read = part("if $hat == 0\nrun = CommandListHat\nelse\ndrawindexed = 3, 3, 0\nrun = CommandListHat\nendif", "");
    let mut order: Vec<_> = read.calls.iter().map(|call| (call.reached, call.first_index)).collect();
    order.sort_unstable();
    assert_eq!(order, [(0, 3), (1, 27)], "the one state drawing both draws them in the else's order");
    let read = part("if $hat == 0\n; Draw Component 0 Bare\nrun = CommandListHat\nelse\n; Draw Component 0 Glow\nrun = CommandListHat\nendif", "");
    let [bare, worn] = [0, 1].map(|hat| std::collections::BTreeMap::from([(String::from("hat"), hat)]));
    let named: Vec<_> = read.calls.iter().map(|call| (call.label.as_deref().unwrap_or_default(), call.condition.holds(&bare), call.condition.holds(&worn))).collect();
    assert_eq!(named, [("0 Bare", true, false), ("0 Glow", false, true)]);
}

#[test]
fn a_list_a_shader_runs_blends_as_the_shader_does_unless_its_own_lines_say_otherwise() {
    let fades = |lists: &str| part("handling = skip\nrun = CustomShaderSheer", lists).calls.iter().map(|call| call.fade).collect::<Vec<_>>();
    let blend = "[CustomShaderSheer]\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\n";
    let sheer = [Some(crate::Fade::SourceAlpha)];
    assert_eq!(fades(&format!("{blend}drawindexed = 3, 27, 0")), sheer);
    assert_eq!(fades(&format!("{blend}run = CommandListHat")), sheer);
    assert_eq!(fades(&format!("{blend}run = CustomShaderInner\n[CustomShaderInner]\ncull = none\nrun = CommandListHat")), sheer);
    assert_eq!(fades(&format!("{blend}run = CustomShaderInner\n[CustomShaderInner]\nblend = disable\nrun = CommandListHat")), [None]);
}

#[test]
fn a_list_run_plainly_and_by_a_shader_that_blends_draws_under_each_what_its_own_way_there_reaches() {
    let lists = "[Constants]\nglobal $pass = 0\n[CommandListBoth]\n$pass = 1\nrun = CommandListLegs\n$pass = 2\nrun = CustomShaderSheer\n[CustomShaderSheer]\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\nrun = CommandListLegs\n[CommandListLegs]\nif $pass == 1\ndrawindexed = 3, 0, 0\nelse\ndrawindexed = 3, 6, 0\nendif\ndrawindexed = 3, 12, 0\n";
    let read = part("run = CommandListBoth", lists);
    let mut drawn: Vec<_> = read.calls.iter().chain(&read.layers).map(|call| (call.first_index, call.fade)).collect();
    drawn.sort_by_key(|(first, fade)| (*first, fade.is_some()));
    let sheer = Some(crate::Fade::SourceAlpha);
    assert_eq!(drawn, [(0, None), (6, sheer), (12, None), (12, sheer)]);
}

#[test]
fn a_list_run_through_a_shader_and_plainly_is_one_draw_wherever_either_runs_it() {
    let read = |first: &str, inside: &str| {
        let source = format!("[Constants]\nglobal persist $hat = 0\nglobal $off = 0\n[KeyHat]\nkey = h\ntype = cycle\n$hat = 0,1\n[CustomShaderGlow]\nsampler = linear_filter\nif {inside}\nrun = CommandListHat\nendif\n[CommandListHat]\ndrawindexed = 3, 27, 0\n[TextureOverrideComponent0]\nhash = 11111111\nmatch_first_index = 0\nmatch_index_count = 30\n{first}\nrun = CustomShaderGlow\n; Hat\nrun = CommandListHat\n");
        let read = draws(&source);
        read.calls.iter().chain(&read.layers).map(|call| (call.count, call.condition.is_always(), call.ordinals.len())).collect::<Vec<_>>()
    };
    for inside in ["$hat == 1", "$off == 1", "$off == 0"] {
        assert_eq!(read("; Glow", inside), [(3, true, 0)], "{inside}");
    }
}
