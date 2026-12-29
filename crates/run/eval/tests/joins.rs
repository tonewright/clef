// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::fixture::LOADER;
use xxmi_eval::Conditions;
use xxmi_program::Program;
use xxmi_host::Scene;
use xxmi_kinds::{inputs, kinds};
use xxmi_logic::{Compare, Condition};

use super::conditions::{line_of, run};

const DRAWS: usize = 11;

fn largest_of_two_sliders_under_each_switch(after: &str) -> String {
    let mut ini = String::from("[Constants]\n");
    (0..=DRAWS).for_each(|at| ini += &format!("global persist $a{at:02} = 0\n"));
    (0..DRAWS).for_each(|at| ini += &format!("global persist $s{at:02} = 0\n"));
    ini += "global $m = 0\n";
    (0..=DRAWS).for_each(|at| ini += &format!("[KeyA{at:02}]\nkey = VK_F1\ntype = cycle\n$a{at:02} = 0,1,2\n"));
    (0..DRAWS).for_each(|at| ini += &format!("[KeyS{at:02}]\nkey = VK_F2\ntype = cycle\n$s{at:02} = 0,1\n"));
    ini += "[Present]\n";
    for at in 0..DRAWS {
        let next = at + 1;
        ini += &format!("if $s{at:02} == 1\n$m = 0\nif $a{at:02} > $m\n$m = $a{at:02}\nendif\nif $a{next:02} > $m\n$m = $a{next:02}\nendif\nx174 = 1 - $m\nx174 = 0\nendif\n");
    }
    ini + after
}

#[test]
fn a_value_no_line_reads_again_is_not_joined_where_its_switches_meet() {
    assert_eq!(run(&[&largest_of_two_sliders_under_each_switch("")])[0].given_up(), [""; 0]);
}

#[test]
fn a_value_read_again_that_grows_past_the_budget_is_given_up() {
    let read = largest_of_two_sliders_under_each_switch("if $m > 1\n$out = 1\nendif\n");
    assert_eq!(run(&[&read])[0].given_up(), ["$m"]);
}

#[test]
fn a_sum_past_the_budget_is_given_up_as_it_is_built_in_every_variable_set_from_it() {
    let keys = 0..18;
    let mut ini = String::from("[Constants]\nglobal $m = 0\nglobal $n = 0\n");
    keys.clone().for_each(|at| ini += &format!("global persist $a{at:02} = 0\n"));
    keys.clone().for_each(|at| ini += &format!("[KeyA{at:02}]\nkey = VK_F1\ntype = cycle\n$a{at:02} = 0,1\n"));
    let sum: Vec<String> = keys.map(|at| format!("$a{at:02} * {}", 1 << at)).collect();
    let sum = sum.join(" + ");
    ini += &format!("[Present]\n$m = {sum} > 3\n$n = {sum} > 5\nif $m == 1 && $n == 1\nx174 = 1\nendif\n");
    assert_eq!(run(&[&ini])[0].given_up(), ["$m", "$n"]);
}

const SWITCH: &str = "namespace = Mask\n[Constants]\nglobal persist $s = 0\nglobal $m = 0\n[KeyS]\nkey = VK_F1\ntype = cycle\n$s = 0,1\n";
const SET: &str = "$m = 0\nif $s == 1\n$m = 1\nendif\n";
const DRAW: &str = "drawindexed = 3, 0, 0";

fn drawn(sources: &[&str], ini: usize, text: &str) -> Condition {
    run(sources)[ini].line(line_of(sources[ini], text))
}

fn beside(inis: &[(&str, &str)]) -> Vec<Conditions> {
    let programs = Program::read_beside(&[], inis);
    let inputs = inputs(&kinds(&LOADER, &programs.iter().collect::<Vec<_>>()), &Scene::at_rest(&LOADER));
    xxmi_eval::load_set::read(&LOADER, &programs, &inputs, &Default::default()).found
}

#[test]
fn a_scratch_value_a_line_still_to_come_reads_is_joined() {
    let switched = Condition::term(r"\mask\s", Compare::Eq, 1);
    let post = format!("{SWITCH}[TextureOverrideBody]\nhash = 01234567\n{SET}if $m == 1\npost {DRAW}\nendif\n");
    assert_eq!(drawn(&[&post], 0, &format!("post {DRAW}")), switched);
    let caller = format!("{SWITCH}[TextureOverrideBody]\nhash = 01234567\nrun = CommandListSet\nif $m == 1\n{DRAW}\nendif\n[CommandListSet]\n{SET}");
    assert_eq!(drawn(&[&caller], 0, DRAW), switched);
    let theirs = format!("{SWITCH}[CommandListSet]\n{SET}");
    let mine = format!("[Constants]\nglobal $q = 0\n[TextureOverrideBody]\nhash = 01234567\nrun = CommandList\\Mask\\Set\nif $\\Mask\\m == 1\n{DRAW}\nendif\n");
    assert_eq!(beside(&[("mine.ini", &mine), ("theirs.ini", &theirs)])[0].line(line_of(&mine, DRAW)), switched);
    let shows = format!("{}[CommandListSet]\n{SET}[CommandListUse]\n$shown = 0\nif $m == 1\n$shown = 1\nendif\n", SWITCH.replace("global $m = 0\n", "global $m = 0\nglobal $shown = 0\n"));
    let used = format!("[Constants]\nglobal $q = 0\n[CommandListClear]\n$\\Mask\\m = 5\n[TextureOverrideBody]\nhash = 01234567\nrun = CommandList\\Mask\\Set\nrun = CommandList\\Mask\\Use\nif $\\Mask\\shown == 1\n{DRAW}\nendif\n");
    assert_eq!(beside(&[("mine.ini", &used), ("theirs.ini", &shows)])[0].line(line_of(&used, DRAW)), switched);
}

#[test]
fn successive_joins_pair_the_last_writes_by_cell_and_keep_the_unwritten_side() {
    let source = format!("{SWITCH}[TextureOverrideBody]
hash = 12345678
match_first_index = 0
local $n = 0
local $left = 0
local $right = 0
$m = 0
if $s == 1
    $m = 8
    $left = 1
    $n = 2
    $m = 3
else
    $n = 4
    $right = 1
    $m = 5
endif
if $s == 1
    $right = 6
else
    $left = 7
endif
if $m == 3 && $n == 2 && $left == 1 && $right == 6
    drawindexed = 3, 0, 0
endif
if $m == 5 && $n == 4 && $left == 7 && $right == 1
    drawindexed = 3, 3, 0
endif
");
    let found = run(&[&source]);
    let at = |line| found[0].line(line_of(&source, line));
    assert_eq!(at(DRAW), Condition::term(r"\mask\s", Compare::Eq, 1));
    assert_eq!(at("drawindexed = 3, 3, 0"), Condition::term(r"\mask\s", Compare::Ne, 1));
}

#[test]
fn a_repeated_fractional_test_restores_each_side_and_skips_an_overwritten_cell() {
    let source = format!("{}[TextureOverrideBody]
hash = 12345678
match_first_index = 0
local $n = 0
local $other = 0
if $s != 0
    $m = 1
    $other = 2
    $n = 3
else
    $n = 4
    $other = 5
    $m = 6
endif
$other = 7
if $s == 0
    $n = $n + 1
else
    $m = $m + 1
endif
if $s != 0
    if $m != 2 || $n != 3 || $other != 7
        drawindexed = 3, 0, 0
    endif
else
    if $m != 6 || $n != 5 || $other != 7
        drawindexed = 3, 3, 0
    endif
endif
", SWITCH.replace("$s = 0,1", "$s = 0,0.5"));
    let found = run(&[&source]);
    for line in [DRAW, "drawindexed = 3, 3, 0"] {
        assert_eq!(found[0].line(line_of(&source, line)), Condition::never());
    }
}
