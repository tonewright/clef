// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeMap, BTreeSet};

use xxmi_framework_table::fixture::LOADER;
use xxmi_eval::conditions;
use xxmi_program::Program;
use xxmi_host::Scene;
use xxmi_logic::{Compare, Condition};

use super::render_tests::Files;
use super::{beside, placed, Drawn, Input, Placed};

const SEASON: &str = r"
[Constants]
global persist $snow = 1
global persist $petal = 0

[KeySnow]
key = VK_F1
type = cycle
$snow = 1,0

[KeyPetal]
key = VK_F2
type = cycle
$petal = 0,1

[TextureOverrideComponent4]
hash = 46159a16
match_first_index = 0
match_index_count = 30
handling = skip
drawindexed = 30, 0, 0
run = CommandListSeason

[CommandListSeason]
if $snow == 1
    y226 = 1
    ps-t113 = ResourceMain
    run = CustomShaderSeason
endif
if $petal == 1
    y226 = 2
    ps-t113 = ResourceLayerTex0
    run = CustomShaderSeason
endif

[CustomShaderSeason]
vs = Season.hlsl
ps = Season.hlsl
blend[0] = ADD SRC_ALPHA INV_SRC_ALPHA
topology = triangle_list
draw = 42, 0

[ResourceMain]
[ResourceLayerTex0]
";

fn read(ini: &str) -> Option<Placed> {
    read_skinned(ini, &BTreeSet::new())
}

fn read_skinned(ini: &str, skins: &BTreeSet<String>) -> Option<Placed> {
    let program = Program::read(ini);
    let host = Scene::drawing(&LOADER, &program);
    let inputs = xxmi_kinds::inputs(&xxmi_kinds::kinds(&LOADER, &[&program]), &Scene::at_rest(&LOADER));
    let found = conditions(&program, &host, &inputs);
    let document = xxmi_syntax::Document::parse(ini.as_bytes(), xxmi_syntax::Origin::Included);
    let beside = beside(Files, (ini, &document), (&found, &BTreeMap::new()));
    let line = ini.lines().collect::<Vec<_>>().iter().rposition(|l| l.trim().starts_with("draw")).expect("the season's draw");
    let runs = found.runs(found.entry("TextureOverrideComponent4"), line);
    placed(("CustomShaderSeason", line), &runs, (&found, &host), (&beside, skins), (ini, &document))
}

#[test]
fn a_draw_of_no_buffer_in_shaders_of_the_mod_s_into_what_the_game_bound_is_placed_one_material_a_way_binding_other_inputs() {
    let season = read(SEASON).expect("a placed layer");
    assert_eq!(season.ways[0].1, Drawn { vertices: 42, instances: 1, strip: false });
    let held: Vec<Option<&Input>> = season.ways.iter().map(|(.., shaded)| shaded.inputs.iter().find(|(register, _)| register == "ps-t113").map(|(_, held)| held)).collect();
    assert_eq!(held, [Some(&Input::File(String::from("Textures/main.dds"))), Some(&Input::File(String::from("Textures/Pattern.png")))]);
    let whens: Vec<&Condition> = season.ways.iter().map(|(when, ..)| when).collect();
    assert_eq!(whens, [&Condition::term("snow", Compare::Eq, 1), &Condition::term("petal", Compare::Eq, 1)]);
    let alike = read(&SEASON.replace("y226 = 2\n    ps-t113 = ResourceLayerTex0", "y226 = 1\n    ps-t113 = ResourceMain")).expect("a placed layer");
    assert_eq!(alike.ways.len(), 1, "{:?}", alike.ways);
    let skinned = SEASON.replace("    y226 = 1\n", "    y226 = 1\n    vs-cb3 = ResourceSkeleton\n") + "[ResourceSkeleton]\n";
    let skins = BTreeSet::from([String::from("resourceskeleton")]);
    let bound = |skins: &BTreeSet<String>| read_skinned(&skinned, skins).expect("a placed layer").ways[0].2.inputs.iter().any(|(register, _)| register == "vs-cb3");
    assert_eq!((bound(&BTreeSet::new()), bound(&skins)), (true, false));
    let instanced = read(&SEASON.replace("topology = triangle_list\ndraw = 42, 0", "topology = triangle_strip\ndrawinstanced = 6, 7, 0, 0")).map(|placed| placed.ways[0].1);
    assert_eq!(instanced, Some(Drawn { vertices: 6, instances: 7, strip: true }));
    let started = |draw: &str| read(&SEASON.replace("draw = 42, 0", draw)).map(|placed| placed.ways[0].1);
    assert_eq!(started("draw = 42, 456"), Some(Drawn { vertices: 42, instances: 1, strip: false }));
    assert_eq!(started("drawinstanced = 6, 7, 12, 3"), Some(Drawn { vertices: 6, instances: 7, strip: false }));
}

#[test]
fn a_draw_into_a_target_of_its_own_from_a_buffer_or_without_a_vertex_shader_of_the_mod_s_or_beside_another_stage_is_not_placed() {
    let drawn = "draw = 42, 0\n";
    for changed in ["o0 = ResourceMain\ndraw = 42, 0\n", "vb0 = ResourceMain\ndraw = 42, 0\n", "gs = Season.hlsl\ndraw = 42, 0\n", "draw = $n, 0\n", "drawindexed = 42, 0\n"] {
        assert_eq!(read(&SEASON.replace(drawn, changed)), None, "{changed}");
    }
    assert_eq!(read(&SEASON.replace("vs = Season.hlsl\n", "")), None);
}
