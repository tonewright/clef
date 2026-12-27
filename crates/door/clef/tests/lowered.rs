// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use clef::{Ini, Mod, Silent, Whole};
use xxmi_frameworks::WWMI;

const PART: &str = "[TextureOverrideComponent0]\nhash = aabbccdd\nmatch_first_index = 0\nmatch_index_count = 30\n";

fn drawn(ini: &str) -> Vec<(u32, bool)> {
    let of = Mod::open(&WWMI, vec![Ini::own("Mods\\a.ini", ini)]).unwrap();
    let read = of.ask(&Whole { inis: &["Mods\\a.ini"] }, &Silent).unwrap().said;
    assert_eq!(read.draws[0].given_up, Vec::<String>::new());
    read.draws[0].calls.iter().map(|call| (call.count, call.condition.is_always())).collect()
}

#[test]
fn a_local_hides_the_global_of_its_name_only_from_where_it_is_declared_to_the_end_of_its_block() {
    let before = format!("[Constants]\nglobal $x = 7\n{PART}if $x == 7\ndrawindexed = 30, 0, 0\nendif\nlocal $x = 1\n");
    assert_eq!(drawn(&before), [(30, true)]);
    let after = format!("[Constants]\nglobal $x = 0\nglobal $y = 1\n{PART}if $y == 1\nlocal $x = 5\n$x = 6\nendif\n$x = 3\nrun = CommandListDraw\n$x = 0\n[CommandListDraw]\nif $x == 3\ndrawindexed = 30, 0, 0\nendif\n");
    assert_eq!(drawn(&after), [(30, true)]);
}

#[test]
fn a_shader_parameter_is_one_however_its_index_is_spelled() {
    for (set, read) in [("x0", "x"), ("X", "x0"), ("x 1", "x1"), ("x01", "x1")] {
        assert_eq!(drawn(&format!("{PART}{set} = 1\nif {read} == 1\ndrawindexed = 30, 0, 0\nelse\ndrawindexed = 60, 0, 0\nendif\n")), [(30, true), (60, false)], "{set} read as {read}");
    }
}

#[test]
fn sheets_a_key_moves_between_registers_are_moved_and_those_a_shader_s_layout_does_stay() {
    let worn = |test: &str| {
        let ini = format!("[KeyK]\nkey = K\ntype = cycle\n$h = 0,1\n[Constants]\nglobal $h = 0\n{PART}ps-t3 = ResourceA\nps-t4 = ResourceB\nif {test}\nResourceT = ref ps-t3\nps-t3 = ref ps-t4\nps-t4 = ref ResourceT\nendif\ndrawindexed = 30, 0, 0\n[ResourceA]\nfilename = a.dds\n[ResourceB]\nfilename = b.dds\n[ResourceT]\n");
        let of = Mod::open(&WWMI, vec![Ini::own("Mods\\a.ini", &ini)]).unwrap();
        let read = of.ask(&Whole { inis: &["Mods\\a.ini"] }, &Silent).unwrap().said;
        let at = [(String::from("h"), 1)].into();
        read.draws[0].calls[0].bound.iter().flatten().find(|way| way.condition.holds(&at)).unwrap().registers.iter().map(|(at, held)| (*at, held.clone().unwrap())).collect::<Vec<_>>()
    };
    let (a, b) = (String::from("resourcea"), String::from("resourceb"));
    assert_eq!(worn("$h == 1"), [(3, b.clone()), (4, a.clone())]);
    assert_eq!(worn("vs == 3381.7"), [(3, a), (4, b)]);
}
