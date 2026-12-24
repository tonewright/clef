// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::runs::{held, runs};

const SAVED_BY_FLAG: &str = "
[Constants]
global persist $skirt = 1
global $flag = 0

[KeySkirt]
type = cycle
key = 1
$skirt = 0,1

[TextureOverrideComponent3]
hash = 12345678
match_first_index = 0
run = CommandListFlag
run = CommandListSave
drawindexed = 4, 5, 0
AGAIN
run = CommandListRestore
drawindexed = 6, 7, 0

[CommandListFlag]
$flag = 0
if $skirt == 1 && ps-t1 == 7.5
    $flag = 1
endif

[CommandListSave]
if $flag == 1
    ResourceSaved = ref ps-t0
    ps-t0 = ref ResourceSheet
endif

[CommandListRestore]
if $flag == 1
    ps-t0 = ref ResourceSaved
endif

[ResourceSaved]
[ResourceSheet]
";

fn at_draws(again: &str) -> (Vec<String>, Vec<String>) {
    let source = SAVED_BY_FLAG.replace("AGAIN", again);
    let bound = |text| held(&runs(&source, "TextureOverrideComponent3", text), 1, "ps-t0");
    (bound("drawindexed = 4, 5, 0"), bound("drawindexed = 6, 7, 0"))
}

#[test]
fn a_slot_saved_and_put_back_in_two_lists_under_one_flag_game_state_sets_is_the_game_s_again() {
    assert_eq!(at_draws(""), (vec![String::from("unknown")], vec![String::from("game")]));
}

#[test]
fn a_flag_set_again_between_the_save_and_the_put_back_leaves_the_slot_unknown() {
    assert_eq!(at_draws("run = CommandListFlag").1, [String::from("unknown")]);
}
