// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_answer::moving::Moving;
use xxmi_answer::shaded::{Drawn, Input, Param, Scene};

use crate::draw::Over;
use crate::fixture::draws;

const MOD: &str = r"
[Constants]
global $pending = 0
global $done = 0
global $late = 1

[Present]
if $pending == 1
    $late = $done
endif
$pending = 0
$done = 0

[ShaderOverrideScene]
hash = d1e5c8a9ecda12e1
if $pending == 1 && $done == 0
    $done = 1
    cs-u1 = ResourceTrailRW
    run = CustomShaderTrail
    ResourceTrail = copy ResourceTrailRW
    vs-cb8 = ref ResourceTrail
    ResourceScene = copy o0
    ps-t102 = ref ResourceScene
    run = CustomShaderSparks
endif

[TextureOverrideComponent0]
hash = 0a0b0c0d
match_first_index = 0
match_index_count = 900
handling = skip
drawindexed = 900, 0, 0
$pending = 1
if $late == 0
    run = CustomShaderSparks
endif

[CustomShaderTrail]
cs = Trail.hlsl
dispatch = 1, 1, 1

[CustomShaderSparks]
vs = Sparks.hlsl
ps = Sparks.hlsl
blend = ADD ONE INV_SRC_ALPHA
alpha = ADD ZERO ONE
draw = 42, 0

[ResourceTrailRW]
type = RWBuffer
format = R32G32B32A32_FLOAT
array = 16
[ResourceTrail]
[ResourceScene]
";

#[test]
fn a_draw_from_a_shader_the_game_draws_with_after_the_scene_is_lit_is_a_layer_over_it_in_turn_reading_the_scene_and_what_its_section_runs() {
    let found = draws(MOD);
    let [layer] = &found.layers[..] else { panic!("one layer: {:?}", found.layers) };
    let shaded = layer.shaded.as_ref().unwrap();
    assert_eq!((layer.component, layer.layer, layer.condition.meaning().is_always()), (0, Some(Over::AfterScene(Drawn { vertices: 42, instances: 1, strip: false })), true));
    let input = |register: &str| shaded.inputs.iter().find(|(at, _)| at == register).map(|(_, input)| input.clone());
    assert_eq!([input("ps-t102"), input("ps-t1"), input("vs-cb8")], [Some(Input::Scene(Scene::Colour)), Some(Input::Scene(Scene::Depth)), Some(Input::Computed(String::from("resourcetrailrw")))]);
    assert_eq!(found.components[0].computes.iter().map(|pass| (pass.pass.as_str(), pass.by)).collect::<Vec<_>>(), [("CustomShaderTrail", xxmi_answer::component::RunBy::Scene)]);
    let before = draws(&MOD.replace("    ResourceScene = copy o0\n", "").replace("$pending = 1\nif", "$pending = 1\nResourceScene = copy o0\nif"));
    let read = before.layers[0].shaded.as_ref().unwrap().inputs.iter().find(|(at, _)| at == "ps-t102").map(|(_, input)| input.clone());
    assert_eq!(read, Some(Input::Game(String::from("o0"), None)), "what a part's draw found in the target is not the lit scene");
    let two = draws(&(MOD.replace("draw = 42, 0", "draw = $count, 0").replace("    ResourceScene = copy o0\n", "    run = CustomShaderGlow\n    ResourceScene = copy o0\n    $count = 96\n").replace("global $late = 1", "global $late = 1\nglobal $count = 0") + "[CustomShaderGlow]\nvs = Glow.hlsl\nps = Glow.hlsl\ndraw = 6, 0\n"));
    let drawn: Vec<_> = two.layers.iter().map(|layer| layer.layer).collect();
    assert_eq!(drawn, [6, 96].map(|vertices| Some(Over::AfterScene(Drawn { vertices, instances: 1, strip: false }))));
    let unknown = draws(&MOD.replace("draw = 42, 0", "draw = $count, 0").replace("    ResourceScene = copy o0\n", "    ResourceScene = copy o0\n    $count = time\n    if $x == 1\n        $count = 42\n    endif\n").replace("global $late = 1", "global $late = 1\nglobal $count = 0\nglobal persist $x = 0\n[KeyX]\nkey = VK_F1\ntype = cycle\n$x = 0,1"));
    assert_eq!((unknown.layers.iter().map(|layer| layer.condition.clone()).collect::<Vec<_>>(), unknown.unplaced.len()), (vec![xxmi_logic::Condition::term("x", xxmi_logic::Compare::Eq, 1)], 1));
    let other = draws(&MOD.replace("hash = d1e5c8a9ecda12e1", "hash = 0a0b0c0d0e0f0a0c"));
    assert!(other.layers.iter().all(|layer| !matches!(layer.layer, Some(Over::AfterScene(_)))));
    let lost = draws(&MOD.replace("draw = 42, 0", "drawauto = 1"));
    assert_eq!((lost.layers.len(), &lost.unplaced[..]), (0, &[(String::from("CustomShaderSparks"), String::from("ShaderOverrideScene"))][..]));
    let twice = draws(&(MOD.replace("    run = CustomShaderTrail\n", "    run = CommandListTrail\n    run = CommandListTrail\n") + "[CommandListTrail]\nrun = CustomShaderTrail\ndrawindexed = 3, 0, 0\n"));
    assert_eq!(twice.unplaced, [(String::from("CommandListTrail"), String::from("ShaderOverrideScene"))], "a copy of a list is the list its ini spells");
}

#[test]
fn a_draw_in_the_mods_own_shader_reads_what_present_moves_as_time_passes() {
    let clocked = MOD.replace("global $late = 1", "global $late = 1\nglobal $phase = 100\nglobal $prev = 0\nglobal $dt = 0")
        .replace("[Present]\n", "[Present]\n$dt = time - $prev\n$prev = time\n$phase = $phase + $dt\n")
        .replace("    run = CustomShaderSparks\nendif\n\n[CustomShaderTrail]", "    run = CustomShaderSparks\nendif\nrun = CustomShaderGlow\n\n[CustomShaderGlow]\nvs = Glow.hlsl\nps = Glow.hlsl\nblend = ADD ONE ONE\nx1 = $phase\ndrawindexed = 900, 0, 0\n\n[CustomShaderTrail]")
        .replace("draw = 42, 0", "x1 = $phase\ny1 = $dt\ndraw = 42, 0");
    let clocked = clocked.replace("cs = Trail.hlsl\n", "cs = Trail.hlsl\nx1 = $phase\n");
    let found = draws(&clocked);
    let read = |at: usize, name: &str| found.layers[at].shaded.as_ref().unwrap().params.iter().find(|(had, _)| had == name).map(|(_, rows)| rows.rows()[0].1.clone());
    let phase = Some(Param::Moving(Moving::Clock { scale: 1.0, plus: 100.0 }));
    assert_eq!(found.components[0].computes[0].lanes, [(String::from("x1"), xxmi_answer::bones::Lane::Moving(Moving::Clock { scale: 1.0, plus: 100.0 }))]);
    assert_eq!((found.layers.len(), read(0, "x1"), read(1, "x1"), read(1, "y1")), (2, phase.clone(), phase, Some(Param::Moving(Moving::Step { scale: 1.0, most: None }))));
}
