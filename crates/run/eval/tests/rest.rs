// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_eval::fixture::LOADER;
use xxmi_eval::{Inputs, Program, Scene, FRAMES};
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
        let source = format!("[Constants]\nglobal $n = 0\nglobal $turn = 0\nglobal $met = 0\n[Present]\n$n = {count}\n$turn = 1 - $turn\nif $n == {met}\n$met = 1\nendif\n[TextureOverrideA]\nhash = aaaaaaaa\nif $met == 1\ndrawindexed = 3, 0, 0\nendif\n[KeyA]\nkey = 1\ntype = cycle\n$hat = 0,1\ncondition = $n == {FRAMES}, $n == -{FRAMES}\n");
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
