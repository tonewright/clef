// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_framework_table::fixture::LOADER;
use xxmi_eval::conditions;
use xxmi_program::Program;
use xxmi_facts::Seen;
use xxmi_host::Scene;
use xxmi_kinds::{inputs, kinds};
use xxmi_logic::Condition;

use crate::conditions::line_of;

const LOOK: &str = "@look";
const OTHER: f64 = 7.0;
const USUAL_PICTURE: u64 = 0x31a8_56ca_3899_99f2;
const OTHER_PICTURE: u64 = 0x31a8_5eca_3899_99f2;

fn banked(test: &str) -> String {
    format!(
        "[Constants]\nglobal persist $first = 0\nglobal persist $second = 0\nglobal $bank = 1\nglobal $wear = 0\n\n\
         [KeyFirst]\ntype = cycle\nkey = 1\n$first = 0,1\n\n[KeySecond]\ntype = cycle\nkey = 2\n$second = 0,1\n\n\
         [FilterOther]\nmatch_dhash = 31a85eca389999f2\n\n\
         [TextureOverrideBody]\nhash = 12345678\nmatch_first_index = 0\nmatch_index_count = 100\n$bank = 1\n\
         if {test}\n    $bank = 2\nendif\nrun = CommandListChoose\nif $wear == 1\n    drawindexed = 100, 0, 0\nendif\n\n\
         [CommandListChoose]\nif $bank == 2\n    $wear = $second\nelse\n    $wear = $first\nendif\n"
    )
}

fn seen(register: u32) -> Seen {
    Seen::default().looked(LOOK, [0.0, OTHER]).pictured(0, 100, register, [vec![USUAL_PICTURE, USUAL_PICTURE ^ 0x200], vec![OTHER_PICTURE]])
}

fn drawn(source: &str, seen: Seen) -> Condition {
    let program = Program::read(source).seeing(seen);
    let inputs = inputs(&kinds(&LOADER, &[&program]), &Scene::at_rest(&LOADER));
    conditions(&program, &Scene::drawing(&LOADER, &program), &inputs).at("TextureOverrideBody", line_of(source, "drawindexed = 100, 0, 0"))
}

fn obeyed(when: &Condition) -> Vec<&'static str> {
    let at = |look: f64, first: i32, second: i32| when.holds(&BTreeMap::from([(LOOK.to_string(), look as i32), ("first".to_string(), first), ("second".to_string(), second)]));
    [0.0, OTHER].iter().map(|&look| match (at(look, 1, 0), at(look, 0, 1), at(look, 0, 0)) {
        (true, false, false) => "first",
        (false, true, false) => "second",
        _ => "neither",
    }).collect()
}

#[test]
fn a_bank_a_picture_test_chooses_reads_each_switch_in_the_look_whose_texture_the_filter_matches() {
    let source = banked("ps-t1->HammingDistance(FilterOther) == 0");
    assert_eq!(obeyed(&drawn(&source, seen(1))), ["first", "second"]);
}

#[test]
fn a_test_reads_the_nearest_tier_of_each_look() {
    let source = banked("ps-t1->HammingDistance(FilterOther) <= 1");
    assert_eq!(obeyed(&drawn(&source, seen(1))), ["second", "second"]);
}

#[test]
fn a_register_no_look_pictures_leaves_the_test_unknown() {
    let source = banked("ps-t1->HammingDistance(FilterOther) == 0");
    let unknown = drawn(&source, seen(2));
    assert!(!unknown.variables().contains(&LOOK), "{unknown:?}");
}

fn bound(format: u32, width: u32, height: u32) -> Option<xxmi_facts::Bound> {
    Some(xxmi_facts::Bound::Is { format: Some(format), width, height })
}

fn shaped(usual: Option<xxmi_facts::Bound>, other: Option<xxmi_facts::Bound>) -> Seen {
    framed(&[(7, 77)], usual, other)
}

fn framed(slots: &[(u32, u32)], usual: Option<xxmi_facts::Bound>, other: Option<xxmi_facts::Bound>) -> Seen {
    Seen::default().bound(0, 100, slots.iter().copied()).looked(LOOK, [0.0, OTHER]).looks_bind(0, 100, 7, [usual, other])
}

#[test]
fn a_format_a_form_binds_apart_reads_each_look() {
    let source = banked("ps-t7->format == 99");
    assert_eq!(obeyed(&drawn(&source, shaped(bound(77, 512, 32), bound(99, 128, 128)))), ["first", "second"]);
}

#[test]
fn a_look_that_may_bind_any_texture_leaves_a_format_test_to_the_usual_look() {
    let any = drawn(&banked("ps-t7->format == 99"), shaped(None, Some(xxmi_facts::Bound::Any)));
    let known = drawn(&banked("ps-t7->format == 99"), shaped(None, None));
    assert_eq!((obeyed(&any)[0], any.variables().contains(&LOOK), known.variables().contains(&LOOK)), ("first", true, false));
}

#[test]
fn a_format_every_look_binds_reads_with_no_look() {
    let same = drawn(&banked("ps-t7->format == 99"), shaped(bound(77, 512, 32), bound(77, 128, 128)));
    assert_eq!((obeyed(&same), same.variables().contains(&LOOK)), (vec!["first", "first"], false));
}

#[test]
fn the_usual_look_reads_the_format_the_game_binds_where_its_files_name_none() {
    let unnamed = Some(xxmi_facts::Bound::Is { format: None, width: 512, height: 32 });
    assert_eq!(obeyed(&drawn(&banked("ps-t7->format == 77"), shaped(unnamed, bound(99, 128, 128)))), ["second", "first"]);
}

#[test]
fn a_register_after_one_holding_the_frames_leaves_a_size_test_unknown() {
    let shifted = drawn(&banked("ps-t7->width > ps-t7->height"), framed(&[(3, 0), (7, 77)], bound(77, 512, 32), bound(99, 128, 128)));
    assert!(!shifted.variables().contains(&LOOK), "{shifted:?}");
}

#[test]
fn a_size_test_reads_each_looks_largest_level() {
    let source = banked("ps-t7->width > ps-t7->height");
    assert_eq!(obeyed(&drawn(&source, shaped(bound(77, 512, 32), bound(99, 128, 128)))), ["second", "first"]);
}

const LATCHED: &str =
    "[Constants]\nglobal persist $first = 0\nglobal persist $second = 0\nglobal $form = 1\nglobal $pending = 0\nglobal $usual_seen = 0\nglobal $other_seen = 0\nglobal $wear = 0\n\n\
     [KeyFirst]\ncondition = $form == 1\ntype = cycle\nkey = 1\n$first = 0,1\n\n[KeySecond]\ncondition = $form == 2\ntype = cycle\nkey = 1\n$second = 0,1\n\n\
     [Present]\nrun = CommandListUpdate\nif $form == 2\n    $wear = $second\nelse\n    $wear = $first\nendif\npost $usual_seen = 0\npost $other_seen = 0\n\n\
     [CommandListUpdate]\nlocal $observed = 0\nif $usual_seen && !$other_seen\n    $observed = 1\nelif $other_seen && !$usual_seen\n    $observed = 2\nendif\n\
     if $observed != 0 && $observed == $pending\n    $form = $observed\nendif\n$pending = $observed\n\n\
     [TextureOverrideBody]\nhash = 12345678\nmatch_first_index = 0\nmatch_index_count = 100\n\
     if ps-t7->format == 77\n    $usual_seen = 1\nelif ps-t7->format == 99\n    $other_seen = 1\nendif\nif $wear == 1\n    drawindexed = 100, 0, 0\nendif\n";

#[test]
fn a_form_told_two_frames_running_by_flags_the_frame_clears_reads_each_look() {
    assert_eq!(obeyed(&drawn(LATCHED, shaped(None, bound(99, 512, 512)))), ["first", "second"]);
}

#[test]
fn a_figure_that_is_none_of_the_looks_reads_as_the_usual_one() {
    let when = drawn(&banked("ps-t7->format == 99"), shaped(bound(77, 512, 32), bound(99, 128, 128)));
    let at = |first: i32, second: i32| when.holds(&BTreeMap::from([(LOOK.to_string(), 1), ("first".to_string(), first), ("second".to_string(), second)]));
    assert_eq!((at(1, 0), at(0, 1)), (true, false));
}
