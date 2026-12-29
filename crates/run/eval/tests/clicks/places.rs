// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_button_placed_by_what_a_person_drags_is_read_where_the_window_first_sits_and_the_drag_is_no_button() {
    let source = "[Constants]
global persist $top = 0
global persist $skirt = 0
global persist $x_off = 0.25
global persist $centre = 0.5
global $clicked = 0
global $grab = 0
global $left = 0
global $hover = 0

[KeyClick]
key = VK_LBUTTON
type = hold
$clicked = 1

[Present]
$hover = cursor_x > 0.6 && cursor_x < 0.65
if $clicked == 1
    if cursor_x > $x_off && cursor_x < $x_off + 0.05
        $top = 1 - $top
    else if $hover
        $skirt = $hover
    else if cursor_x > $x_off + 0.5
        $x_off = cursor_x - $grab
        $left = cursor_x - (cursor_x - $centre)
        $centre = $left
    endif
endif
";
    let read = menus(&[&format!("namespace = m\n{source}{PART}if $x_off != 0\ndrawindexed = 3, 0, 0\nendif\n")]).remove(0);
    assert_eq!(read.given_up, [r"$\m\x_off"]);
    let found = one(source);
    assert_eq!(found.len(), 2, "{found:#?}");
    assert_eq!(after(&found[0], &[("clicked", 1), ("top", 0)]), set("top", 1.0));
    assert_eq!(after(&found[1], &[("clicked", 1), ("skirt", 0)]), set("skirt", 1.0));
    assert!(found[0].press.at.0 > 0.25 && found[0].press.at.0 < 0.3);
    assert_eq!(found[0].held, set("\\m\\x_off", 0.25));
}

#[test]
fn a_menu_of_more_places_than_the_run_s_budget_is_given_up_whole() {
    let rows = |edges: usize| -> String { (0..edges).map(|edge| format!("if cursor_x > 0.{:04} && cursor_y > 0.{:04}
    $top = 1
endif
", edge + 10, edge + 10)).collect() };
    let read = |edges: usize| menu(&format!("[Constants]
global persist $top = 0
global persist $skirt = 0

[Present]
{}", rows(edges)));
    let within = read(127);
    assert!(!within.over && !within.buttons.is_empty());
    assert_eq!(read(128), Menu { over: true, ..Menu::default() });
}

#[test]
fn a_place_is_read_through_the_ini_params_a_frame_sets_and_the_cursor_counted_in_the_window_s_pixels() {
    let found = one("[Constants]
global persist $top = 0
global persist $skirt = 0
global $clicked = 0
global $cpx = 0

[KeyClick]
key = VK_LBUTTON
type = hold
$clicked = 1

[Present]
$cpx = cursor_window_x / window_width
x87 = 192 / window_width
z87 = 0.5
if $clicked == 1
    if $cpx > z87 && $cpx < z87 + x87
        $top = 1 - $top
    endif
endif
");
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(after(&found[0], &[("clicked", 1), ("top", 0)]), set("top", 1.0));
    assert!(found[0].press.at.0 > 0.5 && found[0].press.at.0 < 0.6);
}

fn hits(before: &str, test: &str) -> Vec<(f64, f64)> {
    let found = one(&format!("[Constants]
global persist $top = 0
global persist $skirt = 0
global persist $x_off = 0.25
global $clicked = 0
global $at = 0

[KeyClick]
key = VK_LBUTTON
type = hold
$clicked = 1

[Present]
{before}
if $clicked == 1
    if {test}
        $top = 1 - $top
    endif
endif
"));
    let near = |at: f64| (at * 1e6).round() / 1e6;
    found.iter().map(|button| (near(button.press.at.0), near(button.press.at.1))).collect()
}

#[test]
fn a_hit_test_is_cut_where_a_sum_a_difference_a_product_or_a_quotient_of_an_axis_turns() {
    let across = [
        "0.1 + cursor_x > 0.5 && cursor_x + 0.1 < 0.7",
        "1 - cursor_x < 0.6 && cursor_x - 0.1 < 0.5",
        "cursor_x * 2 > 0.8 && 2 * cursor_x < 1.2",
        "cursor_x / 2 > 0.2 && cursor_x / 2 < 0.3",
        "-cursor_x + 1 > 0.4 && -cursor_x + 1 < 0.6",
        "!(cursor_x < 0.4 || cursor_x > 0.6)",
        "0.4 < cursor_x && 0.6 > cursor_x",
        "cursor_x > 1 % 0.6 && cursor_x < 0.6",
        "cursor_x > 0.4 && cursor_x < 0.6 && (cursor_x + 1) * cursor_x > 0.5",
        "cursor_x > 0.4 && cursor_x < 0.6 && cursor_x / (cursor_x + 2) < 0.225",
        "cursor_x > 0.4 && cursor_x < 0.6 && cursor_x + 1 > (cursor_x // 2) + 1.45",
    ];
    for test in across {
        assert_eq!(hits("", test), [(0.5, -1.0)], "{test}");
    }
    for test in ["0.1 + cursor_y > 0.5 && cursor_y + 0.1 < 0.7", "1 - cursor_y < 0.6 && cursor_y - 0.1 < 0.5", "0.4 < cursor_y && 0.6 > cursor_y"] {
        assert_eq!(hits("", test), [(-1.0, 0.5)], "{test}");
    }
    assert_eq!(hits("$at = cursor_y - 0.1", "$at > 0.3 && $at < 0.5"), [(-1.0, 0.5)], "a variable holding a sum of an axis");
    assert_eq!(hits("$at = cursor_x - 0.1\n$at = 0.4", "cursor_x > $at && cursor_x < $at + 0.2"), [(0.5, -1.0)], "and holding a number after it");
    assert_eq!(hits("$at = cursor_x - $x_off", "$at > 0.1 && $at < 0.2"), [(0.4, -1.0)], "the cursor less what a person moves, held where it first sits");
    assert_eq!(hits("$at = cursor_x / $x_off", "$at > 0.4 && $at < 0.8"), [(0.15, -1.0)], "the cursor scaled by what a person moves");
    assert_eq!(hits("$unit = 1 / $x_off\n$at = 0.1 * $unit", "cursor_x > $at && cursor_x < $at + 0.1"), [(0.45, -1.0)], "a place what a person moves scales, through two variables");
    assert_eq!(hits("$at = 0.1\nif $skirt == 1\n    $at = 0.2\nendif\n$at = cursor_x - $at", "$at > 0.3 && $at < 0.5"), [], "one sum or another is none");
}

#[test]
fn a_place_is_taken_one_past_the_first_cut_and_the_last_in_the_window_s_pixels_too() {
    assert_eq!(hits("", "cursor_x >= 0.4"), [(1.4, -1.0)]);
    assert_eq!(hits("", "cursor_window_x > 3840"), [(3.0, -1.0)]);
}

#[test]
fn a_place_worked_out_from_more_numbers_than_a_menu_s_layout_has_is_no_place() {
    let stepped = |name: &str, values: usize| {
        let list: Vec<String> = (0..values).map(|value| value.to_string()).collect();
        format!("[Key{name}]\nkey = VK_F7\ntype = cycle\n${name} = {}\n", list.join(", "))
    };
    let read = |one: usize, other: usize, test: &str| {
        let found = menu(&format!("{}
{}
{}
[Present]
$left = 0.01 * $far
$width = 0.001 * $wide
if $clicked == 1 && {test}
    $top = 1 - $top
endif
", latched("global persist $far = 0\nglobal persist $wide = 0\nglobal $width = 0\n"), stepped("far", one), stepped("wide", other)));
        assert!(!found.over);
        found.buttons.len()
    };
    let alone = "cursor_x > $left + 0.1 && cursor_x < $left + 0.105";
    assert_eq!((read(16, 1, alone), read(17, 1, alone)), (16, 0));
    let summed = "cursor_x > $left + $width + 0.1 && cursor_x < $left + $width + 0.1005";
    assert_eq!((read(4, 4, summed), read(4, 5, summed)), (16, 0));
}

#[test]
fn a_button_s_write_past_the_budget_is_given_up_and_the_menu_read() {
    let read = |switches: usize| {
        let keys: Vec<String> = (0..switches).map(|at| format!("global persist $s{at} = 0\n")).collect();
        let cycles: Vec<String> = (0..switches).map(|at| format!("[KeyS{at}]\nkey = VK_F7\ntype = cycle\n$s{at} = 0, 1\n")).collect();
        let sum: Vec<String> = (0..switches).map(|at| format!("{} * $s{at}", 1 << at)).collect();
        menu(&format!("{}
{}
[Present]
if $clicked == 1 && cursor_x > 0.1 && cursor_x < 0.2
    $top = {}
endif
", latched(&keys.concat()), cycles.concat(), sum.join(" + ")))
    };
    let (within, past) = (read(9), read(15));
    assert!(within.buttons[0].unsaid.is_empty() && !within.buttons[0].groups.is_empty());
    assert!(!past.over && past.buttons[0].groups.is_empty());
    assert_eq!(past.buttons[0].unsaid, ["\\m\\top"]);
}

#[test]
fn a_name_of_the_cursor_reads_a_share_of_the_window_or_its_pixels_and_no_pixels_of_an_unknown_window() {
    let read = |name: &str| xxmi_host::cursor_axis(name, [Some(1920.0), None]);
    assert_eq!([read("cursor_y"), read("cursor_window_x"), read("cursor_window_y"), read("time")], [Some((1, 1.0)), Some((0, 1920.0)), None, None]);
}

#[test]
fn a_window_kept_where_a_drag_saved_it_and_held_on_screen_is_read_where_it_first_sits() {
    let found = one("[Constants]
global persist $top = 0
global persist $skirt = 0
global persist $saved = -1
global persist $open = 0
global $left = 0
global $down = 0
global $up = 0
global $held = 0
global $down_x = 0
global $up_x = 0
global $pointer = 0
global $hit = 0
global $pressed = 0
global $grab = 0

[KeyOpen]
key = VK_F6
type = cycle
$open = 0, 1

[KeyMouse]
key = VK_LBUTTON
type = hold
run = CommandListMouse

[CommandListMouse]
$down = 1
$held = 1
$down_x = cursor_x
post $up = 1
post $held = 0
post $up_x = cursor_x

[CommandListClamp]
if $left < 0.008
    $left = 0.008
elif $left > 0.5
    $left = 0.5
endif

[CommandListHit]
local $x = ($pointer - $left) * 10
if $x < 0 || $x >= 4
    $hit = -1
elif $x < 1
    $hit = 13
elif $x < 2
    $hit = 1
else
    $hit = 2
endif

[Present]
if $open == 0
    $pressed = 0
    $down = 0
    $up = 0
endif
$left = $saved
if $left < 0
    $left = 0.018
endif
run = CommandListClamp
if $down
    $pointer = $down_x
    run = CommandListHit
    $pressed = $hit
    if $pressed == 13
        $grab = $down_x - $left
    endif
endif
if $pressed == 13 && ($held || $up)
    $left = cursor_x - $grab
    run = CommandListClamp
    $saved = $left
endif
if $up
    $pointer = $up_x
    run = CommandListHit
    if $pressed != 0 && $pressed == $hit
        if $hit == 1
            $top = 1 - $top
        elif $hit == 2
            $skirt = 1 - $skirt
        endif
    endif
    $pressed = 0
endif
$down = 0
$up = 0
");
    assert_eq!(found.len(), 2, "{found:#?}");
    assert_eq!(after(&found[0], &[("open", 1), ("top", 0)]), set("top", 1.0));
    assert_eq!(after(&found[1], &[("open", 1), ("skirt", 0)]), set("skirt", 1.0));
    assert_eq!(found[0].held, set("\\m\\saved", -1.0));
}

#[test]
fn a_window_dragged_where_it_is_held_open_holds_neither_its_open_flag_nor_the_click_s_key() {
    let found = one("[Constants]
global persist $top = 0
global persist $skirt = 0
global $menu = 0
global $hold = 0
global $drag = 0
global $hover = 0
global $mx = 0.05

[KeyMenu]
key = VK_F6
type = cycle
$menu = 0, 1

[KeyHold]
key = VK_LBUTTON
type = hold
$hold = 1

[KeyClick]
condition = $menu == 1 && $hover == 1
key = VK_LBUTTON
type = cycle
$top = 0, 1

[Present]
if $menu
    local $grab
    if $drag == 0
        if cursor_x > $mx && cursor_x < $mx + 0.1
            if $hold
                $grab = cursor_x - $mx
                $drag = 1
            endif
        endif
    else
        if $hold
            $mx = cursor_x - $grab
        else
            $drag = 0
        endif
    endif
    $hover = cursor_x > $mx + 0.1 && cursor_x < $mx + 0.2
endif
");
    assert_eq!(found.len(), 2, "{found:#?}");
    assert!(found.iter().all(|button| button.held.is_empty() && button.unsaid.is_empty() && button.press.at.0 > 0.15 && button.press.at.0 < 0.25));
    assert_eq!(after(&found[1], &[("menu", 1)]), set("top", 1.0));
}

#[test]
fn a_button_no_input_places_is_read_beside_a_test_one_does() {
    let buttons = one("
[Constants]
global persist $at = 0
global persist $top = 0
global $near = 0
[KeyAt]
key = M
type = cycle
$at = 0,1
[Present]
if cursor_x > 0.3 && cursor_x < 0.5
    $top = 1
endif
[TextureOverrideNear]
hash = 11111111
if cursor_y > $at && cursor_y < $at + 0.2
    $near = 1
endif
");
    assert_eq!(buttons.iter().map(|button| after(button, &[])).collect::<Vec<_>>(), [set("top", 1.0)]);
}
