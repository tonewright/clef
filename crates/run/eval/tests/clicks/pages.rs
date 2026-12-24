// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_button_on_a_page_a_click_turns_to_is_read_through_that_click() {
    let found = one("[Constants]
global persist $top = 0
global persist $skirt = 0
global $page = 0
global $over = 0

[KeyClick]
key = VK_LBUTTON
run = CommandListClick

[CommandListClick]
if $over == 1
    $page = ($page + 1) % 2
elif $over == 2
    $top = 1 - $top
elif $over == 3
    $skirt = 1 - $skirt
endif

[Present]
$over = 0
if cursor_x > 0.1 && cursor_x < 0.2
    $over = 1
endif
if $page == 0
    if cursor_x > 0.3 && cursor_x < 0.4
        $over = 2
    endif
else
    if cursor_x > 0.5 && cursor_x < 0.6
        $over = 3
    endif
endif
");
    let said: Vec<_> = found.iter().map(|button| (after(button, &[]), button.through.len())).collect();
    assert_eq!(said, [(set("top", 1.0), 0), (set("skirt", 1.0), 1)], "{found:#?}");
    let turn = &found[1].through[0];
    assert_eq!(turn.key.as_ref().map(|(section, at)| (section.as_str(), *at)), Some(("keyclick", 0)));
    assert!(turn.at.0 > 0.1 && turn.at.0 < 0.2);
}

#[test]
fn each_page_a_click_turns_to_is_read_from_the_page_it_was_turned_on() {
    let found = one(&format!("{LISTED}
[CommandListClick]
if $over == 1
    $tab = 1
elif $over == 2
    $tab = 2
    $top = 0
elif $over == 3
    $top = 1 - $top
elif $over == 4
    $skirt = 1 - $skirt
elif $over == 5
    $sub = 1
elif $over == 6
    $top = 2
endif

[Present]
$over = 0
if cursor_x > 0.1 && cursor_x < 0.2
    $over = 1
elif cursor_x > 0.3 && cursor_x < 0.4
    $over = 2
endif
if $tab == 1
    if cursor_x > 0.5 && cursor_x < 0.6
        $over = 3
    endif
    if $sub == 0
        if cursor_x > 0.7 && cursor_x < 0.8
            $over = 5
        endif
    else
        if cursor_x > 0.7 && cursor_x < 0.8
            $over = 6
        endif
    endif
elif $tab == 2
    if cursor_x > 0.5 && cursor_x < 0.6
        $over = 4
    endif
endif
"));
    let said: Vec<_> = found.iter().map(|button| (after(button, &[]), button.through.len())).collect();
    assert_eq!(said, [(set("top", 0.0), 0), (set("top", 1.0), 1), (set("skirt", 1.0), 1), (set("top", 2.0), 2)], "{found:#?}");
}

#[test]
fn a_menu_has_as_many_pages_as_its_first_has_places_and_no_more() {
    let read = |pages: usize| menu(&format!("{LISTED}
[CommandListClick]
if $over == 1
    $page = ($page + 1) % {pages}
elif $over == 2
    $top = $page
endif

[Present]
$over = 0
if cursor_x > 0.1 && cursor_x < 0.2
    $over = 1
elif $page < {pages} && cursor_y > 0.5
    $over = 2
endif
"));
    let six = read(6);
    assert!(!six.over, "{six:#?}");
    assert_eq!(six.buttons.iter().map(|button| button.through.len()).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5]);
    assert_eq!(read(7), Menu { over: true, ..Menu::default() });
}

#[test]
fn a_variable_a_place_is_worked_out_from_turns_no_page() {
    let found = one(&format!("{LISTED}
[CommandListClick]
if cursor_x > 0.1 && cursor_x < 0.2
    $scroll = ($scroll + 1) % 3
elif $scroll < 3
    if cursor_y > 0.3 - 0.1 * $scroll && cursor_y < 0.4 - 0.1 * $scroll
        $top = 1 - $top
    endif
endif
"));
    let said: Vec<_> = found.iter().map(|button| (after(button, &[]), button.through.len())).collect();
    assert_eq!(said, [(set("top", 1.0), 0)], "{found:#?}");
}

#[test]
fn a_hit_test_in_a_list_another_ini_holds_is_read_where_that_ini_s_constants_put_it() {
    let menu = r"namespace = menu
[KeyClick]
key = VK_LBUTTON
run = CommandListClick

[CommandListClick]
if $\lib\over == 1
    $\lib\tab = 1
elif $\lib\over == 2
    run = CommandList\lib\Copy
endif

[Present]
run = CommandList\lib\Hit
";
    let lib = r"namespace = lib
[Constants]
global $shift = 0.5
global $over = 0
global $tab = 0

[KeyShift]
key = VK_RIGHT
run = CommandListShift

[CommandListShift]
$shift = $shift + 0.5

[CommandListCopy]
$\m\top = $\m\skirt

[CommandListHit]
$over = 0
if cursor_x > 0.1 + $shift && cursor_x < 0.2 + $shift
    $over = 1
endif
if $tab == 1
    if cursor_x > 0.3 && cursor_x < 0.4
        $over = 2
    endif
endif
";
    let part = format!("namespace = m\n[Constants]\nglobal persist $top = 0\nglobal persist $skirt = 0\n\n[KeySkirt]\nkey = VK_F7\ntype = cycle\n$skirt = 0, 1, 2\n{PART}");
    let apart = "namespace = apart\n[Constants]\nglobal $shift = 3\n";
    let found: Vec<Vec<Button>> = menus(&[apart, menu, lib, &part]).into_iter().map(|menu| menu.buttons).collect();
    assert_eq!(found.iter().map(Vec::len).collect::<Vec<_>>(), [0, 1, 0, 0], "{found:#?}");
    let button = &found[1][0];
    assert!(button.through.len() == 1 && button.through[0].at.0 > 0.6 && button.through[0].at.0 < 0.7, "{button:#?}");
    let state: BTreeMap<String, i32> = [(r"\m\skirt".to_string(), 2)].into();
    let sets: Vec<_> = button.groups.iter().flatten().filter(|piece| *piece.when.at_state(&state)).flat_map(|piece| piece.sets.clone()).collect();
    assert_eq!(sets, set(r"\m\top", 2.0));
    let alone = format!("namespace = m\n{CLICKED}\n[Present]\nif $clicked == 1 && cursor_x > 0.1 && cursor_x < 0.2\n    $top = 1 - $top\nendif\n{PART}");
    assert_eq!(menus(&[apart, &alone])[1].buttons.len(), 1, "an ini read with nothing beside it is read by its own table");
}

#[test]
fn a_click_that_turns_two_variables_turns_to_one_page_and_writes_what_it_writes_beside() {
    let found = one(&format!("{LISTED}
[CommandListClick]
if $over == 1
    $skirt = 0
    if $top == 0
        $tab = 1
        $sub = 2
    endif
elif $over == 2
    $skirt = 1 - $skirt
endif

[Present]
$over = 0
if cursor_x > 0.1 && cursor_x < 0.2
    $over = 1
endif
if $tab == 1
    if $sub == 2
        if cursor_x > 0.3 && cursor_x < 0.4
            $over = 2
        endif
    endif
endif
"));
    let said: Vec<_> = found.iter().map(|button| (after(button, &[("skirt", 1)]), button.through.len())).collect();
    assert_eq!(said, [(set("skirt", 0.0), 0), (set("skirt", 0.0), 1)], "{found:#?}");
}
