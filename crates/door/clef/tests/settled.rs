// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use clef::{Draws, Ini, Mod, Question, Reply, Replying, Silent, Texture, Whole};
use xxmi_frameworks::WWMI;

const PART: &str = "[TextureOverrideComponent0]\nhash = aabbccdd\nmatch_first_index = 0\nmatch_index_count = 30\n";
const HAT: &str = "[Constants]\nglobal persist $hat = 0\nglobal $n = 0\n[KeyHat]\nkey = h\ntype = cycle\n$hat = 0,1\n";

fn drawn(inis: &[String], hat: &str, at: i32) -> (Vec<u32>, usize) {
    let named: Vec<(String, &String)> = inis.iter().enumerate().map(|(at, text)| (format!("Mods\\m{at}.ini"), text)).collect();
    let of = Mod::open(&WWMI, named.iter().map(|(path, text)| Ini::own(path, text)).collect()).unwrap();
    let paths: Vec<&str> = named.iter().map(|(path, _)| path.as_str()).collect();
    let read = of.ask(&Whole { inis: &paths }, &Silent).unwrap().said;
    let state = BTreeMap::from([(String::from(hat), at)]);
    let calls = read.draws.iter().flat_map(|one| &one.calls).filter(|call| call.condition.holds(&state)).map(|call| call.count).collect();
    (calls, read.draws.iter().map(|one| one.given_up.len()).sum())
}

#[test]
fn a_number_reset_before_it_is_added_to_in_one_frame_is_the_sum_it_comes_to() {
    for step in ["$n = $n + 1", "$n = 1 + $n", "$n = $n * 2 + 1"] {
        let ini = [format!("{HAT}{PART}$n = 0\nif $hat == 1\n{step}\nendif\nif $n == 0\ndrawindexed = 3, 0, 0\nelse\ndrawindexed = 6, 0, 0\nendif\n")];
        assert_eq!([drawn(&ini, "hat", 0), drawn(&ini, "hat", 1)], [(vec![3], 0), (vec![6], 0)], "{step}");
    }
}

#[test]
fn an_ini_reading_what_another_computes_from_a_switch_is_closed_to_the_states_the_switch_never_takes() {
    let computes = String::from("namespace = a\n[Constants]\nglobal persist $s = 1\nglobal $f = 0\n[KeyS]\nkey = s\ntype = cycle\n$s = 1,3\n[Present]\n$f = $s\n");
    let draws = format!("namespace = b\n{PART}if $\\a\\f == 1\ndrawindexed = 3, 0, 0\nelse if $\\a\\f == 3\ndrawindexed = 6, 0, 0\nelse\ndrawindexed = 9, 0, 0\nendif\n");
    let of = Mod::open(&WWMI, vec![Ini::own("Mods\\a.ini", &computes), Ini::own("Mods\\b.ini", &draws)]).unwrap();
    let read = of.ask(&Whole { inis: &["Mods\\a.ini", "Mods\\b.ini"] }, &Silent).unwrap().said;
    let counts: Vec<u32> = read.draws[1].calls.iter().filter(|call| !call.condition.is_never()).map(|call| call.count).collect();
    assert_eq!(counts, [3, 6]);
}

fn chain(inis: usize) -> Vec<String> {
    let link = |at: usize| match at {
        0 => String::from("namespace = m0\n[Constants]\nglobal $v = 0\nglobal persist $s = 0\n[KeyS]\nkey = s\ntype = cycle\n$s = 0,1\n[Present]\n$v = $s + 1\n"),
        _ => format!("namespace = m{at}\n[Constants]\nglobal $v = 0\n[Present]\n$v = $\\m{}\\v + 1\n", at - 1),
    };
    let last = format!("{PART}if $v == {inis}\ndrawindexed = 3, 0, 0\nelse\ndrawindexed = 6, 0, 0\nendif\n");
    (0..inis).map(link).enumerate().map(|(at, text)| if at + 1 == inis { text + &last } else { text }).collect()
}

#[test]
fn a_value_handed_through_a_chain_of_inis_arrives_and_past_the_rounds_is_named() {
    assert_eq!([drawn(&chain(9), "\\m0\\s", 0), drawn(&chain(9), "\\m0\\s", 1)], [(vec![3], 0), (vec![6], 0)]);
    let (calls, named) = drawn(&chain(24), "\\m0\\s", 0);
    assert_eq!((calls, named > 0), (vec![3, 6], true));
}

fn worn(lines: &str) -> Vec<(u32, Vec<Option<String>>)> {
    let ini = format!("[Constants]\nglobal $u = 0\n{PART}$u = vs-cb4\n{lines}[ResourceA]\nfilename = a.dds\n[ResourceB]\nfilename = b.dds\n");
    let of = Mod::open(&WWMI, vec![Ini::own("Mods\\a.ini", &ini)]).unwrap();
    let read = of.ask(&Draws { inis: &["Mods\\a.ini"] }, &Silent).unwrap().said;
    read[0].calls.iter().map(|call| (call.count, call.bound.iter().flatten().flat_map(|way| way.registers.iter().map(|(_, held)| held.clone())).collect())).collect()
}

#[test]
fn a_test_repeated_on_a_value_the_game_alone_tells_wears_on_each_side_what_the_first_bound_there() {
    let sheet = |name: &str| Some(String::from(name));
    let sides = worn("ps-t0 = ResourceA\nif $u == 3\nps-t0 = ResourceB\nendif\nif $u == 3\ndrawindexed = 3, 0, 0\nelse\ndrawindexed = 6, 0, 0\nendif\n");
    assert_eq!(sides, [(3, vec![sheet("resourceb")]), (6, vec![sheet("resourcea")])]);
    let after = worn("if $u == 3\nps-t0 = ResourceA\nendif\nif $u == 3\nps-t1 = ResourceB\nendif\ndrawindexed = 3, 0, 0\n");
    assert_eq!(after, [(3, vec![sheet("resourcea"), sheet("resourceb")])]);
    for (first, again) in [("$u != 3", "$u == 3"), ("$u == 3", "!($u == 3)"), ("!($u != 3)", "$u != 3")] {
        let turned = worn(&format!("ps-t0 = ResourceA\nif {first}\nps-t0 = ResourceB\nendif\nif {again}\ndrawindexed = 3, 0, 0\nendif\n"));
        assert_eq!(turned, [(3, vec![sheet("resourcea")])], "{first}, then {again}");
    }
    let nested = worn("ps-t0 = ResourceA\nif $u == 3\nps-t0 = ResourceB\nif $u != 3\nps-t0 = ResourceA\nendif\ndrawindexed = 3, 0, 0\nendif\n");
    assert_eq!(nested, [(3, vec![sheet("resourceb")])], "a test holds what it held within its own arm");
}

#[test]
fn an_object_drawn_dressed_on_one_side_of_the_game_s_state_and_bare_on_the_other_wears_the_sheet() {
    let read = worn("if $u == 3\nps-t0 = ResourceA\nendif\nif $u == 3\nps-t1 = ResourceB\ndrawindexed = 3, 0, 0\nelse\ndrawindexed = 3, 0, 0\nendif\n");
    assert_eq!(read, [(3, vec![Some(String::from("resourcea")), Some(String::from("resourceb"))])]);
}

#[test]
fn a_part_testing_more_tags_than_are_tried_together_is_answered() {
    let tags = "[TextureOverrideSmall]\nmatch_format = BC7_UNORM\nmatch_width = >10\nfilter_index = 5\n[TextureOverrideLarge]\nmatch_format = BC7_UNORM\nmatch_width = >1000\nfilter_index = 6\n";
    let tests: String = (0..12).map(|k| format!("if ps-t{k} == 5\nps-t{k} = ResourceA\nelse if ps-t{k} == 6\nps-t{k} = ResourceB\nendif\n")).collect();
    let ini = format!("{tags}{PART}{tests}drawindexed = 30, 0, 0\n[ResourceA]\nfilename = a.dds\n[ResourceB]\nfilename = b.dds\n");
    let world = Replying(|question: &Question| match question {
        Question::Texture { .. } => Reply::Texture(Texture { binds: true, shifted: false, format: Some(98) }),
        _ => Reply::Unknown,
    });
    let read = Mod::open(&WWMI, vec![Ini::own("Mods\\a.ini", &ini)]).unwrap().ask(&Draws { inis: &["Mods\\a.ini"] }, &world).unwrap().said;
    assert!(read[0].calls.iter().any(|call| call.count == 30 && call.condition.is_always()));
}

#[test]
fn a_switch_a_draw_or_a_key_tests_between_two_whole_numbers_is_named_and_a_slider_s_own_bounds_are_not() {
    let named = |steps: &str, lines: &str| {
        let ini = format!("[Constants]\nglobal persist $x = 0\nglobal $z = 0\n[KeyX]\nkey = X\ntype = cycle\n$x = {steps}\n[KeyZ]\nkey = Z\ntype = cycle\n$z = 0,1\n{lines}\n");
        drawn(&[ini], "x", 0).1
    };
    let branch = |steps: &str, at| {
        let ini = format!("[Constants]\nglobal persist $x = 0\n[KeyX]\nkey = X\ntype = cycle\n$x = {steps}\n{PART}if $x != 0\ndrawindexed = 3, 0, 0\nelse\ndrawindexed = 6, 3, 0\nendif\n");
        drawn(&[ini], "x", at)
    };
    assert_eq!(branch("0,0.5", 0), (vec![3, 6], 1));
    assert_eq!(branch("0,1", 0), (vec![6], 0));
    assert_eq!(branch("0,1", 1), (vec![3], 0));
    let draw = format!("{PART}if $x == 1.5\ndrawindexed = 30, 0, 0\nendif");
    assert_eq!([named("0.5,1.5", &draw), named("0.5,1.5", "condition = $x == 1.5"), named("0,1,2", &draw)], [1, 1, 0]);
    assert_eq!(named("0.5,1.5", "[Present]\nif $x < 0\n$x = 0\nendif"), 0);
}
