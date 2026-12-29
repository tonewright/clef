// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_eval::Param;
use xxmi_program::Program;

use crate::conditions::{line_of, run};
use crate::runs::runs;

const LAYERED: &str = r"
[Constants]
global persist $shoe = 0

[KeyShoe]
type = cycle
key = 1
$shoe = 0,1

[TextureOverrideComponent0]
hash = 12345678
match_first_index = 0
match_index_count = 100
handling = skip
ResourceSaved = ref ps-cb4
ps-cb13 = ref ResourceSaved
ps-cb4 = ref ResourceSaved
x200 = $shoe
y200 = 2
run = CustomShaderBody

[CustomShaderBody]
vs = Body.hlsl
ps = Body.hlsl
run = CustomShaderTwoSided
drawindexed = 4, 5, 0

[CustomShaderTwoSided]
cull = none
drawindexed = 5, 0, 0

[ResourceSaved]
";

#[test]
fn a_draw_is_drawn_under_every_custom_shader_entered_on_the_way_to_it_outermost_first() {
    let found = run(&[LAYERED]).remove(0);
    let drawn = |text: &str| -> Vec<Vec<String>> {
        let ways = found.runs(found.entry("textureoverridecomponent0"), line_of(LAYERED, text));
        ways.iter().map(|way| way.shaders.iter().map(|s| format!("{} {:?}", s.section, s.settings)).collect()).collect()
    };
    let body = r#"customshaderbody [("vs", "Body.hlsl"), ("ps", "Body.hlsl")]"#;
    assert_eq!(drawn("drawindexed = 5, 0, 0"), [vec![body.to_string(), String::from(r#"customshadertwosided [("cull", "none")]"#)]]);
    assert_eq!(drawn("drawindexed = 4, 5, 0"), [vec![body.to_string()]]);
    let listed = LAYERED.replace("run = CustomShaderTwoSided\n", "run = CustomShaderTwoSided\nrun = CommandListBind\n") + "[CommandListBind]\nps-t103 = ResourceSaved\n";
    let found = run(&[&listed]).remove(0);
    let ways = found.runs(found.entry("textureoverridecomponent0"), line_of(&listed, "drawindexed = 4, 5, 0"));
    assert_eq!(ways.iter().map(|way| way.shaders.iter().map(|s| s.section.as_str()).collect::<Vec<_>>()).collect::<Vec<_>>(), [vec!["customshaderbody"]]);
}

#[test]
fn a_draw_is_drawn_under_its_shaders_where_one_turns_culling_off_naming_no_file_and_under_none_with_no_parameters_elsewhere() {
    let bare = LAYERED.replace("vs = Body.hlsl\nps = Body.hlsl\n", "cs = Body.hlsl\n");
    let found = run(&[&bare]).remove(0);
    let drawn = |text: &str| -> Vec<(Vec<String>, usize, bool)> {
        let ways = found.runs(found.entry("textureoverridecomponent0"), line_of(&bare, text));
        ways.iter().map(|way| (way.shaders.iter().map(|s| s.section.clone()).collect(), way.params.len(), way.shaders.iter().rev().find_map(|s| s.sides()).unwrap_or(false))).collect()
    };
    assert_eq!(drawn("drawindexed = 5, 0, 0"), [(vec![String::from("customshaderbody"), String::from("customshadertwosided")], 2, true)]);
    assert_eq!(drawn("drawindexed = 4, 5, 0"), [(Vec::new(), 0, false)]);
}

#[test]
fn a_register_the_game_bound_saved_and_bound_back_elsewhere_says_which_and_where_it_was_is_the_games() {
    let bound: Vec<(String, String)> = runs(LAYERED, "textureoverridecomponent0", "drawindexed = 4, 5, 0").remove(0).1;
    let at = |register: &str| bound.iter().find(|(name, _)| name == register).map(|(_, held)| held.as_str());
    assert_eq!((at("ps-cb13"), at("ps-cb4")), (Some("game ps-cb4"), Some("game")));
}

#[test]
fn the_ini_parameters_a_draw_reads_are_their_numbers_or_the_variables_they_hold() {
    for source in [LAYERED, &LAYERED.replace("$shoe = 0,1", "$shoe = 0,0.5")] {
        let found = run(&[source]).remove(0);
        let names = Program::read(source).index.names.clone();
        let ways = found.runs(found.entry("textureoverridecomponent0"), line_of(source, "drawindexed = 4, 5, 0"));
        let params: BTreeMap<&str, Param> = ways[0].params.iter().filter_map(|(name, rows)| Some((*name, *rows.at(&BTreeMap::new())?))).collect();
        assert_eq!(params.get("y200"), Some(&Param::Number(2.0)));
        let Some(Param::Variable(shoe)) = params.get("x200") else { panic!("x200 holds {:?}", params.get("x200")) };
        assert!(names.iter().any(|name| name == shoe) && shoe.ends_with("shoe"));
    }
}

fn composite() -> String {
    LAYERED.replace("[CustomShaderTwoSided]\n", "[CustomShaderComposite]\nvs = C.hlsl\nps = C.hlsl\no0 = ResourceComposite\ndraw = 4, 0\n[CustomShaderTwoSided]\n")
        .replace("run = CustomShaderBody\n", "if $shoe == 1\n    x201 = 1\nelse\n    x201 = 0\nendif\nrun = CustomShaderComposite\nps-t3 = ref ResourceComposite\nrun = CustomShaderBody\n")
        + "[ResourceComposite]\n"
}

#[test]
fn a_custom_shader_drawing_into_a_texture_a_draw_binds_is_told_from_one_that_draws_the_part() {
    let found = run(&[&composite()]).remove(0);
    let rendered = found.renders("customshadercomposite").map(|r| (r.target.as_str(), r.at.as_slice()));
    assert_eq!((rendered, found.renders("customshaderbody")), (Some(("resourcecomposite", &[String::from("ps-t3")][..])), None));
}

#[test]
fn a_parameter_set_under_tests_of_a_switch_takes_rows_by_the_switch_on_every_way_its_path_splits_into() {
    let into = composite().replace("    x201 = 1\n", "    x201 = 1\n    ps-t4 = ResourceComposite\n").replace("    x201 = 0\n", "    x201 = 0\n    ps-t4 = null\n");
    let found = run(&[&into]).remove(0);
    let names = Program::read(&into).index.names.clone();
    let shoe = names.iter().find(|name| name.ends_with("shoe")).expect("the switch");
    let x201 = |line: &str| -> Vec<Vec<Option<Param>>> {
        let ways = found.runs(found.entry("textureoverridecomponent0"), line_of(&into, line));
        let at = |n: i32| BTreeMap::from([(shoe.clone(), n)]);
        ways.iter().map(|way| way.params.iter().filter(|(name, _)| *name == "x201").flat_map(|(_, rows)| [0, 1].map(|n| rows.at(&at(n)).copied())).collect()).collect()
    };
    let rows = vec![Some(Param::Number(0.0)), Some(Param::Number(1.0))];
    assert_eq!((x201("draw = 4, 0"), x201("drawindexed = 4, 5, 0")), (vec![rows.clone(), rows.clone()], vec![rows.clone(), rows]));
}

#[test]
fn a_parameter_unknown_somewhere_on_the_path_to_a_draw_is_unknown_there_and_one_unknown_only_off_it_is_not() {
    let set = "if $shoe == 0\n    x201 = time + 1\nelse\n    x201 = 2\nendif\n";
    let x201 = |ini: &str| -> Vec<Vec<(bool, String)>> {
        let found = run(&[ini]).remove(0);
        let ways = found.runs(found.entry("textureoverridecomponent0"), line_of(ini, "drawindexed = 4, 5, 0"));
        ways.iter().map(|way| way.params.iter().filter(|(name, _)| *name == "x201").flat_map(|(_, rows)| rows.rows().iter().map(|(when, held)| (when.is_always(), format!("{held:?}")))).collect()).collect()
    };
    let everywhere = LAYERED.replace("run = CustomShaderBody\n", &format!("{set}run = CustomShaderBody\n"));
    let switched = LAYERED.replace("run = CustomShaderBody\n", &format!("{set}if $shoe == 1\n    run = CustomShaderBody\nendif\n"));
    assert_eq!((x201(&everywhere), x201(&switched)), (vec![vec![(true, String::from("Unknown"))]], vec![vec![(true, String::from("Number(2.0)"))]]));
}

#[test]
fn a_parameter_written_under_a_test_no_fact_answers_is_left_unwritten_and_where_a_switch_also_holds_takes_its_write() {
    let x201 = |test: &str| -> Vec<Vec<String>> {
        let ini = LAYERED.replace("y200 = 2\n", &format!("y200 = 2\nif {test}\n    x201 = 1\nendif\n"));
        let found = run(&[&ini]).remove(0);
        let names = Program::read(&ini).index.names.clone();
        let shoe = names.iter().find(|name| name.ends_with("shoe")).expect("the switch");
        let ways = found.runs(found.entry("textureoverridecomponent0"), line_of(&ini, "drawindexed = 4, 5, 0"));
        ways.iter().map(|way| way.params.iter().filter(|(name, _)| *name == "x201").flat_map(|(_, rows)| [0, 1].map(|n| format!("{:?}", rows.at(&BTreeMap::from([(shoe.clone(), n)]))))).collect()).collect()
    };
    assert_eq!((x201("o0->format == 10"), x201("o0->format == 10 || $shoe == 1")), (vec![Vec::new()], vec![vec![String::from("Some(Number(0.0))"), String::from("Some(Number(1.0))")]]));
}

#[test]
fn a_draw_under_a_test_that_no_colour_target_is_bound_lies_in_a_pass_drawing_depth_alone_and_is_never_reached() {
    let ini = LAYERED.replace("run = CustomShaderBody\n", "if o0 === null\n    run = CustomShaderShadow\nelse\n    run = CustomShaderBody\nendif\n") + "[CustomShaderShadow]\nps = Shadow.hlsl\nmask = 0\ndrawindexed = 4, 6, 0\n";
    let found = run(&[&ini]).remove(0);
    let reached = |line: &str| found.runs(found.entry("textureoverridecomponent0"), line_of(&ini, line)).len();
    assert_eq!((reached("drawindexed = 4, 6, 0"), reached("drawindexed = 4, 5, 0")), (0, 1));
}

#[test]
fn a_parameter_kept_in_a_variable_around_another_draw_and_set_back_reads_the_value_it_held_before() {
    let around = "y200 = 2
local $kept = y200
y200 = 62
run = CustomShaderPass
y200 = $kept
";
    let ini = LAYERED.replace("y200 = 2
", around) + "[CustomShaderPass]
ps = Pass.hlsl
drawindexed = 3, 0, 0
";
    let found = run(&[&ini]).remove(0);
    let ways = found.runs(found.entry("textureoverridecomponent0"), line_of(&ini, "drawindexed = 4, 5, 0"));
    let y200: Vec<Option<Param>> = ways.iter().flat_map(|way| way.params.iter().filter(|(name, _)| *name == "y200").map(|(_, rows)| rows.at(&BTreeMap::new()).copied())).collect();
    assert_eq!(y200, [Some(Param::Number(2.0))]);
}

#[test]
fn a_parameter_read_back_into_itself_every_frame_is_unknown_where_it_never_comes_to_rest_and_its_limit_where_it_does() {
    let y200 = |with: &str| -> Vec<String> {
        let ini = LAYERED.replace("y200 = 2\n", with);
        let found = run(&[&ini]).remove(0);
        let ways = found.runs(found.entry("textureoverridecomponent0"), line_of(&ini, "drawindexed = 4, 5, 0"));
        ways.iter().flat_map(|way| way.params.iter().filter(|(name, _)| *name == "y200").map(|(_, rows)| format!("{:?}", rows.at(&BTreeMap::new())))).collect()
    };
    assert_eq!((y200("y200 = y200 + 1\n"), y200("y200 = y200 * 0.5 + 1\n")), (vec![String::from("Some(Unknown)")], vec![String::from("Some(Number(2.0))")]));
}
