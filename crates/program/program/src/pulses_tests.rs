// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::Program;

fn pulsed(present: &str) -> Vec<(String, f64)> {
    let keys = "[KeyA]\nkey = 1\ntype = cycle\n$a = 0,1\n[KeyB]\nkey = 2\ntype = cycle\n$b = 0,1,2,3,4,5\n[KeyC]\nkey = 3\ntype = cycle\n$c = 0,1\n";
    let program = Program::read(&format!("[Constants]\nglobal $a = 0\nglobal $b = 0\nglobal $c = 0\nglobal $free = 0\n{keys}[Present]\n{present}"));
    program.pulses().into_iter().map(|(slot, at)| (program.index.names[slot].clone(), at)).collect()
}

#[test]
fn a_keyed_variable_present_puts_back_where_its_own_arm_holds_it_at_another_number_is_a_pulse() {
    assert_eq!(pulsed("if $c == 1\n    $c = 0\nelif 1 == $a\n    $a = 0\nendif\n"), [("c".to_string(), 0.0), ("a".to_string(), 0.0)]);
    assert_eq!(pulsed("if $a == 0 && $c == 1\n    $c = 0\nendif\n"), []);
    assert_eq!(pulsed("if $b >= 5\n    $b = 0\nendif\n"), []);
    assert_eq!(pulsed("if $a == 1\n    if $c == 1\n        $a = 0\n    endif\nendif\n"), []);
    assert_eq!(pulsed("if $c == 0\n    $a = 1\nelse\n    $c = 0\nendif\n"), []);
    assert_eq!(pulsed("if $a == 0\n    $a = 0\nendif\nif $free == 1\n    $free = 0\nendif\n"), []);
}
