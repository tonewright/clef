// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::tests::{named, of};
use super::{Drive, Kind};

const MENU_OVER_SHAPES: &str = r"
[Constants]
global $menu = 0
global persist $size = 0
global persist $target = 0
global persist $toy = 0
global $hovering = 0
global $dt = 0
global $ts = 0

[KeyMenu]
key = /
type = cycle
$menu = 0,1

[KeyClickedToy]
condition = $menu == 1 && $hovering == 1
key = VK_LBUTTON
run = CommandListClickedToy

[CommandListClickedToy]
$toy = 1 - $toy
run = CommandListSetToyShape

[Present]
$dt = time - $ts
$ts = time
if $menu
    run = CommandListMenu
endif

[CommandListMenu]
$hovering = cursor_x > 0.5
run = CommandListEase

[CommandListEase]
local $td = 0.033
local $ds = ($target - $size) / $td
$size = $size + $ds * $dt
run = CommandListSetSize

[CommandListSetSize]
$\Loader\shapekey_id = 105
$\Loader\shapekey_value = $size
run = CommandList\Loader\SetShapeKey

[CommandListSetToyShape]
$\Loader\shapekey_id = 89
if $toy == 1
    $\Loader\shapekey_value = 1
else
    $\Loader\shapekey_value = 0
endif
run = CommandList\Loader\SetShapeKey

[TextureOverrideComponent0]
hash = aaaaaaaa
drawindexed = 10, 0, 0
";

#[test]
fn a_menu_that_only_sends_shape_key_weights_again_chooses_none() {
    let found = of(&[MENU_OVER_SHAPES]);
    assert!(named(&found, "menu").chooses.is_empty(), "{:?}", named(&found, "menu"));
    assert!(!named(&found, "size").drives.is_empty(), "{:?}", named(&found, "size"));
    assert_eq!(named(&found, "toy").chooses, [Drive::ShapeKey(89)]);
}

#[test]
fn a_guard_that_picks_the_weight_it_sends_chooses_that_shape_key() {
    let found = of(&[r"
[Constants]
global persist $big = 0

[KeyBig]
key = B
type = cycle
$big = 0,1

[Present]
run = CommandListSetBig

[CommandListSetBig]
$\Loader\shapekey_id = 7
if $big == 1
    $\Loader\shapekey_value = 1
else
    $\Loader\shapekey_value = 0
endif
run = CommandList\Loader\SetShapeKey

[TextureOverrideComponent0]
hash = aaaaaaaa
drawindexed = 10, 0, 0
"]);
    assert_eq!(named(&found, "big").chooses, [Drive::ShapeKey(7)]);
}

const SHAPE_KEY_BIG: &str = r"
[Constants]
global persist $big = 0

[KeyBig]
key = B
type = cycle
$big = 0,1
";

#[test]
fn a_run_under_a_local_computed_from_a_key_chooses_what_the_list_drives() {
    let found = of(&[&format!("{SHAPE_KEY_BIG}{}", r"
[TextureOverrideComponent0]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 10
local $on = $big
if $on == 1
    run = CommandListBig
endif
drawindexed = 10, 0, 0

[CommandListBig]
$\Loader\shapekey_id = 7
$\Loader\shapekey_value = 1
")]);
    let big = named(&found, "big");
    assert!(big.drives.is_empty() && big.chooses == [Drive::ShapeKey(7)], "{big:?}");
}

#[test]
fn a_callers_guard_read_back_through_a_local_does_not_choose_a_weight() {
    let found = of(&[&format!("{SHAPE_KEY_BIG}{}", r"
global $menu = 0

[KeyMenu]
key = /
type = cycle
$menu = 0,1

[Present]
if $menu == 1
    run = CommandListShape
endif

[TextureOverrideComponent0]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 10
run = CommandListShape
drawindexed = 10, 0, 0

[CommandListShape]
$\Loader\shapekey_id = 7
local $on = $big
if $on == 1
    $\Loader\shapekey_value = 1
endif
")]);
    assert!(named(&found, "menu").chooses.is_empty() && !named(&found, "big").chooses.is_empty(), "{found:?}");
}

#[test]
fn a_click_through_a_local_copy_of_the_cursor_is_the_menus_choice() {
    let found = of(&[r"
[Constants]
global $menu = 0
global persist $hat = 0

[KeyMenu]
key = /
type = cycle
$menu = 0,1

[Present]
if $menu == 1
    local $cpx = cursor_x
    if $cpx > 0.5
        $hat = 1
    endif
endif

[TextureOverrideComponent0]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 10
if $hat == 1
    drawindexed = 10, 0, 0
endif
"]);
    assert_eq!(named(&found, "hat").kind, Kind::Menu);
}


#[test]
fn a_shape_key_id_spelled_over_constants_is_that_key_and_one_a_key_or_a_step_moves_is_none() {
    let drives = |id: &str, more: &str| {
        let found = of(&[&format!(r"
[Constants]
global $first = 161
global $each = 3
global $last = 0
$last = $first + $each * 2
global $picked = 0
global persist $size = 0

[KeySize]
key = VK_RIGHT
type = hold
run = CommandListGrow

[CommandListGrow]
$size = $size + 0.05
$\Loader\shapekey_id = {id}
$\Loader\shapekey_value = $size
run = CommandList\Loader\SetShapeKey

[TextureOverrideComponent0]
hash = aaaaaaaa
drawindexed = 10, 0, 0
{more}")]);
        named(&found, "size").drives.clone()
    };
    assert_eq!(["$first", "$first + 1", "$last"].map(|id| drives(id, "")), [161, 162, 167].map(|key| vec![Drive::ShapeKey(key)]));
    let cycled = "\n[KeyPick]\nkey = 9\ntype = cycle\n$picked = 0,1\n";
    assert_eq!(drives("$first + $picked", cycled), []);
    assert_eq!(drives("$first", "\n[Present]\nif $picked == 1\n    $first = 162\nendif\n"), []);
}
