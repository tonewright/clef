// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::runs::{held, partly, runs};

const PASS: &str = "o0->format == 10";
const DRESSED_KEEPS: &str = "    ps-t1 = ResourceSheet\nelse\n    vb0 = ResourceMoved";

fn at(test: &str, arms: &str, skirt: i32, slot: &str) -> Vec<String> {
    held(&runs(&partly(test, arms), "TextureOverrideComponent0", "drawindexed = 4, 5, 0"), skirt, slot)
}

#[test]
fn a_stream_a_target_format_parts_is_the_one_the_way_dressing_the_draw_in_the_mods_sheets_reads() {
    assert_eq!(at(PASS, DRESSED_KEEPS, 0, "vb0"), ["resourceposition"]);
    assert_eq!(at(PASS, "    vb0 = ResourceMoved\n    ps-t1 = ResourceSheet", 0, "vb0"), ["resourcemoved"]);
}

#[test]
fn a_switch_beside_the_target_format_still_parts_the_states() {
    let test = format!("$skirt == 1 && {PASS}");
    assert_eq!((at(&test, DRESSED_KEEPS, 1, "vb0"), at(&test, DRESSED_KEEPS, 0, "vb0")), (vec![String::from("resourceposition")], vec![String::from("resourcemoved")]));
}

#[test]
fn a_way_dressing_the_draw_over_the_games_own_stream_leaves_the_stream_the_mod_binds() {
    assert_eq!(at(PASS, "    ps-t1 = ResourceSheet\nelse\n    vb1 = ResourceMoved", 0, "vb1"), ["resourcemoved"]);
}

#[test]
fn where_both_ways_dress_the_draw_or_one_only_under_a_switch_or_the_slot_is_a_sheet_the_writing_way_holds_it() {
    assert_eq!(at(PASS, "    ps-t1 = ResourceSheet\nelse\n    ps-t2 = ResourceSheet\n    vb0 = ResourceMoved", 0, "vb0"), ["resourcemoved"]);
    assert_eq!(at(PASS, "    if $skirt == 1\n        ps-t1 = ResourceSheet\n    endif\nelse\n    vb0 = ResourceMoved", 1, "vb0"), ["resourcemoved"]);
    assert_eq!(at(PASS, "    ps-t1 = ResourceSheet\nelse\n    ps-t0 = null", 0, "ps-t0"), ["null"]);
}
