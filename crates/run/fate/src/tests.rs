// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{read_first, Fate, Fates, Keyed, Linked, Read};
use xxmi_program::Program;

struct Alone<'a>(&'a Program);

impl Linked for Alone<'_> {
    fn program(&self, _: usize) -> &Program {
        self.0
    }

    fn id(&self, _: usize, slot: usize) -> Option<usize> {
        Some(slot)
    }

    fn run(&self, q: usize, to: Option<usize>, _: usize) -> Option<(usize, usize)> {
        to.map(|to| (q, to))
    }
}

impl Keyed for Alone<'_> {
    fn key(&self, q: usize, key: (usize, &xxmi_program::Key), at: usize) -> Option<(usize, usize)> {
        xxmi_program::Reach::default().key(q, key, at)
    }
}

fn read_as(source: &str, read: Read) -> Vec<String> {
    let program = Program::read(source);
    let found = read_first(&Alone(&program), 1, program.index.names.len());
    let names = program.index.names.iter().zip(found).filter(|(_, found)| *found == read).map(|(name, _)| name.clone());
    names.collect()
}

fn read_first_of(source: &str) -> Vec<String> {
    read_as(source, Read::First)
}

#[test]
fn a_variable_is_read_first_unless_every_way_writes_it_before() {
    let lines = "[Present]\nif $x == 1\n$y = 0\nendif\n$z = 0\nif $c == 1\n$w = 1\nelse\n$w = 2\nendif\nif $c == 2\n$v = 1\nendif\n\
                 if $y + $z + $w + $v == 1\n$out = 1\nendif\n";
    assert_eq!(read_first_of(lines), ["x", "y", "c", "v"]);
    assert_eq!(read_first_of("[Present]\nif $c == 1\n$s = 0\nelse if $s == 1\n$o = 1\nendif\n"), ["c", "s"]);
    assert_eq!(read_first_of("[CommandListLocal]\nif $c == 1\nlocal $t = 1\nendif\nif $t == 1\n$o = 1\nendif\n"), ["c"]);
}

#[test]
fn a_variable_read_only_after_a_write_is_told_from_one_never_read() {
    let lines = "[Present]\n$c = 1\nif $c == 1\n$s = 1\nendif\n$d = 2\n$e = $d\n\
                 [TextureOverrideA]\nhash = 01234567\n$r = 3\ndrawindexed = $r, 0, 0\n";
    assert_eq!(read_as(lines, Read::AfterWrite), ["c", "d", "r"]);
    assert_eq!(read_as(lines, Read::Never), ["s", "e"]);
}

#[test]
fn a_list_reads_after_what_the_line_that_runs_it_wrote() {
    let raise = "[CommandListRaise]\nif $a > $m\n$m = $a\nendif\n";
    assert_eq!(read_first_of(&format!("[Present]\n$m = 0\nrun = CommandListRaise\n{raise}")), ["a"]);
    assert_eq!(read_first_of(&format!("[Present]\n$m = 0\nif $c == 1\nrun = CommandListRaise\nendif\n{raise}")), ["c", "a"]);
    assert_eq!(read_first_of(&format!("[Present]\nrun = CommandListRaise\n$m = 0\nrun = CommandListRaise\n{raise}")), ["m", "a"]);
    assert_eq!(read_first_of(raise), ["a", "m"]);
    let half = "[CommandListHalf]\npost $r = $q\n";
    assert_eq!(read_first_of(&format!("[Present]\nrun = CommandListHalf\npost $q = 1\n{half}")), ["q"]);
    assert_eq!(read_first_of(&format!("[Present]\npost $q = 1\nrun = CommandListHalf\n{half}")), [""; 0]);
}

#[test]
fn a_keys_condition_and_cycle_and_a_draws_range_read_first() {
    let lines = "[KeyOne]\nkey = VK_F1\ncondition = $on == 1\ntype = cycle\n$pick = 0,1\n\
                 [TextureOverrideA]\nhash = 01234567\n$n = $n\ndrawindexed = $count, 0, 0\n";
    assert_eq!(read_first_of(lines), ["n", "count", "on", "pick"]);
    let add = "[KeyAdd]\nkey = VK_F2\nrun = CommandListAdd\n[Present]\n$sum = 0\nrun = CommandListAdd\n[CommandListAdd]\n$sum = $sum + 1\n";
    assert_eq!(read_first_of(add), ["sum"]);
}

#[test]
fn an_if_holding_no_line_of_a_phase_reads_nothing_in_it() {
    let program = Program::read("[Present]\n$v = 1\nif $v == 1\n$o = 1\nendif\n");
    let mut fate = Fate::default();
    Fates::default().lines(&Alone(&program), 0, &program.sections[0].body, true, &mut fate).unwrap();
    assert_eq!(fate, Fate::default());
}
