// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_framework_table::fixture::LOADER;
use xxmi_program::Program;
use xxmi_facts::Seen;
use xxmi_host::Scene;

use super::settle_drawn;

const BC7: u32 = 98;
const BC3: u32 = 77;
const R8: u32 = 61;

const INI: &str = r"
[TextureOverrideComponent3BC7]
match_first_index = 0
match_index_count = 100
match_format = BC7_TYPELESS
filter_index = 1.5

[TextureOverrideComponent3BC3]
match_first_index = 0
match_index_count = 100
match_format = BC3_UNORM
filter_index = 2.5

[TextureOverrideComponent3]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 100
if ps-t0 == 1.5 && ps-t1 == 2.5
    drawindexed = 1, 0, 0
elif ps-t1 == 2.5 && ps-t2 == 2.5
    drawindexed = 2, 0, 0
endif
if ps-t2 == 0
    drawindexed = 3, 0, 0
endif
if ps == 9.9
    drawindexed = 4, 0, 0
endif
";

fn drawn(source: &str, seen: Seen) -> Vec<(usize, bool)> {
    let program = Program::read(source).seeing(seen);
    let settled = settle_drawn(&program, &Scene::drawing(&LOADER, &program), &BTreeMap::new());
    let lines: Vec<&str> = source.lines().collect();
    settled
        .draws()
        .into_iter()
        .filter_map(|(_, line, certain)| Some((lines[line].trim().strip_prefix("drawindexed = ")?.split(',').next()?.parse().ok()?, certain)))
        .collect()
}

fn layout_c() -> Seen {
    Seen::default().with(0, 100, [(0, BC7), (1, BC3), (2, R8)])
}

#[test]
fn a_texture_test_reads_the_tag_of_the_format_the_game_binds_there() {
    let arms: Vec<(usize, bool)> = drawn(INI, layout_c()).into_iter().filter(|(draw, _)| *draw <= 2).collect();
    assert_eq!(arms, [(1, true)]);
}

#[test]
fn a_part_s_range_is_the_first_its_section_states() {
    let restated = INI.replace("match_index_count = 100\nif ps-t0", "match_index_count = 100\nmatch_index_count = 200\nif ps-t0");
    assert!(drawn(&restated, layout_c()).contains(&(1, true)));
}

#[test]
fn a_texture_no_section_tags_reads_zero() {
    assert!(drawn(INI, layout_c()).contains(&(3, true)));
}

#[test]
fn a_test_is_unknown_where_the_game_showed_nothing_of_the_part() {
    let elsewhere = Seen::default().with(0, 200, [(0, BC7), (1, BC3), (2, R8)]);
    assert_eq!(drawn(INI, elsewhere), [(1, false), (2, false), (3, false)]);
    assert_eq!(drawn(INI, Seen::default()), [(1, false), (2, false), (3, false)]);
}

#[test]
fn a_test_is_unknown_where_two_parts_of_one_range_disagree() {
    let seen = layout_c().with(0, 100, [(0, BC3), (1, BC3), (2, R8)]);
    assert_eq!(drawn(INI, seen), [(1, false), (3, true)]);
}

#[test]
fn a_part_bound_alone_holds_nothing_at_another_register_unless_a_binding_of_it_holds_one_there() {
    let alone = Seen::default().bound(0, 100, [(0, BC7), (1, BC3)]);
    assert_eq!((drawn(INI, alone.clone()), drawn(INI, Seen::default().with(0, 100, [(0, BC7), (1, BC3)]))), (vec![(1, true), (3, true)], vec![(1, true), (3, false)]));
    assert!(drawn(INI, alone.clone().bound(0, 100, [(0, BC7), (1, BC3), (2, R8)])).contains(&(3, false)));
    let row = Seen::default().with(0, 100, [(0, BC7)]);
    assert_eq!((alone.apart(&layout_c(), &[2]), alone.apart(&layout_c(), &[0, 1]), row.apart(&layout_c(), &[1, 2])), (true, false, false));
}

#[test]
fn a_shader_test_is_false_where_no_section_tags_a_shader() {
    assert!(!drawn(INI, layout_c()).iter().any(|(draw, _)| *draw == 4));
}

#[test]
fn a_shader_test_or_a_variable_its_section_sets_for_the_draw_is_unknown_where_a_section_tags_one() {
    let tagged = format!("{INI}\n[ShaderOverrideLit]\nhash = bbbbbbbb\nfilter_index = 9.9\n");
    assert!(drawn(&tagged, layout_c()).contains(&(4, false)));
    let carried = format!("[Constants]\nglobal $lit = 0\n{}", tagged.replace("if ps == 9.9", "if $lit == 1").replace("filter_index = 9.9\n", "filter_index = 9.9\n$lit = 1\npost $lit = 0\n"));
    assert!(drawn(&carried, layout_c()).contains(&(4, false)));
}

#[test]
fn a_tag_matched_by_hash_is_read_only_where_a_test_names_its_value() {
    let marked = format!("{INI}\n[TextureOverrideMark]\nhash = cccccccc\nfilter_index = 7.5\n");
    let arms: Vec<(usize, bool)> = drawn(&marked, layout_c()).into_iter().filter(|(draw, _)| *draw <= 2).collect();
    assert_eq!(arms, [(1, true)]);
    let named = marked.replace("if ps == 9.9", "if ps-t3 == 7.5\n    drawindexed = 5, 0, 0\nendif\nif ps == 9.9");
    let arms: Vec<(usize, bool)> = drawn(&named, layout_c()).into_iter().filter(|(draw, _)| *draw <= 2).collect();
    assert_eq!(arms, [(1, false), (2, false)]);
}

#[test]
fn a_format_test_reads_the_format_the_game_binds_there() {
    let tested = "[TextureOverrideComponent3]\nhash = aaaaaaaa\nmatch_first_index = 0\nmatch_index_count = 100\nif ps-t0->format == DXGI_FORMAT_BC7_UNORM\n    drawindexed = 1, 0, 0\nendif\nif ps-t0->format == 99\n    drawindexed = 2, 0, 0\nendif\n";
    assert_eq!(drawn(tested, layout_c()), [(1, true)]);
    assert_eq!(drawn(tested, Seen::default()), [(1, false), (2, false)]);
}

#[test]
fn a_list_reads_the_registers_of_the_part_whose_section_runs_it_each_part_its_own() {
    let lists = r"
[TextureOverrideComponent3]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 100
run = CommandListPick
run = CommandListShared

[TextureOverrideComponent4]
hash = aaaaaaaa
match_first_index = 100
match_index_count = 50
run = CommandListShared

[CommandListPick]
run = CommandListInner

[CommandListInner]
if ps-t0->format == DXGI_FORMAT_BC7_UNORM
    drawindexed = 1, 0, 0
endif

[CommandListShared]
if ps-t0->format == DXGI_FORMAT_BC7_UNORM
    drawindexed = 2, 0, 0
endif
";
    let seen = layout_c().with(100, 50, [(0, BC3)]);
    assert_eq!(drawn(lists, seen), [(1, true), (2, true)]);
}

#[test]
fn a_register_at_or_past_one_holding_the_frames_is_unknown() {
    let tested = "[TextureOverrideComponent3]\nhash = aaaaaaaa\nmatch_first_index = 0\nmatch_index_count = 100\nif ps-t0->format == DXGI_FORMAT_BC7_UNORM\n    drawindexed = 1, 0, 0\nendif\nif ps-t2->format == DXGI_FORMAT_R8_UNORM\n    drawindexed = 2, 0, 0\nendif\n";
    let seen = Seen::default().with(0, 100, [(0, BC7), (1, 0), (2, R8)]);
    assert_eq!(drawn(tested, seen), [(1, true), (2, false)]);
}
