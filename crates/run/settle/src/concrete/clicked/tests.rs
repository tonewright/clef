// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_framework_table::fixture::LOADER;
use xxmi_host::{Host, Scene};
use xxmi_program::Program;
use xxmi_logic::expr::Value;

use crate::{clicked, Click};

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
    let mut out = clicked(&[&program], &[&scene as &dyn Host], &[pressed], &[Click { pinned: &pinned, places }]);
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
