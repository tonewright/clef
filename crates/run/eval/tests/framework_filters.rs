// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::OnceLock;

use xxmi_framework_table::{fixture::LOADER, Framework};
use xxmi_host::{filters::entry_sets_in, Scene};
use xxmi_program::{Filters, Program};
use xxmi_facts::Seen;
use xxmi_logic::{expr::Value, Compare, Condition};

use crate::conditions::run_under;
use crate::pass::{bound, seen_runs_under};
use crate::runs::runs_in;

const TAGS: &str = "namespace = tagged
[ShaderRegexMain]
shader_model = ps_5_0
filter_index = 7.1
[ShaderRegexOutline]
shader_model = ps_5_0
filter_index = 7.1
[TextureOverrideColour]
match_format = BC7_TYPELESS
match_mips = >10
filter_index = 7.3
";

fn filters() -> &'static Filters {
    static FILTERS: OnceLock<Filters> = OnceLock::new();
    FILTERS.get_or_init(|| Filters::read(&[TAGS]))
}

const TAGGED: Framework = Framework { filters: Some(filters), ..LOADER };

const PART: &str = "
[TextureOverrideComponent0]
hash = 12345678
match_first_index = 0
match_index_count = 100
if TEST
    ps-t0 = ResourceNormal
    ps-t3 = ResourceDiffuse
else if OTHER
    ps-t3 = ResourceDiffuse
endif
drawindexed = 100, 0, 0
[ResourceNormal]
[ResourceDiffuse]
";

fn worn(head: &str, test: &str, other: &str) -> Vec<Vec<(String, String)>> {
    let source = format!("{head}{}", PART.replace("TEST", test).replace("OTHER", other));
    seen_runs_under(&TAGGED, &source, &[(0, 98), (3, 98)]).into_iter().map(|(_, bound)| bound).collect()
}

fn material() -> Vec<Vec<(String, String)>> {
    bound(&[("ps-t0", "resourcenormal"), ("ps-t3", "resourcediffuse")])
}

#[test]
fn a_shader_the_mod_tags_nothing_of_reads_the_frameworks_tag_however_many_of_its_sections_declare_it() {
    let source = PART.replace("TEST", "ps == 7.1").replace("OTHER", "ps == 0");
    let program = Program::read(&source).seeing(Seen::default().with(0, 100, [(0, 98)]));
    let sets = entry_sets_in(&program, &Scene::drawing(&TAGGED, &program), &program);
    assert_eq!(sets.iter().map(|set| set.first().copied()).collect::<Vec<_>>(), [Some(Value::Num(7.1))]);
    assert_eq!(filters().shaders(), [7.1]);
}

#[test]
fn a_part_binding_under_its_own_register_tags_and_the_frameworks_shader_tag_wears_what_it_binds() {
    let own = "[TextureOverrideComponent0BC7]\nmatch_first_index = 0\nmatch_index_count = 100\nmatch_priority = 100\nmatch_format = BC7_TYPELESS\nfilter_index = 83.666755\n";
    assert_eq!(worn(own, "ps-t0 == 83.666755 && ps-t3 == 83.666755 && ps == 7.1", "ps == 0"), material());
}

#[test]
fn a_mod_tagging_a_shader_of_its_own_still_has_the_frameworks_tag_among_the_values_its_colour_pass_chooses() {
    let own = "[ShaderOverrideBack]\nhash = 3df800c350681ec9\nfilter_index = 1000\n";
    assert_eq!(worn(own, "ps == 7.1", "ps == 1000"), material());
}

#[test]
fn a_mods_own_tag_at_the_frameworks_priority_is_read_over_the_frameworks() {
    let own = "[TextureOverrideMine]\nmatch_format = BC7_UNORM\nfilter_index = 5\n";
    let source = format!("{own}{}", PART.replace("TEST", "ps-t0 == 5").replace("OTHER", "ps-t0 == 7.3"));
    let program = Program::read(&source).seeing(Seen::default().with(0, 100, [(0, 98)]));
    let sets = entry_sets_in(&program, &Scene::drawing(&TAGGED, &program), &program);
    assert_eq!(sets.iter().map(|set| set.first().copied()).collect::<Vec<_>>(), [Some(Value::Num(5.0))]);
}

#[test]
fn a_list_a_part_runs_reads_a_register_test_at_the_parts_own_range_and_not_beyond_it() {
    let own = "[TextureOverrideMine]\nmatch_format = BC7_UNORM\nfilter_index = 5\n";
    let listed = format!("{own}[TextureOverrideComponent0]\nhash = 12345678\nmatch_first_index = 0\nmatch_index_count = 100\nrun = CommandListPick\n[CommandListPick]\nif ps-t0 == 5\n    ps-t3 = ResourceDiffuse\nendif\ndrawindexed = 100, 0, 0\n[ResourceDiffuse]\n");
    let program = Program::read(&listed).seeing(Seen::default().with(0, 100, [(0, 98)]).with(100, 100, [(0, 61)]));
    let sets = entry_sets_in(&program, &Scene::drawing(&TAGGED, &program), &program);
    assert_eq!(sets, [[Value::Unknown], [Value::Num(5.0)]]);
}

#[test]
fn a_register_test_of_a_tag_only_the_framework_declares_reads_it_where_the_parts_format_matches() {
    assert_eq!(worn("", "ps-t0 == 7.3", "ps-t0 == 0"), material());
}

#[test]
fn a_way_testing_the_mods_tag_of_a_format_the_part_does_not_bind_is_not_taken_where_the_framework_alone_tags_its_format() {
    let own = "[TextureOverrideComponent0BC3]\nmatch_first_index = 0\nmatch_index_count = 100\nmatch_priority = 100\nmatch_format = BC3_UNORM\nfilter_index = 83.666751\n";
    assert_eq!(worn(own, "ps-t0 == 83.666751", "ps == 7.1"), bound(&[("ps-t3", "resourcediffuse")]));
}

#[test]
fn a_tie_holding_the_framework_s_shader_tag_takes_it_over_the_mod_s_own() {
    let source = "[Constants]
global persist $isolate = 0
[KeyIsolate]
key = VK_F1
type = cycle
$isolate = 0,1
[ShaderOverrideSupplemental]
hash = 021a95efb2428e47
filter_index = 1000
[TextureOverrideComponent0]
hash = 12345678
match_first_index = 0
match_index_count = 100
ps-t0 = ResourceNormal
ib = ResourceWhole
if ps == 7.1 && $isolate == 1
    ib = ResourceIsolated
endif
drawindexed = 100, 0, 0
[ResourceNormal]
[ResourceWhole]
[ResourceIsolated]
";
    let found = run_under(&TAGGED, &[source]).remove(0);
    let ib = |held: &str| vec![(String::from("ib"), String::from(held)), (String::from("ps-t0"), String::from("resourcenormal"))];
    let isolated = Condition::term("isolate", Compare::Eq, 1);
    let worn = runs_in(&found, source, "TextureOverrideComponent0", "drawindexed = 100, 0, 0");
    assert_eq!(worn, [(isolated.clone(), ib("resourceisolated")), (isolated.not(), ib("resourcewhole"))]);
}
