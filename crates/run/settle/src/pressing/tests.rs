// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_framework_table::fixture::LOADER;
use xxmi_host::{Host, Scene};
use xxmi_program::Program;
use xxmi_logic::expr::Value;

use crate::{clicked, Click, Fired};

fn forward(keys: &[(usize, usize)]) -> Vec<Fired> {
    keys.iter().map(|&(ini, key)| Fired { ini, key, back: false }).collect()
}

const MENU: &str = "[Constants]
global persist $top = 0
global $menu = 0
global $clicked = 0
global $over = 0
global $far = 0

[KeyMouse]
condition = $menu == 1
key = VK_LBUTTON
type = hold
$clicked = 1

[KeyMenu]
key = alt k
type = cycle
$menu = 0,1

[Present]
$over = 0
$far = 0
if cursor_x > 0.9
    $far = 1
endif
if cursor_y > 0.9
    $far = $far + 2
endif
z87 = cursor_x
if $menu == 1 && z87 > 0.1 && z87 < 0.2 && cursor_window_y > 108 && cursor_window_y < 216
    $over = 1
    if $clicked
        $top = 1 - $top
    endif
endif
";

const KEYS: &str = "[Constants]
global persist $top = 0
global persist $c = 1
global $down = 0
global $seen = 0

[KeyFlip]
key = VK_LBUTTON
type = toggle
$top = 1

[KeyHold]
key = VK_LBUTTON
type = hold
run = CommandListDown

[KeyStep]
key = VK_LBUTTON
type = cycle
$c = 0,1,2

[CommandListDown]
$down = 1
post $down = 0

[Present]
$seen = $down
";

fn click(text: &str, pinned: &[(&str, f64)], pressed: Vec<usize>, places: &[(f64, f64)], names: &[&str]) -> [Vec<Value>; 2] {
    let program = Program::read(text);
    let scene = Scene::drawing(&LOADER, &program);
    let pinned: BTreeMap<String, f64> = pinned.iter().map(|(name, value)| (name.to_string(), *value)).collect();
    let mut out = clicked(&[&program], &[&scene as &dyn Host], &forward(&pressed.iter().map(|&key| (0, key)).collect::<Vec<_>>()), &[Click { pinned: &pinned, places }]);
    let [before, after] = out.remove(0).expect("at rest");
    [&before[0], &after[0]].map(|values| names.iter().map(|name| values[*name]).collect())
}

#[test]
fn a_click_rests_off_the_window_then_presses_its_keys_once_over_the_place_an_ini_param_or_its_pixels_read_and_lets_a_held_key_go() {
    let [before, after] = click(MENU, &[("menu", 1.0), ("clicked", -1.0)], vec![0], &[(0.15, 0.15)], &["top", "over", "clicked", "menu", "far"]);
    assert_eq!(before, [0.0, 0.0, 0.0, 1.0, 0.0].map(Value::Num));
    assert_eq!(after, [1.0, 1.0, 0.0, 1.0, 0.0].map(Value::Num));
}

#[test]
fn a_toggle_two_clicks_press_puts_back_a_cycle_steps_on_from_where_its_values_stand_and_a_held_key_s_post_lines_run_once_it_is_let_go() {
    let [before, after] = click(KEYS, &[], vec![0, 1, 2], &[(0.5, 0.5), (0.5, 0.5)], &["top", "seen", "down", "c"]);
    assert_eq!(before, [1.0, 1.0, 0.0, 2.0].map(Value::Num));
    assert_eq!(after, [0.0, 1.0, 0.0, 0.0].map(Value::Num));
}

#[test]
fn a_key_runs_the_list_another_ini_holds_around_its_own_values_and_its_post_lines_where_a_held_one_is_let_go() {
    let menu = "namespace = menu\n[Constants]\nglobal $to = 0\n[KeyRun]\nkey = VK_LBUTTON\n$to = 7\nrun = CommandList\\part\\Turn\n[KeyHold]\nkey = VK_LBUTTON\ntype = hold\nrun = CommandList\\part\\Let\n";
    let part = "namespace = part\n[Constants]\nglobal $top = 0\nglobal $after = 0\nglobal $held = 0\nglobal $let = 0\n[CommandListTurn]\n$top = 1 - $top\npost $after = $\\menu\\to\n[CommandListLet]\n$held = 1\npost $let = 1\n";
    let programs = [menu, part].map(Program::read);
    let programs: Vec<&Program> = programs.iter().collect();
    let scenes: Vec<Scene> = programs.iter().map(|program| Scene::drawing(&LOADER, program)).collect();
    let hosts: Vec<&dyn Host> = scenes.iter().map(|scene| scene as &dyn Host).collect();
    let mut out = clicked(&programs, &hosts, &forward(&[(0, 0), (0, 1)]), &[Click { pinned: &BTreeMap::new(), places: &[(0.5, 0.5)] }]);
    let [_, after] = out.remove(0).expect("at rest");
    assert_eq!(["top", "after", "held", "let"].map(|name| after[1][&format!(r"\part\{name}")]), [1.0, 7.0, 1.0, 1.0].map(Value::Num));
}
