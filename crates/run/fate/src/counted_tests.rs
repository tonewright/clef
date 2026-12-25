// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::Counted;
use xxmi_program::Program;

fn passed(lines: &str, from: f64, step: f64) -> bool {
    let program = Program::read(&format!("[Present]\n{lines}\n"));
    let mut counted = Counted::new(program.index.names.len());
    counted.program(&program, &Some);
    counted.passed(program.index.slots["n"], from, step)
}

#[test]
fn a_counter_is_past_its_tests_only_beyond_every_number_a_line_holds_it_against_and_going_away_from_them() {
    let up = "$n = $n + 1\nif $n < 2 || 5 >= $n\n$x = 1\nendif";
    assert_eq!([(6.0, 1.0), (5.0, 1.0), (1.0, -1.0)].map(|(from, step)| passed(up, from, step)), [true, false, false]);
    assert!(!passed("$n = $n + 1\n[KeyA]\nkey = 1\ncondition = $n > 9\n$x = 0,1", 6.0, 1.0), "a key's condition is a line's test too");
    let down = "$n = $n - 1\nif $n == 2\n$x = 1\nendif";
    assert_eq!([(1.0, -1.0), (2.0, -1.0), (3.0, 1.0)].map(|(from, step)| passed(down, from, step)), [true, false, false]);
}

#[test]
fn a_counter_a_line_reads_for_its_value_is_past_nothing() {
    for read in ["$x = $n", "$x = $n + 1", "if $n\n$x = 1\nendif", "if $n > $x\n$x = 1\nendif", "drawindexed = $n, 0, 0", "$n = $n * 2", "if !$n\n$x = 1\nendif"] {
        assert!(!passed(&format!("$n = $n + 1\n{read}"), 100.0, 1.0), "{read}");
    }
}
