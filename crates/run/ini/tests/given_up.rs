// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_frameworks::WWMI;

#[test]
fn a_value_grown_past_what_the_run_follows_is_named_on_the_draws() {
    let draws = 11;
    let mut ini = String::from("[Constants]\nglobal $m = 0\n");
    (0..=draws).for_each(|at| ini += &format!("global persist $a{at:02} = 0\nglobal persist $s{at:02} = 0\n"));
    (0..=draws).for_each(|at| ini += &format!("[KeyA{at:02}]\nkey = VK_F1\ntype = cycle\n$a{at:02} = 0,1,2\n[KeyS{at:02}]\nkey = VK_F2\ntype = cycle\n$s{at:02} = 0,1\n"));
    ini += "[TextureOverrideComponent0]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 3\n";
    for at in 0..draws {
        let next = at + 1;
        ini += &format!("if $s{at:02} == 1\n$m = 0\nif $a{at:02} > $m\n$m = $a{at:02}\nendif\nif $a{next:02} > $m\n$m = $a{next:02}\nendif\nendif\n");
    }
    ini += "if $m > 1\ndrawindexed = 3, 0, 0\nendif\n";
    assert_eq!(xxmi_ini::draws(&WWMI, &ini).given_up, ["$m"]);
}
