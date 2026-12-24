// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeSet;

use xxmi_frameworks::WWMI;
use xxmi_ini::eval::Seen;
use xxmi_ini::read_together_beside;
use xxmi_syntax::link::Registry;

const MENU: &str = "namespace = menu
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

const PART: &str = "namespace = m
[Constants]
global persist $top = 0

[TextureOverrideComponent0]
hash = c4df4691
match_first_index = 0
match_index_count = 30
if $top == 1
    drawindexed = 10, 0, 0
endif
";

#[test]
fn a_mod_s_menus_are_read_with_its_draws_one_an_ini_of_its_own() {
    let registries: [&Registry; 1] = [(WWMI.names)()];
    let read = |inis: &[(&str, &str)], beside: &[(&str, &str)]| read_together_beside(&WWMI, &registries, inis, beside, &Seen::default(), &BTreeSet::new()).menus;
    let own = read(&[(r"Mods\A\menu.ini", MENU), (r"Mods\A\part.ini", PART)], &[]);
    assert_eq!(own.iter().map(|menu| menu.buttons.len()).collect::<Vec<_>>(), [1, 0]);
    let beside = read(&[(r"Mods\A\part.ini", PART)], &[(r"Mods\B\menu.ini", MENU)]);
    assert_eq!(beside.iter().map(|menu| menu.buttons.len()).collect::<Vec<_>>(), [0]);
}

const FORM: &str = "namespace = {form}
[Constants]
global $mod_enabled = 0
global $object_detected = 0
global persist ${form}_top = 0

[Present]
if $object_detected
    $mod_enabled = 1
endif
post $object_detected = 0

[TextureOverride{form}]
hash = {hash}
match_first_index = 0
match_index_count = 30
$object_detected = 1
if ${form}_top == 1
    drawindexed = 10, 0, 0
endif
";

#[test]
fn a_menu_shown_while_a_form_another_ini_draws_is_on_screen_says_each_form_s_writes() {
    let registries: [&Registry; 1] = [(WWMI.names)()];
    let shown = MENU.replace(
        "    if cursor_x > 0.1 && cursor_x < 0.2\n        $\\m\\top = 1 - $\\m\\top\n    endif\n",
        "    if cursor_x > 0.1 && cursor_x < 0.2 && $\\main\\mod_enabled && $\\main\\object_detected == 1 && $\\ult\\object_detected == 0\n        $\\main\\main_top = 1 - $\\main\\main_top\n    endif\n    if cursor_x > 0.1 && cursor_x < 0.2 && $\\ult\\mod_enabled && $\\ult\\object_detected == 1\n        $\\ult\\ult_top = 1 - $\\ult\\ult_top\n    endif\n",
    );
    let form = |form: &str, hash: &str| FORM.replace("{form}", form).replace("{hash}", hash);
    let (main, ult) = (form("main", "c4df4691"), form("ult", "aa"));
    let menus = read_together_beside(&WWMI, &registries, &[(r"Mods\A\menu.ini", &shown), (r"Mods\A\main.ini", &main)], &[(r"Mods\B\ult.ini", &ult)], &Seen::default(), &BTreeSet::new()).menus;
    let sets: BTreeSet<&str> = menus[0].buttons.iter().flat_map(|button| button.groups.iter().flatten()).flat_map(|piece| piece.sets.iter().map(|(name, _)| name.as_str())).collect();
    assert_eq!((menus[0].buttons.iter().all(|button| button.unsaid.is_empty()), sets), (true, BTreeSet::from([r"\main\main_top", r"\ult\ult_top"])));
}
