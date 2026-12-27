// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::fixture::LOADER;
use xxmi_program::FRAMES;
use xxmi_given::Inputs;
use xxmi_program::Program;
use xxmi_host::Scene;
use xxmi_kinds::{inputs, kinds};

use super::conditions::line_of;

const DRAW: &str = "drawindexed = 3, 0, 0";

#[test]
fn a_value_one_ini_writes_into_anothers_namespace_is_what_a_third_reads_at_rest() {
    let declares = "namespace = n\n[Constants]\nglobal $x = 0\n";
    let writes = "[Present]\n$\\n\\x = 1\n";
    let reads = "[TextureOverrideComponent0]\nhash = aaaaaaaa\nmatch_first_index = 0\nmatch_index_count = 3\nif $\\n\\x == 1\ndrawindexed = 3, 0, 0\nendif\n";
    let programs = Program::read_beside(&[], &[("declares.ini", declares), ("writes.ini", writes), ("reads.ini", reads)]);
    let inputs = inputs(&kinds(&LOADER, &programs.iter().collect::<Vec<_>>()), &Scene::at_rest(&LOADER));
    let found = xxmi_eval::load_set::read(&LOADER, &programs, &inputs, &Default::default()).found;
    assert!(found[2].line(line_of(reads, DRAW)).is_always());
}

#[test]
fn a_counter_that_never_rests_stands_where_every_frame_leaves_it_having_met_every_number_on_its_way() {
    let read = |count: &str, met: i32| {
        let source = format!("[Constants]\nglobal $n = 0\nglobal $turn = 0\nglobal $met = 0\n[Present]\n$n = {count}\n$turn = 1 - $turn\nif $n == {met}\n$met = 1\nendif\n[TextureOverrideA]\nhash = aaaaaaaa\nif $met == 1\ndrawindexed = 3, 0, 0\nendif\n[KeyA]\nkey = 1\ntype = cycle\n$hat = 0,1\ncondition = $n > 5, $n < -5\n");
        let programs = Program::read_beside(&[], &[("a.ini", &source)]);
        let found = xxmi_eval::load_set::read(&LOADER, &programs, &Inputs::default(), &Default::default()).found.remove(0);
        let stands: Vec<bool> = found.pressed("keya").iter().map(|position| position.guard.is_always()).collect();
        (!found.line(line_of(&source, DRAW)).is_never(), stands)
    };
    for (count, sign) in [("$n + 1", 1), ("$n - 1", -1)] {
        for met in [1, 2, 9, 20, FRAMES as i32 - 1] {
            assert_eq!(read(count, sign * met), (true, vec![sign > 0, sign < 0]), "{count} meets {met}");
        }
        assert!(!read(count, -sign * 9).0, "{count} never turns back");
    }
}

#[test]
fn what_goes_round_beside_a_value_that_moves_on_stands_in_every_frame_of_its_round_and_reaches_the_other_inis() {
    let reads = "[TextureOverrideB]\nhash = bbbbbbbb\nif $\\a\\done == 1\ndrawindexed = 3, 0, 0\nendif\n";
    for (moves, named) in [("$n = $n + 1", vec![]), ("$n = $n + 0.001 * ($n < 1)", vec!["$\\a\\n"])] {
        let a = format!("namespace = a\n[Constants]\nglobal $n = 0\nglobal $turn = 0\nglobal $done = 0\n[Present]\n{moves}\n$turn = 1 - $turn\n$done = 1\n[TextureOverrideA]\nhash = aaaaaaaa\nif $turn == 0\ndrawindexed = 3, 0, 0\nelse\ndrawindexed = 6, 0, 0\nendif\nif $n > 0.5\ndrawindexed = 9, 0, 0\nendif\n");
        let programs = Program::read_beside(&[], &[("a.ini", &a), ("b.ini", reads)]);
        let found = xxmi_eval::load_set::read(&LOADER, &programs, &Inputs::default(), &Default::default()).found;
        for count in [3, 6, 9] {
            assert!(!found[0].line(line_of(&a, &format!("drawindexed = {count}, 0, 0"))).is_never(), "{moves}: {count}");
        }
        assert!(found[1].line(line_of(reads, DRAW)).is_always(), "{moves}");
        assert_eq!(found[0].given_up(), named, "{moves}");
    }
}

#[test]
fn a_variable_a_frame_sets_beside_one_that_turns_is_not_taken_for_a_counter() {
    let a = "namespace = a\n[Constants]\nglobal $n = 0\nglobal $t = 0\n[Present]\n$t = 1 - $t\nif $t == 0\n$n = 50\nendif\n";
    let b = "[TextureOverrideA]\nhash = aaaaaaaa\nif $\\a\\n == 50\ndrawindexed = 3, 0, 0\nendif\n";
    let programs = Program::read_beside(&[], &[("a.ini", a), ("b.ini", b)]);
    let found = xxmi_eval::load_set::read(&LOADER, &programs, &Inputs::default(), &Default::default()).found;
    assert!(found[1].line(line_of(b, DRAW)).is_always());
    let own = "[Constants]\nglobal $t = 0\nglobal $f = 0\n[Present]\n$t = 1 - $t\n$f = 5\n[TextureOverrideA]\nhash = aaaaaaaa\nif $t == 1\ndrawindexed = 3, 0, 0\nendif\n";
    let programs = Program::read_beside(&[], &[("a.ini", own)]);
    let found = xxmi_eval::load_set::read(&LOADER, &programs, &Inputs::default(), &Default::default()).found.remove(0);
    assert_eq!(found.runs(found.entry("textureoverridea"), line_of(own, DRAW)).len(), 1, "the frame it draws in is one it rests in");
}

#[test]
fn a_round_beside_what_moves_on_is_told_in_every_frame_of_it_to_an_ini_read_with_another_that_has_a_present_of_its_own() {
    let a = "namespace = a\n[Constants]\nglobal $n = 0\nglobal $t = 0\nglobal $x = 0\n[Present]\n$n = $n * 1.5 + 1\n$t = $t + 1\nif $t == 3\n$t = 0\nendif\nif $t == 1\n$x = 5\nelse\n$x = 0\nendif\nrun = CommandList\\b\\Go\n";
    let b = "namespace = b\n[Constants]\nglobal $y = 0\n[Present]\n$y = 1\n[CommandListGo]\n$y = 2\n";
    let c = "[TextureOverrideA]\nhash = aaaaaaaa\nif $\\a\\x == 5\ndrawindexed = 3, 0, 0\nendif\n";
    let programs = Program::read_beside(&[], &[("a.ini", a), ("b.ini", b), ("c.ini", c)]);
    let found = xxmi_eval::load_set::read(&LOADER, &programs, &Inputs::default(), &Default::default()).found;
    assert!(!found[2].line(line_of(c, DRAW)).is_never());
}

#[test]
fn a_key_whose_condition_holds_in_one_frame_of_a_round_may_be_pressed() {
    for (turns, on) in [("$t = 1 - $t", 0), ("$t = 1 - $t", 1), ("$t = 1 - $t\n$n = $n * 1.5 + 1", 0), ("$t = 1 - $t\n$n = $n * 1.5 + 1", 1)] {
        let ini = format!("[Constants]\nglobal $t = 0\nglobal $n = 0\nglobal $hat = 0\n[Present]\n{turns}\n[KeyA]\nkey = 1\ncondition = $t == {on}\n$hat = 1\n");
        let programs = Program::read_beside(&[], &[("a.ini", &ini)]);
        let found = xxmi_eval::load_set::read(&LOADER, &programs, &Inputs::default(), &Default::default()).found.remove(0);
        assert!(!found.pressed("keya")[0].guard.is_never(), "{turns}: {on}");
    }
}
