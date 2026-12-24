// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use crate::fixture::draws;

#[test]
fn a_removal_is_a_skip_with_nothing_drawn_beside_it() {
    let ini = "\
[TextureOverrideComponent0.A]
hash = 34c0d81d
hash = 0266ab77
handling = skip

[TextureOverrideNoted]
hash = 1234abcd
handling = skip ; the hat

[TextureOverrideComponent0]
hash = 0266ab77
match_first_index = 0
match_index_count = 12846
handling = skip
drawindexed = 12846, 0, 0

[TextureOverrideTexture0]
hash = 7197796d
this = ResourceTexture0

[ShaderOverrideUnderskirt]
hash = 4550ce9123750ba7
handling = skip
";
    let removals = draws(ini).removals;
    assert_eq!(removals.len(), 1, "{removals:?}");
    assert_eq!(removals[0].section, "TextureOverrideComponent0.A");
    assert_eq!(removals[0].hash, "34c0d81d");
    assert_eq!(removals[0].part, None);
    assert!(removals[0].condition.is_always());
}

#[test]
fn a_removal_under_else_holds_where_the_branch_does_not() {
    let ini = "\
[Constants]
global persist $hair = 0
global persist $hat = 1

[TextureOverrideOriginalHairAcc1]
hash = 6929DC64
if $Hair == 0 && $Hat == 1
else
\thandling = skip
endif
";
    let removals = draws(ini).removals;
    assert_eq!(removals.len(), 1);
    assert_eq!(removals[0].hash, "6929dc64");
    let when = &removals[0].condition;
    let state = |hair: i32, hat: i32| BTreeMap::from([(String::from("hair"), hair), (String::from("hat"), hat)]);
    assert!(!when.holds(&state(0, 1)));
    assert!(when.holds(&state(1, 0)));
}

fn parts_removed(sections: &str) -> Vec<(String, Option<(u32, u32)>)> {
    draws(sections).removals.into_iter().map(|r| (r.section, r.part)).collect()
}

#[test]
fn a_ranged_skip_that_draws_nothing_removes_the_one_part_it_states() {
    let ini = "[TextureOverrideMark]\nhash = 4e4dc18e\nmatch_first_index = 31824\nmatch_index_count = 492\nhandling = skip\n";
    assert_eq!(parts_removed(ini), [(String::from("TextureOverrideMark"), Some((31824, 492)))]);
}

#[test]
fn a_ranged_skip_the_mesh_numbers_is_the_meshes_own() {
    let ini = "[TextureOverrideComponent5]\nhash = 4e4dc18e\nmatch_first_index = 500\nmatch_index_count = 90\nhandling = skip\n";
    assert_eq!(parts_removed(ini), []);
}

#[test]
fn a_part_of_a_mesh_that_skips_the_game_is_kept_apart_under_its_skip_however_many_switches_draw_it_or_none() {
    let mesh = |first: &str| {
        format!(
            "[Constants]\nglobal persist $style = 0\n[KeyStyle]\nkey = VK_F1\ntype = cycle\n$style = 0,1,2\n\
             [TextureOverrideComponent0]\nhash = 4e4dc18e\nmatch_first_index = 0\nmatch_index_count = 90\n{first}\nif $style == 1\n    drawindexed = 90, 0, 0\nendif\n\
             [TextureOverrideComponent1]\nhash = 4e4dc18e\nmatch_first_index = 90\nmatch_index_count = 30\nhandling = skip\n"
        )
    };
    let at = |style: i32| BTreeMap::from([(String::from("style"), style)]);
    let said = |first: &str| {
        let read = draws(&mesh(first));
        assert_eq!(read.removals, []);
        read.skipped.iter().map(|r| (r.part, r.condition.holds(&at(0)), r.condition.holds(&at(1)), r.condition.holds(&at(2)))).collect::<Vec<_>>()
    };
    let undrawn = (Some((90, 30)), true, true, true);
    assert_eq!(said("handling = skip"), [(Some((0, 90)), true, true, true), undrawn]);
    assert_eq!(said("if $style == 2\n    handling = skip\nendif"), [(Some((0, 90)), false, false, true), undrawn]);
    assert_eq!(said("if $style == 1\n    handling = skip\nendif"), [undrawn]);
    let pairs: String = (0..40).map(|i| format!("global persist $color_{i} = 0\nglobal persist $key_{i} = 0\n")).collect();
    let drawn: String = (0..40).map(|i| format!("if $color_{i} == 1 && $key_{i} == 1\n    drawindexed = 90, {}, 0\nendif\n", i * 90)).collect();
    let paired = draws(&format!("[Constants]\n{pairs}[TextureOverrideComponent0]\nhash = 4e4dc18e\nmatch_first_index = 0\nmatch_index_count = 90\nhandling = skip\n{drawn}"));
    assert!(paired.skipped.iter().map(|r| r.condition.is_always()).eq([true]), "{:?}", paired.skipped);
}

#[test]
fn a_part_a_mod_draws_again_by_no_range_read_is_not_skipped_there_and_a_draw_of_no_index_stands_in_for_nothing() {
    let said = |body: &str| {
        let ini = format!(
            "namespace = Mine\n[Constants]\nglobal persist $mask = 0\n[KeyMask]\nkey = VK_F1\ntype = cycle\n$mask = 0,1\n\
             [TextureOverrideComponent0]\nhash = 4e4dc18e\nmatch_first_index = 0\nmatch_index_count = 90\nhandling = skip\n{body}\n"
        );
        let at = |mask: i32| BTreeMap::from([(String::from("\\mine\\mask"), mask)]);
        draws(&ini).skipped.iter().map(|r| (r.condition.holds(&at(0)), r.condition.holds(&at(1)))).collect::<Vec<_>>()
    };
    assert_eq!(said("if $mask == 1\n    draw = from_caller\nendif"), [(true, false)]);
    assert_eq!(said("run = CommandListAgain\n[CommandListAgain]\nif $mask == 1\n    draw = from_caller\nendif"), [(true, false)]);
    assert_eq!(said("run = CommandList\\Mine\\Again\n[CommandListAgain]\ndrawindexed = $mask, 0, 0"), []);
    assert_eq!(said("run = CommandList\\Other\\CleanUp"), [(true, true)]);
    assert_eq!(said("drawindexed = 0, 0, 0"), [(true, true)]);
    assert_eq!(said("drawindexed = 90, 0, 0"), []);
}

#[test]
fn a_part_whose_section_leaves_the_games_draw_alone_is_kept_and_one_that_skips_it_binds_buffers_or_draws_is_not() {
    let kept = |first: &str| {
        draws(&format!(
            "[Constants]\nglobal persist $x = 0\n[KeyX]\nkey = VK_F1\ntype = cycle\n$x = 0,1\n[TextureOverrideComponent0]\nhash = 4e4dc18e\nmatch_first_index = 0\nmatch_index_count = 90\n{first}\n\
             [TextureOverrideComponent1]\nhash = 4e4dc18e\nmatch_first_index = 90\nmatch_index_count = 30\nib = ResourceIB\nhandling = skip\ndrawindexed = 30, 0, 0\n\
             [ResourceIB]\nformat = DXGI_FORMAT_R32_UINT\nfilename = a.ib\n[CommandListMerge]\n$x = 1\n"
        ))
        .kept
    };
    assert_eq!(kept("run = CommandListMerge"), [0]);
    let hidden = "run = CommandListHide\n[CommandListHide]\nif $x == 1\n    ib = null\nendif";
    for not in ["handling = skip", "ib = null", "vb0 = ResourceIB", "drawindexed = 90, 0, 0", hidden] {
        assert!(kept(not).is_empty(), "{not}");
    }
}

#[test]
fn a_skip_stating_a_first_index_alone_removes_the_part_starting_there_and_an_empty_range_nothing() {
    let half = "[TextureOverrideHalf]\nhash = 4e4dc18e\nmatch_first_index = 7\nhandling = skip\n";
    let empty = "[TextureOverrideEmpty]\nhash = 4e4dc18e\nmatch_first_index = 7\nmatch_index_count = 0\nhandling = skip\n";
    assert_eq!((parts_removed(half), parts_removed(empty)), (vec![(String::from("TextureOverrideHalf"), Some((7, 0)))], vec![]));
}

#[test]
fn a_part_binding_no_index_buffer_is_removed_where_it_binds_none_and_drawn_by_no_section_after_it() {
    let follower = "[TextureOverrideIB]\nhash = aa\nhandling = skip\ndrawindexed = auto\n";
    let part = |body: &str| format!("[TextureOverrideA]\nhash = aa\nmatch_first_index = 0\n{body}");
    let file = "[ResourceAIB]\nformat = DXGI_FORMAT_R32_UINT\nfilename = a.ib\n";
    let (alone, followed) = (draws(&part("ib = null\n")), draws(&format!("{follower}{}", part("ib = null\n"))));
    let rebound = draws(&format!("{follower}{}{file}", part("ib = null\nib = ResourceAIB\n")));
    let removed = |read: &super::super::Draws| read.removals.iter().map(|r| (r.section.clone(), r.part, r.condition.is_always())).collect::<Vec<_>>();
    let a = vec![(String::from("TextureOverrideA"), Some((0, 0)), true)];
    assert_eq!((removed(&alone), removed(&followed)), (a.clone(), a));
    assert_eq!((followed.components.len(), followed.calls.len()), (0, 0));
    assert_eq!((removed(&rebound), rebound.components.len()), (vec![], 1));
    let keyed = draws(&format!("[Constants]\nglobal persist $x = 0\n{}{file}", part("if $x == 1\nib = null\nelse\nib = ResourceAIB\nendif\n")));
    let at = |x: i32| BTreeMap::from([(String::from("x"), x)]);
    assert_eq!(keyed.removals.iter().map(|r| (r.condition.holds(&at(0)), r.condition.holds(&at(1)))).collect::<Vec<_>>(), [(false, true)]);
}
