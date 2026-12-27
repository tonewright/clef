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
fn a_draw_a_shader_reaches_through_another_it_runs_is_drawn_under_both_and_with_its_own_blend() {
    let found = draws(CHAIN);
    let calls: Vec<_> = found.calls.iter().map(|c| (c.first_index, c.count, c.opacity)).collect();
    assert_eq!(calls, [(0, 3, None), (3, 6, Some(0.65)), (9, 9, None)]);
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
