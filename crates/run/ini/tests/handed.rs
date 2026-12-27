// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_frameworks::WWMI;
use xxmi_ini::draws;

#[test]
fn a_shader_handed_a_range_by_a_variable_draws_the_component_s_named_run_once_wherever_either_holds() {
    for line in ["$_1, $_2, 0", "$_1, 220992, 0", "15021, $_2, 0"] {
        let ini = format!("[TextureOverrideComponent4]\nhash = 8d8097bc\nif $a == 1\n    ; Draw Component 4.Body\n    drawindexed = 15021, 220992, 0\nendif\n$_1 = 15021\n$_2 = 220992\nif $b == 1\n    run = CustomShaderinvertcull\nendif\n\n[CustomShaderinvertcull]\ncull = front\ndrawindexed = {line}\n");
        let calls = draws(&WWMI, &ini).calls;
        assert_eq!(calls.len(), 1, "{line}: {calls:?}");
        let holds = |a: i32, b: i32| calls[0].condition.holds(&BTreeMap::from([(String::from("a"), a), (String::from("b"), b)]));
        assert_eq!((holds(1, 0), holds(0, 1), holds(0, 0)), (true, true, false), "{line}");
    }
}

const SETTER: &str = r"namespace = Mods\Setter
[CommandListDrawTarget]
$\Mods\Depth\draw_count = 30
$\Mods\Depth\draw_start = 120
$\Mods\Depth\draw_base = 0
run = CommandList\Mods\Depth\Draw
[CommandListDrawWide]
$\Mods\Depth\draw_count = 60
$\Mods\Depth\draw_start = 0
run = CommandList\Mods\Depth\Draw
";

const DEPTH: &str = r"namespace = Mods\Depth
[Constants]
global $draw_count = 0
global $draw_start = 0
global $draw_base = 0
[CommandListDraw]
run = CommandListSubmit
[CommandListSubmit]
drawindexed = $draw_count, $draw_start, $draw_base
";

const SHOWN: &str = r"[Constants]
global persist $shown = 1
[TextureOverrideComponent5]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 300
handling = skip
; Draw Component 5.20 Shell
if $shown == 1
    run = CommandList\Mods\Setter\DrawTarget
elif $shown == 2
    run = CommandList\Mods\Setter\DrawWide
endif
";

fn shown() -> Vec<xxmi_answer::call::DrawCall> {
    let beside = [(r"Mods\M\setter.ini", SETTER), (r"Mods\M\depth.ini", DEPTH)];
    xxmi_ini::read_together_beside(&WWMI, &[&xxmi_syntax::link::Registry::default()], &[(r"Mods\M\mod.ini", SHOWN)], &beside, &xxmi_facts::Seen::default(), &Default::default()).draws.remove(0).calls
}

#[test]
fn each_range_a_list_sets_before_running_another_ini_s_list_is_drawn_where_that_list_draws_it_under_its_own_way() {
    let at = |shown: i32| BTreeMap::from([(String::from("shown"), shown)]);
    let calls: Vec<(u32, u32, [bool; 3])> = shown().iter().map(|c| (c.first_index, c.count, [0, 1, 2].map(|v| c.condition.holds(&at(v))))).collect();
    assert_eq!(calls, [(120, 30, [false, true, false]), (0, 60, [false, false, true])]);
}

#[test]
fn a_run_s_comment_names_a_draw_reached_past_a_list_that_draws_nothing() {
    assert_eq!(shown()[0].label.as_deref(), Some("20 Shell"));
}

#[test]
fn a_shader_run_for_several_ranges_draws_each_under_the_name_of_the_run_that_hands_it() {
    let run = |name: &str, count: u32, first: u32| format!("; Draw Component 2.{name}\nif $show_{name} == 1\n    $temp1 = {count}\n    $temp2 = {first}\n    run = CustomShaderGlass\nendif\n");
    let ini = format!("[Constants]\nglobal $temp1\nglobal $temp2\nglobal persist $show_a = 1\nglobal persist $show_b = 1\nglobal persist $show_c = 1\n[TextureOverrideComponent2]\nhash = aaaaaaaa\nmatch_first_index = 0\nmatch_index_count = 900\n{}{}{}\n[CustomShaderGlass]\nblend = ADD BLEND_FACTOR INV_BLEND_FACTOR\ndrawindexed = $temp1, $temp2, 0\n", run("a", 30, 0), run("b", 60, 300), run("c", 90, 600));
    let calls: Vec<(u32, u32, Option<String>)> = draws(&WWMI, &ini).calls.into_iter().map(|c| (c.count, c.first_index, c.label)).collect();
    assert_eq!(calls, [(30, 0, Some(String::from("a"))), (60, 300, Some(String::from("b"))), (90, 600, Some(String::from("c")))]);
}

#[test]
fn a_run_s_comment_names_no_later_draw_once_the_list_it_runs_draws() {
    let ini = "[Constants]\nglobal $n\n[TextureOverrideComponent3]\nhash = aaaaaaaa\nmatch_first_index = 0\nmatch_index_count = 1200\n; Draw Component 3.Body\ndrawindexed = 900, 0, 0\n; Draw Component 3.Veil\n$n = 900\nrun = CustomShaderGlass\ndrawindexed = 300, 900, 0\n\n[CustomShaderGlass]\ndrawindexed = $n, 0, 0\n";
    let labels: Vec<Option<String>> = draws(&WWMI, ini).calls.into_iter().map(|c| c.label).collect();
    assert_eq!(labels, [Some(String::from("Body")), None]);
}

#[test]
fn a_range_a_component_sets_per_branch_before_one_run_draws_each_under_its_own_branch() {
    let ini = "[Constants]\nglobal $temp1\nglobal $temp2\nglobal persist $wide = 0\n[TextureOverrideComponent2]\nhash = aaaaaaaa\nmatch_first_index = 0\nmatch_index_count = 900\nif $wide == 1\n    $temp1 = 60\n    $temp2 = 300\nelse\n    $temp1 = 30\n    $temp2 = 0\nendif\nrun = CustomShaderGlass\n\n[CustomShaderGlass]\nblend = ADD BLEND_FACTOR INV_BLEND_FACTOR\ndrawindexed = $temp1, $temp2, 0\n";
    let at = |wide: i32| BTreeMap::from([(String::from("wide"), wide)]);
    let mut calls: Vec<(u32, u32, [bool; 2])> = draws(&WWMI, ini).calls.iter().map(|c| (c.count, c.first_index, [0, 1].map(|v| c.condition.holds(&at(v))))).collect();
    calls.sort();
    assert_eq!(calls, [(30, 0, [true, false]), (60, 300, [false, true])]);
}

const FABRIC: &str = r"[CommandListFabric]
x114 = 0.5
y114 = $shine
if $gloss == 1
    x114 = 0.8
endif
run = CustomShaderFabric
[CustomShaderFabric]
ps = Fabric.hlsl
blend[0] = ADD ONE ONE
depth_write_mask = zero
drawindexed = $count, $start, 0
";

const WORN: &str = r"namespace = Mine
[Constants]
global $count
global $start
global $shine
global persist $top = 0
global persist $gloss = 0
[KeyTop]
key = VK_F1
type = cycle
$top = 0,1
[KeyGloss]
key = VK_F2
type = cycle
$gloss = 0,1
[TextureOverrideComponent3]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 900
if $top == 0
    drawindexed = 30, 0, 0
    $count = 30
    $start = 0
    $shine = 2
    run = CommandListFabric
endif
drawindexed = 60, 300, 0
$count = 60
$start = 300
$shine = 1
run = CommandListFabric
";

#[test]
fn a_range_handed_to_a_shader_of_its_own_is_a_layer_of_the_part_s_draw_of_it_whichever_ini_holds_the_shader() {
    let read = |mine: &str, beside: &[(&str, &str)]| xxmi_ini::read_together_beside(&WWMI, &[&xxmi_syntax::link::Registry::default()], &[(r"Mods\M\mod.ini", mine)], beside, &xxmi_facts::Seen::default(), &Default::default()).draws.remove(0);
    let opaque = FABRIC.replace("ps = Fabric", "vs = Fabric").replace("blend[0] = ADD ONE ONE\n", "").replace("depth_write_mask = zero\n", "");
    let in_one = |fabric: &str| read(&format!("{WORN}{fabric}"), &[]);
    let in_two = |fabric: &str| read(WORN, &[(r"Mods\M\fabric.ini", &format!("namespace = Mine\n{fabric}"))]);
    for draws in [in_one(FABRIC), in_two(FABRIC), in_one(&opaque), in_two(&opaque)] {
        let ranges = |calls: &[xxmi_answer::call::DrawCall]| calls.iter().map(|c| (c.count, c.first_index, c.shaded.is_some())).collect::<Vec<_>>();
        assert_eq!((ranges(&draws.calls), ranges(&draws.layers)), (vec![(30, 0, false), (60, 300, false)], vec![(30, 0, true), (60, 300, true)]));
        let shown = |call: &xxmi_answer::call::DrawCall| [0, 1].map(|top| call.condition.holds(&BTreeMap::from([(String::from(r"\mine\top"), top), (String::from(r"\mine\gloss"), 0)])));
        assert_eq!((shown(&draws.layers[0]), shown(&draws.layers[1])), ([true, false], [true, true]));
        let sets = |call: &xxmi_answer::call::DrawCall| call.shaded.as_ref().map(|shaded| shaded.params.iter().find(|(name, _)| name == "y114").map(|(_, rows)| rows.rows().iter().map(|(_, param)| param.clone()).collect::<Vec<_>>()));
        let number = |n: f64| Some(Some(vec![xxmi_answer::shaded::Param::Number(n)]));
        assert_eq!((sets(&draws.layers[0]), sets(&draws.layers[1])), (number(2.0), number(1.0)));
    }
}

#[test]
fn a_parameter_another_ini_alone_sets_is_listed_only_where_its_value_is_told() {
    let mine = WORN.replace("match_index_count = 900\n", "match_index_count = 900\nrun = CommandListMood\n");
    let mood = "namespace = Mine\n[CommandListMood]\nx8 = 3\nx9 = time + 1\n";
    let draws = xxmi_ini::read_together_beside(&WWMI, &[&xxmi_syntax::link::Registry::default()], &[(r"Mods\M\mod.ini", &format!("{mine}{FABRIC}"))], &[(r"Mods\M\mood.ini", mood)], &xxmi_facts::Seen::default(), &Default::default()).draws.remove(0);
    let named: Vec<Vec<&str>> = draws.layers.iter().flat_map(|call| &call.shaded).map(|shaded| shaded.params.iter().map(|(name, _)| name.as_str()).collect()).collect();
    assert_eq!(named, [["x114", "x8", "y114"], ["x114", "x8", "y114"]]);
}

#[test]
fn a_range_handed_to_one_list_plain_and_under_shaders_of_its_own_is_one_draw_and_a_layer_for_each() {
    let ini = "[Constants]
global $n = 0
global $s = 0
global persist $a = 0
global persist $b = 0
[KeyA]
key = VK_F1
type = cycle
$a = 0,1
[KeyB]
key = VK_F2
type = cycle
$b = 0,1
[TextureOverrideComponent3]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 900
; Draw Component 3.Body
drawindexed = 30, 0, 0
$n = 30
$s = 0
run = CustomShaderInvert
; Draw Component 3.A
if $a == 1
    x1 = 1
    run = CustomShaderOver
endif
; Draw Component 3.B
if $b == 1
    x1 = 2
    run = CustomShaderOver
endif
[CustomShaderInvert]
cull = front
run = CommandListAgain
[CustomShaderOver]
ps = Over.hlsl
blend = ADD ONE ONE
depth_write_mask = zero
run = CommandListAgain
[CommandListAgain]
drawindexed = $n, $s, 0
";
    let found = draws(&WWMI, ini);
    assert_eq!(found.calls.iter().map(|c| (c.count, c.first_index, c.label.as_deref())).collect::<Vec<_>>(), [(30, 0, Some("Body"))]);
    let shown = |call: &xxmi_answer::call::DrawCall, a: i32, b: i32| call.condition.holds(&BTreeMap::from([(String::from("a"), a), (String::from("b"), b)]));
    assert_eq!([(1, 0), (0, 1), (1, 1)].map(|(a, b)| found.layers.iter().filter(|layer| shown(layer, a, b)).count()), [1, 1, 2]);
}

const STARS: &str = "[Constants]\nglobal persist $tail = 1\nglobal persist $horn = 1\n[TextureOverrideComponent3]\nhash = aaaaaaaa\nmatch_first_index = 0\nmatch_index_count = 900\nhandling = skip\nif $tail == 1\n    drawindexed = 300, 0, 0\n    run = CommandListTail\nendif\nif $horn == 1\n    drawindexed = 600, 300, 0\n    run = CommandListHorn\nendif\n[CommandListTail]\nlocal $saved = z114\nz114 = 2\nrun = CommandListGlow\nz114 = $saved\n[CommandListHorn]\nlocal $saved = z114\nz114 = 1\nrun = CommandListGlow\nz114 = $saved\n[CommandListGlow]\nrun = CustomShaderRidge\n[CustomShaderRidge]\nps = Ridge.hlsl\nblend[0] = ADD ONE ONE\ndepth_func = equal\ndepth_write_mask = zero\nif z114 == 1\n    drawindexed = 600, 300, 0\nelse\n    drawindexed = 300, 0, 0\nendif\n";

#[test]
fn a_shared_shader_s_literal_draws_are_layers_only_of_the_piece_whose_run_picked_them() {
    let found = draws(&WWMI, STARS);
    let shown = |call: &xxmi_answer::call::DrawCall| [(1, 0), (0, 1)].map(|(tail, horn)| call.condition.holds(&BTreeMap::from([(String::from("tail"), tail), (String::from("horn"), horn)])));
    let over = |c: &xxmi_answer::call::DrawCall| match c.layer {
        Some(xxmi_answer::call::Over::Run(first, count, _)) => Some((first, count)),
        _ => None,
    };
    let layers: Vec<_> = found.layers.iter().map(|c| (over(c), shown(c))).collect();
    assert_eq!(layers, [(Some((0, 300)), [true, false]), (Some((300, 600)), [false, true])]);
}
