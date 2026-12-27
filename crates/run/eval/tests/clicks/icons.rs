// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

const ICONS: &str = "[Constants]
global persist $top = 0
global persist $tan = 0
global $page = 0
global $over = 0
global $pressed = 0
global $lang = 1

[KeyClick]
key = VK_LBUTTON
run = CommandListClick

[CommandListClick]
if $over == 1
    $page = 1 - $page
elif $over == 2
    $top = 1 - $top
elif $over == 3
    $top = 2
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
run = CommandListIcons

[CommandListIcons]
if $over == 2
    ps-t100 = ResourceTop
endif
if $over == 2 && $pressed == 1
    ps-t101 = ResourcePressed
endif
if $over == 2 && $lang == 1
    ps-t102 = ResourceWords
endif
if $page == 1
    if $over == 3
        if $lang == 1
            ps-t103 = ResourceSecond
        else
            ps-t103 = ResourceSecondEn
        endif
    endif
endif
if $tan == 1
    ps-t104 = ResourceTan
endif
if $top == 1
    ps-t105 = ResourceTopOn
endif

[ResourceTop]
[ResourceTopOn]
[ResourcePressed]
[ResourceWords]
[ResourceSecond]
[ResourceSecondEn]
[ResourceTan]
";

fn read() -> (Menu, Program) {
    (menu(ICONS), Program::read(&format!("namespace = m\n{ICONS}{PART}")))
}

#[test]
fn a_menu_s_icons_are_those_bound_under_a_test_of_what_its_hit_tests_read_or_a_button_keeps_or_writes() {
    let (menu, program) = read();
    let icons: Vec<String> = xxmi_menu::icons(&menu, &program).into_iter().map(|icon| icon.resource).collect();
    assert_eq!(icons, ["Top", "Pressed", "Words", "Second", "SecondEn", "TopOn"]);
}

#[test]
fn a_button_draws_the_icons_at_its_number_with_what_varies_beside_or_passed_over_at_where_it_starts() {
    let (menu, program) = read();
    let icons = xxmi_menu::icons(&menu, &program);
    let drawn: Vec<Vec<&str>> = menu.buttons.iter().map(|button| menu.drawn(button, &icons, &|name| program.declared(name))).collect();
    assert_eq!(drawn, [vec!["Top", "Words"], vec!["Second"]]);
}
