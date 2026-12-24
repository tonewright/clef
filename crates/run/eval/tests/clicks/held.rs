// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_write_waiting_on_what_the_frame_before_found_under_the_cursor_is_the_click_s() {
    let found = one(&format!("{CLICKED}
[Present]
if $clicked == 1 && $over == 1
    $top = 1 - $top
endif
$over = 0
if cursor_x > 0.1 && cursor_x < 0.2
    $over = 1
endif
"));
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(after(&found[0], &[("clicked", 1), ("top", 0)]), set("top", 1.0));
}

#[test]
fn a_click_past_the_menu_that_closes_it_is_no_button_nor_is_the_menu_s_face() {
    let found = one(&format!("{CLICKED}
[Present]
if $clicked == 1
    if cursor_x > 0.1 && cursor_x < 0.2
        $top = 1 - $top
    elif !(cursor_x > 0.05 && cursor_x < 0.5)
        $open = 0
    endif
endif
"));
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(after(&found[0], &[("clicked", 1), ("top", 0)]), set("top", 1.0));
}

#[test]
fn a_button_writing_what_no_run_tells_says_the_switch_unsaid() {
    let found = one(&format!("{CLICKED}
[Present]
if $clicked == 1 && cursor_x > 0.1 && cursor_x < 0.2
    $top = time
endif
"));
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].unsaid, [r"\m\top"]);
}

#[test]
fn what_rests_anywhere_and_is_not_saved_is_held_where_constants_puts_it() {
    let found = one(&format!("{CLICKED}
[KeyDown]
key = VK_DOWN
run = CommandListDown

[CommandListDown]
$sel = $sel + 1

[Present]
if $clicked == 1 && cursor_x > 0.1 + 0.2 * $sel && cursor_x < 0.2 + 0.2 * $sel
    $top = 1 - $top
endif
"));
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].press.at.0 > 0.1 && found[0].press.at.0 < 0.2);
}

#[test]
fn a_variable_is_held_at_its_constant_where_it_rests_anywhere_and_not_where_the_inputs_decide_it() {
    let found = one(&format!("{CLICKED}
[Present]
$at = cursor_window_x / window_width
if $clicked == 1
    if $at > $left + 0.05 && $at < $left + 0.15
        $top = 1 - $top
    elif $at > $left + 0.5
        $left = $at - 0.5
    endif
endif
"));
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].unsaid.is_empty() && found[0].press.at.0 > 0.1 && found[0].press.at.0 < 0.2, "{found:#?}");
    assert_eq!(after(&found[0], &[("clicked", 1), ("top", 0)]), set("top", 1.0));
    let found = one(&format!("{LISTED}
[CommandListClick]
if $over == 1
    $top = 1 - $top
endif

[Present]
$over = 0
if $shown == 1 && cursor_x > 0.1 && cursor_x < 0.2
    $over = 1
endif
$shown = $skirt
"));
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!((after(&found[0], &[("skirt", 1)]), after(&found[0], &[("skirt", 0)])), (set("top", 1.0), Vec::new()), "what the inputs decide is as they decide it");
}

#[test]
fn a_key_that_only_sets_what_a_hit_takes_back_is_pressed_with_the_click() {
    let found = one("[Constants]
global persist $top = 0
global $clicked = 0

[KeyClick]
key = VK_LBUTTON
$clicked = 1

[Present]
if $clicked == 1
    if cursor_x > 0.1 && cursor_x < 0.2
        $top = 1 - $top
        $clicked = 0
    endif
endif
");
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(keyed(&found[0]), Some(("keyclick", 0)));
    assert_eq!((after(&found[0], &[("top", 0)]), after(&found[0], &[("top", 1)])), (set("top", 1.0), set("top", 0.0)));
}
