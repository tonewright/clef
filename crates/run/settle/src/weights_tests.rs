// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::fixture::LOADER;
use xxmi_program::Program;
use xxmi_kinds::{kinds, Drive, Kind, Variable, Weight};

use super::weights;

fn named<'a>(variables: &'a [Variable], name: &str) -> &'a Variable {
    variables.iter().find(|v| v.name == name).unwrap_or_else(|| panic!("no {name} in {variables:?}"))
}

fn weighed(text: &str) -> Vec<Variable> {
    weighed_together(&[text])
}

fn weighed_together(texts: &[&str]) -> Vec<Variable> {
    let programs: Vec<Program> = texts.iter().map(|text| Program::read(text)).collect();
    let every: Vec<&Program> = programs.iter().collect();
    let mut variables = kinds(&LOADER, &every);
    weights(&LOADER, &every, &mut variables);
    variables
}

fn chest(condition: &str) -> String {
    format!(
        "[Constants]\nglobal persist $vest = 0\nglobal persist $tape = 0\nglobal persist $draw_vest = 1\nglobal persist $draw_tape = 1\nglobal persist $chest = 0\n\
[KeyVest]\nkey = B\ntype = cycle\n$vest = -1,0\n[KeyTape]\nkey = T\ntype = cycle\n$tape = -1,0\n\
[Present]\n$draw_vest = ($vest == 0)\n$draw_tape = ($tape == 0)\n{condition}\n\
$\\Loader\\shapekey_id = 15\n$\\Loader\\shapekey_value = $chest\nrun = CommandList\\Loader\\SetShapeKey\n"
    )
}

fn sent(variables: &[Variable], name: &str) -> Vec<(f64, f64)> {
    named(variables, name).weights.iter().filter(|w| w.drive == Drive::ShapeKey(15)).flat_map(|w| w.at.clone()).collect()
}

#[test]
fn a_key_that_picks_a_shape_key_weight_through_a_computed_variable_says_the_weight_at_each_value() {
    let variables = weighed(
        r"
[Constants]
global persist $small = 0
global $beltShape = 0
global $seen = 0
global $tallShape = 0
global persist $wide = 0
global $wideShape = 0

[KeyWide]
key = W
type = cycle
$wide = 0,1

[KeySmall]
key = S
type = cycle
$small = 0,1

[Present]
$\Loader\shapekey_id = 89
$\Loader\shapekey_value = $beltShape
run = CommandList\Loader\SetShapeKey
$\Loader\shapekey_id = 90
$\Loader\shapekey_value = $tallShape
run = CommandList\Loader\SetShapeKey
$\Loader\shapekey_id = 91
$\Loader\shapekey_value = $wideShape
run = CommandList\Loader\SetShapeKey

[TextureOverrideComponent0]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 12
if $small == 0
    $beltShape = 0
else
    $beltShape = 1
endif
$tallShape = $seen
if $wide == 0
    $wideShape = 0
else
    $wideShape = 1
endif
drawindexed = 12, 0, 0

[TextureOverrideWatch]
hash = 01
$seen = 1
",
    );
    assert_eq!(
        [named(&variables, "small").weights.clone(), named(&variables, "wide").weights.clone()],
        [vec![Weight { drive: Drive::ShapeKey(89), at: vec![(0.0, 0.0), (1.0, 1.0)] }], vec![Weight { drive: Drive::ShapeKey(91), at: vec![(0.0, 0.0), (1.0, 1.0)] }]]
    );
    let seen = named(&variables, "seen");
    assert_eq!((seen.kind, seen.weights.as_slice()), (Kind::Detected, [].as_slice()));
}

#[test]
fn a_value_the_menu_moves_weighs_the_mod_s_own_keys_where_it_has_them() {
    let text = "[Constants]\nglobal persist $shape = 0\nglobal $clicked = 0\nglobal $grow = 0\n[KeyClick]\nkey = VK_LBUTTON\ntype = hold\n$clicked = 1\n\
[Present]\nif $clicked == 1 && cursor_x > 0.5\n    $shape = 1\nendif\nif $shape == 1\n    $grow = 0.5\nelse\n    $grow = 0\nendif\nx100 = $grow\n";
    let programs = [Program::read(text)];
    let every: Vec<&Program> = programs.iter().collect();
    let weighed = |laned: bool| {
        let mut variables = kinds(&LOADER, &every);
        let grow = variables.iter().position(|v| v.name == "grow").expect("grow");
        variables[grow].drives = if laned { vec![Drive::OwnKey(0)] } else { Vec::new() };
        weights(&LOADER, &every, &mut variables);
        named(&variables, "shape").weights.clone()
    };
    assert_eq!([weighed(true), weighed(false)], [vec![Weight { drive: Drive::OwnKey(0), at: vec![(0.0, 0.0), (1.0, 0.5)] }], Vec::new()]);
}

#[test]
fn keys_one_shape_key_follows_in_turn_each_send_it_with_the_others_where_it_is_lowest() {
    let variables = weighed(&chest("if $draw_vest == 1\n    $chest = 1\nelse if $draw_tape == 1\n    $chest = 0.5\nelse\n    $chest = 0\nendif"));
    assert_eq!([sent(&variables, "vest"), sent(&variables, "tape")], [vec![(-1.0, 0.0), (0.0, 1.0)], vec![(-1.0, 0.0), (0.0, 0.5)]]);
}

#[test]
fn keys_either_of_which_sends_a_shape_key_each_send_it_though_neither_moves_it_alone_at_rest() {
    let variables = weighed(&chest("if $draw_vest == 1 || $draw_tape == 1\n    $chest = 1\nelse\n    $chest = 0\nendif"));
    assert_eq!([sent(&variables, "vest"), sent(&variables, "tape")], [vec![(-1.0, 0.0), (0.0, 1.0)], vec![(-1.0, 0.0), (0.0, 1.0)]]);
}

#[test]
fn keys_either_of_which_sends_a_key_of_the_mod_s_own_pass_each_send_it() {
    let text = chest("if $draw_vest == 1 || $draw_tape == 1\n    $chest = 1\nelse\n    $chest = 0\nendif");
    let programs = [Program::read(&text)];
    let every: Vec<&Program> = programs.iter().collect();
    let mut variables = kinds(&LOADER, &every);
    variables.iter_mut().filter(|v| v.name == "chest").for_each(|v| v.drives = vec![Drive::OwnKey(0)]);
    weights(&LOADER, &every, &mut variables);
    let either = [Weight { drive: Drive::OwnKey(0), at: vec![(-1.0, 0.0), (0.0, 1.0)] }];
    assert_eq!([&named(&variables, "vest").weights, &named(&variables, "tape").weights], [&either, &either]);
}

#[test]
fn keys_that_send_a_shape_key_only_together_weigh_it_as_most_of_their_sets_send_it() {
    let variables = weighed(&chest("if $draw_vest == 1 && $draw_tape == 1\n    $chest = 1\nelse\n    $chest = 0\nendif"));
    let at = |name: &str, v: f64| sent(&variables, name).iter().find(|w| w.0 == v).map_or(0.0, |w| w.1);
    let right = [(-1.0, -1.0, 0.0), (-1.0, 0.0, 0.0), (0.0, -1.0, 0.0), (0.0, 0.0, 1.0)].iter().filter(|&&(vest, tape, chest)| at("vest", vest).max(at("tape", tape)) == chest).count();
    assert_eq!(right, 3);
}

#[test]
fn a_shape_key_two_values_send_keeps_what_each_key_sends_with_the_others_at_rest() {
    let belt = "if $draw_vest == 1 || $draw_tape == 1\n    $chest = 1\nelse\n    $chest = 0\nendif\nif $draw_tape == 1\n    $belt = 1\nelse\n    $belt = 0\nendif\n\
$\\Loader\\shapekey_id = 15\n$\\Loader\\shapekey_value = $belt\nrun = CommandList\\Loader\\SetShapeKey";
    let variables = weighed(&chest(belt).replace("global persist $chest = 0", "global persist $chest = 0\nglobal $belt = 0"));
    assert_eq!([sent(&variables, "vest"), sent(&variables, "tape")], [Vec::new(), vec![(-1.0, 0.0), (0.0, 1.0)]]);
}

#[test]
fn a_choice_the_menu_saves_weighs_a_shape_key_a_table_sends() {
    let variables = weighed(
        "[Constants]\nglobal persist $vest = 0\nglobal $clicked = 0\nglobal $chest = 0\n[KeyClick]\nkey = VK_LBUTTON\ntype = hold\n$clicked = 1\n\
[Present]\nif $clicked == 1 && cursor_x > 0.5\n    $vest = 1 - $vest\nendif\nif $vest == 0\n    $chest = 1\nelse\n    $chest = 0\nendif\n\
$\\Loader\\shapekey_id = 15\n$\\Loader\\shapekey_value = $chest\nrun = CommandList\\Loader\\SetShapeKey\n",
    );
    assert_eq!((named(&variables, "vest").kind, sent(&variables, "vest")), (Kind::Menu, vec![(0.0, 1.0), (1.0, 0.0)]));
}

#[test]
fn keys_one_shape_key_follows_send_it_right_wherever_one_moves_from_rest_before_at_most_sets() {
    let variables = weighed(
        r"[Constants]
global persist $top = 0
global persist $vest = 0
global $shape = 0
[KeyTop]
key = T
type = cycle
$top = 0,1,2
[KeyVest]
key = B
type = cycle
$vest = 0,1,2,3,4
[Present]
if $top == 1 && ($vest == 0 || $vest == 1)
    $shape = 1
else
    $shape = 0
endif
$\Loader\shapekey_id = 15
$\Loader\shapekey_value = $shape
run = CommandList\Loader\SetShapeKey
",
    );
    assert_eq!([sent(&variables, "top"), sent(&variables, "vest")], [vec![(0.0, 0.0), (1.0, 1.0), (2.0, 0.0)], Vec::new()]);
}

fn counting(condition: &str) -> String {
    let text = chest(condition).replace("[Present]\n", "[Present]\n$tick = $tick + 1\nif $tick >= 3600\n    $tick = 0\nendif\n");
    format!("[Constants]\nglobal $tick = 0\n{text}")
}

const COUNTED: &str = "if $draw_vest == 1 && $tick < 100\n    $chest = 1\nelse\n    $chest = 0\nendif";

#[test]
fn a_mod_that_counts_frames_weighs_a_shape_key_its_count_does_not_decide() {
    let each = |condition: &str| {
        let variables = weighed(&counting(condition));
        [sent(&variables, "vest"), sent(&variables, "tape")]
    };
    let shown = vec![(-1.0, 0.0), (0.0, 1.0)];
    assert_eq!(each("if $draw_vest == 1 || $draw_tape == 1\n    $chest = 1\nelse\n    $chest = 0\nendif"), [shown.clone(), shown]);
    assert_eq!(each(COUNTED), [Vec::new(), Vec::new()]);
}

#[test]
fn an_ini_that_tells_a_weight_at_some_values_alone_leaves_it_to_the_next_that_tells_every_one() {
    let plain = chest("if $draw_vest == 1\n    $chest = 1\nelse\n    $chest = 0\nendif");
    let variables = weighed_together(&[&counting(COUNTED), &plain]);
    assert_eq!(sent(&variables, "vest"), vec![(-1.0, 0.0), (0.0, 1.0)]);
}
