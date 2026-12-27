// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_framework_table::fixture::LOADER;
use xxmi_eval::load_set;
use xxmi_menu::{Button, Menu};
use xxmi_program::Program;
use xxmi_host::Scene;
use xxmi_kinds::{clicked, inputs};

mod held;
mod icons;
mod pages;
mod places;

const PART: &str = "
[TextureOverrideComponent0]
hash = c4df4691
match_first_index = 0
match_index_count = 30
if $top == 1
    drawindexed = 10, 0, 0
endif
if $skirt == 1
    drawindexed = 10, 10, 0
endif
";

fn menus(sources: &[&str]) -> Vec<Menu> {
    let programs: Vec<Program> = sources.iter().map(|source| Program::read(source)).collect();
    let (variables, tables) = clicked(&LOADER, &programs.iter().collect::<Vec<_>>());
    let inputs = inputs(&variables, &Scene::at_rest(&LOADER));
    load_set::read(&LOADER, &programs, &inputs, &load_set::Worked::default()).clicks(&tables)
}

fn menu(body: &str) -> Menu {
    menus(&[&format!("namespace = m\n{body}{PART}")]).remove(0)
}

fn one(body: &str) -> Vec<Button> {
    let menu = menu(body);
    assert!(!menu.over);
    menu.buttons
}

fn after(button: &Button, state: &[(&str, i32)]) -> Vec<(String, f64)> {
    let state: BTreeMap<String, i32> = state.iter().map(|(name, value)| (format!("\\m\\{name}"), *value)).collect();
    let mut sets: Vec<(String, f64)> = button.groups.iter().flatten().filter(|piece| *piece.when.at_state(&state)).flat_map(|piece| piece.sets.clone()).collect();
    sets.sort_by(|a, b| a.0.cmp(&b.0));
    sets.into_iter().map(|(name, value)| (name.trim_start_matches("\\m\\").to_string(), value)).collect()
}

fn keyed(button: &Button) -> Option<(&str, usize)> {
    button.press.key.as_ref().map(|(section, at)| (section.as_str(), *at))
}

fn set(name: &str, value: f64) -> Vec<(String, f64)> {
    vec![(name.to_string(), value)]
}

#[test]
fn a_latch_a_frame_reads_is_an_input_of_each_button_and_no_press() {
    let found = one("[Constants]
global persist $open = 0
global persist $top = 0
global persist $skirt = 0
global $clicked = 0
global $shown = 0

[KeyOpen]
key = VK_F6
type = cycle
$open = 0, 1

[KeyClick]
key = VK_LBUTTON
type = hold
$clicked = 1

[Present]
if $shown == 0
    $open = 0
endif
if $open == 1 && $clicked == 1
    if cursor_x > 0.1 && cursor_x < 0.2
        $top = 1 - $top
    else if cursor_x > 0.3 && cursor_x < 0.4
        $skirt = 1 - $skirt
    endif
endif
");
    assert_eq!(found.len(), 2, "{found:#?}");
    assert!(found.iter().all(|button| button.press.key.is_none() && button.guard.is_always() && button.unsaid.is_empty()));
    assert_eq!(after(&found[0], &[("open", 1), ("clicked", 1), ("top", 0)]), set("top", 1.0));
    assert_eq!(after(&found[0], &[("open", 1), ("clicked", 1), ("top", 1)]), set("top", 0.0));
    assert_eq!(after(&found[0], &[("open", 1), ("clicked", 0), ("top", 0)]), []);
    assert_eq!(after(&found[0], &[("open", 0), ("clicked", 1), ("top", 0)]), []);
    assert_eq!(after(&found[1], &[("open", 1), ("clicked", 1), ("skirt", 0)]), set("skirt", 1.0));
    assert!(found[0].press.at.0 > 0.1 && found[0].press.at.0 < 0.2 && found[1].press.at.0 > 0.3 && found[1].press.at.0 < 0.4);
}

#[test]
fn a_key_setting_what_a_hit_test_waits_on_only_to_what_a_button_sets_there_is_no_latch() {
    let found = one("[Constants]
global persist $top = 0
global persist $skirt = 0
global $clicked = 0
global $action = 0
global $timer = 0

[KeyQuick]
key = VK_F7
type = down
$action = 1
$timer = 30

[KeyClick]
key = VK_LBUTTON
type = hold
$clicked = 1

[Present]
if $clicked == 1
    if cursor_x > 0.1 && cursor_x < 0.2
        $action = 1
    else if cursor_x > 0.3 && cursor_x < 0.4
        $skirt = 1 - $skirt
    endif
endif
if $action == 1
    $top = 1 - $top
endif
$action = 0
");
    assert_eq!(found.len(), 2, "{found:#?}");
    assert!(found.iter().all(|button| button.press.key.is_none()));
    assert_eq!(after(&found[0], &[("clicked", 1), ("top", 0)]), set("top", 1.0));
}

#[test]
fn a_key_whose_list_reads_what_the_frame_before_found_under_the_cursor_is_pressed_over_each() {
    let found = one("[Constants]
global persist $top = 0
global persist $skirt = 0
global $hovered = 0

[KeyClicked]
key = VK_LBUTTON
run = CommandListClicked

[CommandListClicked]
if $hovered == 1
    $top = 1 - $top
else if $hovered == 2
    $skirt = 1 - $skirt
endif

[Present]
$hovered = 0
if cursor_x > 0.1 && cursor_x < 0.2
    $hovered = 1
else if cursor_x > 0.3 && cursor_x < 0.4
    $hovered = 2
endif
");
    assert_eq!(found.len(), 2, "{found:#?}");
    assert!(found.iter().all(|button| keyed(button) == Some(("keyclicked", 0))));
    assert_eq!(after(&found[0], &[("top", 0)]), set("top", 1.0));
    assert_eq!(after(&found[1], &[("skirt", 1)]), set("skirt", 0.0));
}

#[test]
fn a_key_whose_condition_reads_what_the_cursor_is_over_is_guarded_by_the_rest_of_it_and_a_held_one_writes_only_its_list() {
    let found = one("[Constants]
global persist $open = 0
global persist $top = 0
global persist $skirt = 0
global $down = 0
global $over = 0

[KeyTop]
condition = $open == 1 && $over == 1
key = VK_LBUTTON
type = cycle
$top = 0, 1

[KeySkirt]
condition = $over == 2
key = VK_LBUTTON
type = hold
$down = 1
run = CommandListSkirt

[CommandListSkirt]
$skirt = 1 - $skirt

[Present]
$over = 0
if cursor_x > 0.1 && cursor_x < 0.2
    $over = 1
else if cursor_x > 0.3 && cursor_x < 0.4
    $over = 2
endif
");
    let said: Vec<_> = found.iter().map(keyed).collect();
    assert_eq!(said, [Some(("keytop", 0)), Some(("keytop", 1)), Some(("keyskirt", 0))], "{found:#?}");
    assert_eq!(after(&found[1], &[("open", 1)]), set("top", 1.0));
    assert!(*found[1].guard.at_state(&[("\\m\\open".to_string(), 1)].into()) && !*found[1].guard.at_state(&BTreeMap::new()));
    assert_eq!(after(&found[2], &[("skirt", 0)]), set("skirt", 1.0));
}

#[test]
fn a_menu_in_one_ini_sets_a_switch_another_ini_draws_by() {
    let menu = "namespace = menu
[Constants]
global $clicked = 0

[KeyClick]
key = VK_LBUTTON
type = hold
$clicked = 1

[Present]
if $clicked == 1
    if cursor_x > 0.1 && cursor_x < 0.2
        $\\m\\top = 1 - $\\m\\top
    endif
endif
";
    let part = format!("namespace = m\n[Constants]\nglobal persist $top = 0\nglobal persist $skirt = 0\n{PART}");
    let found: Vec<Vec<Button>> = menus(&[menu, &part]).into_iter().map(|menu| menu.buttons).collect();
    assert_eq!((found[0].len(), found[1].len()), (1, 0), "{found:#?}");
    let state: BTreeMap<String, i32> = [("\\menu\\clicked".to_string(), 1)].into();
    let sets: Vec<_> = found[0][0].groups.iter().flatten().filter(|piece| *piece.when.at_state(&state)).flat_map(|piece| piece.sets.clone()).collect();
    assert_eq!(sets, set("\\m\\top", 1.0));
}

#[test]
fn a_menu_opened_by_a_variable_its_constants_declare_and_another_ini_writes_reads_its_buttons_while_that_ini_opens_it() {
    let menu = "namespace = menu
[Constants]
global $clicked = 0
global $open = 0

[KeyClick]
key = VK_LBUTTON
type = hold
$clicked = 1

[Present]
if $open == 1 && $clicked == 1
    if cursor_x > 0.1 && cursor_x < 0.2
        $\\m\\top = 1 - $\\m\\top
    endif
endif
";
    let opens = "[KeyShown]\nkey = VK_F6\ntype = cycle\n$shown = 0, 1\n\n[Present]\nif $shown == 1\n    $\\menu\\open = 1\nelse\n    $\\menu\\open = 0\nendif\n";
    let part = format!("namespace = m\n[Constants]\nglobal persist $top = 0\nglobal persist $skirt = 0\nglobal persist $shown = 0\n\n{opens}{PART}");
    let found = menus(&[menu, &part]).remove(0).buttons;
    assert_eq!(found.len(), 1, "{found:#?}");
    let sets = |shown: i32| {
        let state: BTreeMap<String, i32> = [("\\menu\\clicked".to_string(), 1), ("\\m\\shown".to_string(), shown)].into();
        found[0].groups.iter().flatten().filter(|piece| *piece.when.at_state(&state)).flat_map(|piece| piece.sets.clone()).collect::<Vec<_>>()
    };
    assert_eq!((sets(1), sets(0)), (set("\\m\\top", 1.0), Vec::new()));
}

#[test]
fn a_grid_of_buttons_one_list_draws_is_a_row_s_and_a_column_s_hit_tests_together_and_says_the_number_a_click_keeps() {
    let found = one("[Constants]
global persist $top = 0
global persist $skirt = 0
global persist $x_off = -1
global $menu = 0
global $clicked = 0
global $number = 0
global $picked = 0
global $bx = 0
global $by = 0

[KeyMenu]
key = VK_F6
type = cycle
$menu = 0, 1

[KeyMouse]
condition = $menu
key = VK_LBUTTON
type = hold
$clicked = 1

[Present]
if $menu
    if $x_off == -1
        $x_off = 0.25
    endif
    run = CommandListAdd
    run = CommandListAdd
    $number = 0
    run = CommandListCheck
endif

[CommandListAdd]
$number = $number + 1
$bx = $x_off + 0.1 * (($number - 1) % 2)
$by = 0.2 + 0.1 * (($number - 1) // 2)
if cursor_y > $by && cursor_y < $by + 0.05
    if cursor_x > $bx && cursor_x < $bx + 0.05
        if $clicked
            run = CommandListPick
        endif
    endif
endif

[CommandListPick]
$picked = $number
if $number == 1
    $top = 1 - $top
else if $number == 2
    $skirt = 1 - $skirt
endif

[CommandListCheck]
$clicked = 0
");
    let said: Vec<_> = found.iter().map(|button| (keyed(button), after(button, &[("menu", 1), ("clicked", 1)]))).collect();
    assert_eq!(said, [(None, set("top", 1.0)), (None, set("skirt", 1.0))], "{found:#?}");
    let kept: Vec<_> = found.iter().map(|button| button.slots.clone()).collect();
    assert_eq!(kept, [set("\\m\\picked", 1.0), set("\\m\\picked", 2.0)]);
}

#[test]
fn a_button_that_sets_several_switches_by_a_count_it_steps_is_one_function_of_the_count() {
    let found = one("[Constants]
global persist $top = 0
global persist $skirt = 0
global persist $preset = 0
global $clicked = 0

[KeyClick]
key = VK_LBUTTON
type = hold
$clicked = 1

[Present]
if $clicked == 1 && cursor_x > 0.1 && cursor_x < 0.2
    $preset = ($preset + 1) % 2
    if $preset == 1
        $top = 1
        $skirt = 0
    else
        $top = 0
        $skirt = 1
    endif
endif
");
    assert_eq!(found.len(), 1, "{found:#?}");
    let all = |preset: f64, top: f64, skirt: f64| vec![("preset".to_string(), preset), ("skirt".to_string(), skirt), ("top".to_string(), top)];
    assert_eq!(after(&found[0], &[("clicked", 1), ("preset", 0)]), all(1.0, 1.0, 0.0));
    assert_eq!(after(&found[0], &[("clicked", 1), ("preset", 1)]), all(0.0, 0.0, 1.0));
}

const CLICKED: &str = "[Constants]
global persist $open = 1
global persist $top = 0
global persist $skirt = 0
global $clicked = 0
global $over = 0
global $sel = 0
global $left = 0.05
global $at = 0

[KeyClick]
key = VK_LBUTTON
type = hold
$clicked = 1
";

fn latched(globals: &str) -> String {
    CLICKED.replacen("\n[KeyClick]", &format!("{globals}\n[KeyClick]"), 1)
}

const LISTED: &str = "[Constants]
global persist $top = 0
global persist $skirt = 0
global $over = 0
global $tab = 0
global $sub = 0
global $page = 0
global $scroll = 0
global $shown = 0

[KeyClick]
key = VK_LBUTTON
run = CommandListClick
";

#[test]
fn a_value_a_pressed_list_sets_before_its_post_lines_read_it_is_kept() {
    let found = one("[Constants]
global persist $top = 0
global $hovered = 0
global $m = 0

[KeyClicked]
key = VK_LBUTTON
run = CommandListClicked

[CommandListClicked]
$m = 0
if $hovered == 1
    $m = 1
endif
post $top = $m

[Present]
$hovered = 0
if cursor_x > 0.1 && cursor_x < 0.2
    $hovered = 1
endif
");
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(after(&found[0], &[("top", 0)]), set("top", 1.0));
}
