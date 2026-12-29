// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::fixture::LOADER;
use xxmi_eval::Binding;
use xxmi_program::Program;
use xxmi_host::Scene;
use xxmi_kinds::{inputs, kinds};
use xxmi_logic::{Compare, Condition};

use crate::conditions::{line_of, run};
use crate::runs::runs;

const BODY: &str = "TextureOverrideBody";

fn drawn(lines: &str, filters: &str) -> String {
    format!(
        "[Constants]\nglobal persist $hat = 0\n\n[KeyHat]\ntype = cycle\nkey = 1\n$hat = 0,1\n\n[TextureOverrideBody]\nhash = 12345678\nmatch_first_index = 0\nmatch_index_count = 100\n{lines}\n\n{filters}\n[FilterHair]\nmatch_dhash = 8cb4796369a42c84\n[FilterAny]\n[ResourceFallback]\n[ResourceHair]\n[ResourceOther]\n"
    )
}

fn bound(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs.iter().map(|(slot, held)| (slot.to_string(), held.to_string())).collect()
}

fn at(source: &str, text: &str) -> Vec<(String, String)> {
    let mut ways = runs(source, BODY, text);
    assert_eq!(ways.len(), 1, "{ways:?}");
    ways.remove(0).1
}

#[test]
fn a_draw_wears_the_latest_resource_each_filter_binds_nothing_after_a_null_and_none_after_a_restore() {
    let lines = "ps-t[FilterHair] = ref ResourceOther\nps-t[FilterHair] = ref ResourceHair\ndrawindexed = 100, 0, 0\nps-t[FilterHair] = ref ResourceOther\ndrawindexed = 100, 100, 0\n\
        ps-t[FilterHair] = null\ndrawindexed = 100, 200, 0\nrun = RestoreInitialTextures\ndrawindexed = 100, 300, 0";
    let source = drawn(lines, "");
    assert_eq!(at(&source, "drawindexed = 100, 0, 0"), bound(&[("ps-t[filterhair]", "resourcehair")]));
    assert_eq!(at(&source, "drawindexed = 100, 100, 0"), bound(&[("ps-t[filterhair]", "resourceother")]));
    assert_eq!(at(&source, "drawindexed = 100, 200, 0"), bound(&[("ps-t[filterhair]", "null")]));
    assert_eq!(at(&source, "drawindexed = 100, 300, 0"), bound(&[]));
}

#[test]
fn a_restore_binds_again_what_the_snapshot_saved_taken_before_the_first_picture_bind_where_no_line_takes_it() {
    let lines = "ps-t0 = ResourceFallback\nps-t[FilterHair] = ref ResourceHair\nrun = RestoreInitialTextures\ndrawindexed = 100, 0, 0";
    let restored = |head: &str| at(&drawn(&format!("{head}{lines}"), ""), "drawindexed = 100, 0, 0");
    assert_eq!(restored(""), bound(&[("ps-t0", "resourcefallback")]));
    assert_eq!(restored("run = SnapshotInitialTextures\n"), bound(&[("ps-t0", "game")]));
    assert_eq!(restored("run = SnapshotInitialTextures\nps-t0 = ResourceOther\nrun = SnapshotInitialTextures\n"), bound(&[("ps-t0", "game")]));
    let earlier = "[TextureOverrideHead]\nhash = 87654321\nmatch_first_index = 0\nps-t0 = ResourceOther\nrun = SnapshotInitialTextures\n[TextureOverrideBody]";
    let source = drawn(lines, "").replacen("[TextureOverrideBody]", earlier, 1);
    assert_eq!(at(&source, "drawindexed = 100, 0, 0"), bound(&[("ps-t0", "resourcefallback")]));
}

#[test]
fn a_filter_binds_as_the_filter_it_stands_for_until_it_stands_for_itself_again() {
    let lines = "FilterAny = ref FilterHair\nps-t[FilterAny] = ref ResourceHair\ndrawindexed = 100, 0, 0\nFilterAny = null\nrun = RestoreInitialTextures\nps-t[FilterAny] = ref ResourceOther\ndrawindexed = 100, 100, 0";
    let source = drawn(lines, "");
    assert_eq!(at(&source, "drawindexed = 100, 0, 0"), bound(&[("ps-t[filterhair]", "resourcehair")]));
    assert_eq!(at(&source, "drawindexed = 100, 100, 0"), bound(&[("ps-t[filterany]", "resourceother")]));
}

#[test]
fn a_picture_bind_under_a_condition_is_worn_where_the_condition_holds() {
    let source = drawn("if $hat == 1\n    ps-t[FilterHair] = ref ResourceHair\nendif\ndrawindexed = 100, 0, 0", "");
    let ways = runs(&source, BODY, "drawindexed = 100, 0, 0");
    let hat = |compare| Condition::term("hat", compare, 1);
    assert_eq!(ways, [(hat(Compare::Ne), bound(&[("ps-t[filterhair]", "game")])), (hat(Compare::Eq), bound(&[("ps-t[filterhair]", "resourcehair")]))]);
}

#[test]
fn a_run_reads_a_filters_atoms_as_its_program_answers_them() {
    let source = drawn("if @FilterHair != 0\n    drawindexed = 100, 0, 0\nendif", "");
    assert_eq!(run(&[&source])[0].at(BODY, line_of(&source, "drawindexed = 100, 0, 0")), Condition::always());
}

#[test]
fn a_draw_wears_the_picture_another_mods_list_binds_for_it() {
    let mine = "namespace = Mine\n[Constants]\nglobal $x = 0\n[TextureOverrideBody]\nhash = 12345678\nmatch_first_index = 0\nResourceKept = ref ResourceMine\nrun = CommandList\\Theirs\\Bind\ndrawindexed = 100, 0, 0\n[ResourceKept]\n[ResourceMine]\n";
    let theirs = "namespace = Theirs\n[CommandListBind]\nResourceSpare = ref ResourceHair\nps-t[FilterHair] = ref ResourceHair\n[FilterHair]\nmatch_dhash = 8cb4796369a42c84\n[ResourceHair]\n[ResourceSpare]\n";
    let programs = Program::read_beside(&[], &[("mine.ini", mine), ("theirs.ini", theirs)]);
    let inputs = inputs(&kinds(&LOADER, &programs.iter().collect::<Vec<_>>()), &Scene::at_rest(&LOADER));
    let found = xxmi_eval::load_set::read(&LOADER, &programs, &inputs, &Default::default()).found.remove(0);
    let runs = found.runs(found.entry(BODY), line_of(mine, "drawindexed = 100, 0, 0"));
    let worn: Vec<Vec<(Option<&str>, &Binding)>> = runs.iter().map(|run| run.bound.iter().map(|(slot, held)| (found.named(*slot), held)).collect()).collect();
    assert_eq!(worn, [vec![(Some("ps-t[filter\\theirs\\hair]"), &Binding::Resource("resource\\theirs\\hair"))]]);
}

#[test]
fn each_binding_a_run_keeps_a_filters_first_bind_at_names_that_filter_and_no_other_names_one() {
    let source = drawn("ps-t0 = ResourceHair\nps-t[FilterAny] = ref ResourceOther\nps-t[FilterHair] = ref ResourceHair\ndrawindexed = 100, 0, 0", "");
    let found = &run(&[&source])[0];
    let pictures = found.sheet_pictures();
    let mut named: Vec<(&str, &str)> = pictures.iter().enumerate().filter_map(|(slot, filter)| Some((found.named(slot as u32)?, filter.as_ref()?.section.as_str()))).collect();
    named.sort();
    assert_eq!(named, [("ps-t[filterany]", "filterany"), ("ps-t[filterhair]", "filterhair")]);
}

const TESTED: &str = "if $hat == 1 && ps-t7->format == 99 && ps-t7->HammingDistance(FilterHair) == 0\n    ResourceFallback = ref ps-t7\n    ps-t7 = ref ResourceHair\n    $swapped = 1\nendif\n\
    drawindexed = 100, 0, 0\nif $swapped == 1\n    ps-t7 = ref ResourceFallback\n    $swapped = 0\nendif\ndrawindexed = 100, 100, 0";

fn pictured(source: &str, text: &str) -> Vec<(Condition, Option<String>)> {
    let held = |bound: Vec<(String, String)>| bound.into_iter().find(|(slot, _)| slot == "ps-t[filterhair]").map(|(_, held)| held);
    runs(source, BODY, text).into_iter().map(|(when, bound)| (when, held(bound))).collect()
}

fn worn(source: &str, text: &str, hat: i32) -> Vec<String> {
    let given = std::collections::BTreeMap::from([(String::from("hat"), hat)]);
    let held = pictured(source, text).into_iter().filter(|(when, _)| when.holds(&given)).filter_map(|(_, held)| held).filter(|held| held != "game");
    held.collect()
}

#[test]
fn a_register_bound_under_a_test_of_its_picture_binds_that_picture_until_the_register_is_given_back() {
    let source = drawn(TESTED, "");
    let first = "drawindexed = 100, 0, 0";
    assert_eq!((worn(&source, first, 1), worn(&source, first, 0)), (vec![String::from("resourcehair")], Vec::new()));
    assert!(worn(&source, "drawindexed = 100, 100, 0", 1).is_empty());
    let bound = "ResourceFallback = ref ps-t7\nps-t7 = ref ResourceHair\n$swapped = 1\n";
    let back = "ps-t7 = ref ResourceFallback\n";
    for (swap, hair) in [
        (format!("if ps-t7->HammingDistance(FilterHair) == 0\n{bound}elif $swapped == 1\n{back}endif\n"), [1, 0].as_slice()),
        (format!("if ps-t7->HammingDistance(FilterHair) == 0\nif $hat == 1\n{bound}else\n{back}endif\nendif\n"), &[1]),
        (format!("if ps-t7->HammingDistance(FilterHair) == 0\n{bound}endif\nif $hat == 0\n{back}endif\n"), &[1]),
        (format!("if ps-t7->HammingDistance(FilterHair) == 0\n{bound}endif\nif $hat == 0 && $swapped == 1\n{back}endif\n"), &[1]),
    ] {
        let source = drawn(&format!("{swap}{first}"), "");
        let wearing: Vec<i32> = [1, 0].into_iter().filter(|hat| worn(&source, first, *hat) == ["resourcehair"]).collect();
        assert_eq!(wearing, hair, "{swap}");
    }
}

#[test]
fn a_tested_picture_is_bound_only_where_no_arm_before_its_test_holds() {
    let first = "drawindexed = 100, 0, 0";
    for (one, worn_by_it) in [("$hat == 1", None), ("$hat == 1 && ps-t7->HammingDistance(FilterHair) == 0", Some(String::from("resourceother")))] {
        let source = drawn(&format!("if {one}\n    ps-t7 = ref ResourceOther\nelif ps-t7->HammingDistance(FilterHair) <= 4\n    ps-t7 = ref ResourceHair\nendif\n{first}"), "");
        assert_eq!((worn(&source, first, 1), worn(&source, first, 0)), (Vec::from_iter(worn_by_it), vec![String::from("resourcehair")]), "{one}");
    }
}

#[test]
fn a_register_bound_under_one_test_of_several_or_where_its_picture_is_another_or_to_what_the_arm_itself_binds_binds_no_picture() {
    for test in ["$hat == 1 || ps-t7->HammingDistance(FilterHair) == 0", "ps-t7->HammingDistance(FilterHair) > 4", "ps-t6->HammingDistance(FilterHair) == 0", "ps-t7->HammingDistance(FilterHair) <= 64", "ps-t7->HammingDistance(FilterHair) == 5"] {
        let source = drawn(&format!("if {test}\n    ps-t7 = ref ResourceHair\nendif\ndrawindexed = 100, 0, 0"), "");
        assert!(worn(&source, "drawindexed = 100, 0, 0", 1).is_empty(), "{test}");
    }
    let held = drawn("if ps-t7->HammingDistance(FilterHair) == 0\n    ResourceUse = ref ResourceHair\n    ps-t7 = ref ResourceUse\nendif\ndrawindexed = 100, 0, 0", "");
    assert!(worn(&held, "drawindexed = 100, 0, 0", 1).is_empty());
}

#[test]
fn a_filter_keeps_only_the_texture_both_paths_agree_on() {
    for (slot, bind) in [("ps-t[FilterHair]", ""), ("ResourceFallback", "ps-t[FilterHair] = ref ResourceFallback\n"), ("ResourceFirst", "ResourceFallback = ref ResourceFirst\nps-t[FilterHair] = ref ResourceFallback\n")] {
        for (before, other, expected) in [("", "Other", "unknown"), ("ResourceHair", "Other", "unknown"), ("", "Hair", "resourcehair")] {
            let first = if before.is_empty() { String::new() } else { format!("{slot} = ref {before}\n") };
            let source = drawn(&format!("{first}if ps-t3->format == 99\n    {slot} = ref ResourceHair\nelse\n    {slot} = ref Resource{other}\nendif\n{bind}drawindexed = 100, 0, 0"), "[ResourceFirst]");
            assert_eq!(at(&source, "drawindexed = 100, 0, 0"), bound(&[("ps-t[filterhair]", expected)]), "{source}");
        }
    }
}
