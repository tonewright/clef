// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use clef::{Framework, Ini, Mod, Silent, Whole};
use xxmi_frameworks::WWMI;

fn scale(framework: &'static Framework, commands: &str) -> Option<f32> {
    let source = format!("[Constants]\nglobal $size = 1.5\nglobal persist $x = 0\n[Present]\n{commands}\n");
    let opened = Mod::open(framework, vec![Ini::own("m.ini", &source)]).unwrap();
    opened.ask(&Whole { inis: &["m.ini"] }, &Silent).unwrap().said.stated[0].assignments.mesh_scale
}

#[test]
fn only_an_unambiguous_framework_scale_has_a_number() {
    let target = r"$\WWMIv1\CUSTOM_MESH_SCALE";
    let write = |value: &str| format!("{target} = {value}");
    assert_eq!(scale(&WWMI, &format!("; {}\n{}", write("3"), write("1.5"))), Some(1.5));
    assert_eq!(scale(&WWMI, &write("$size")), Some(1.5));
    assert_eq!(scale(&Framework::NONE, &write("1.5")), None);
    assert_eq!(scale(&WWMI, "$custom_mesh_scale_backup = 3"), None);
    for value in ["$x", "0", "-1"] {
        assert_eq!(scale(&WWMI, &write(value)), None);
    }
    assert_eq!(scale(&WWMI, &format!("if $x\n{}\nelse\n{}\nendif", write("1"), write("2"))), None);
    assert_eq!(scale(&WWMI, &format!("{}\n{}", write("1"), write("2"))), None);
    assert_eq!(scale(&WWMI, &format!("$size = $x\n{}", write("$size"))), None);
}

#[test]
fn bounds_follow_the_reset_slot_and_the_requested_script() {
    let a = "namespace = a\n[Constants]\nglobal persist $x = 0\nglobal $y = 0\n[Present]\n\
        IF ($x > 3)\n; reset\n$x = (0)\nENDIF\nif $x > 7\n$y = 0\nendif\n";
    let b = "namespace = b\n[Constants]\nglobal persist $x = 0\n[Present]\n$x = (1 - $X)\n";
    let opened = Mod::open(&Framework::NONE, vec![Ini::own("a.ini", a), Ini::own("b.ini", b)]).unwrap();
    let read = opened.ask(&Whole { inis: &["b.ini", "a.ini", "b.ini"] }, &Silent).unwrap().said;
    for (script, (name, top)) in read.stated.iter().zip([(r"\b\x", 1), (r"\a\x", 3), (r"\b\x", 1)]) {
        assert_eq!(script.assignments.menu_limits, [(name.to_owned(), top)].into());
    }
}

#[test]
fn a_key_an_earlier_initializer_or_a_borrowed_value_is_not_a_fixed_scale() {
    let target = r"$\WWMIv1\custom_mesh_scale";
    let key = format!("{target} = 1.5\n[KeyScale]\nkey = H\ntype = cycle\n{target} = 1,2");
    assert_eq!(scale(&WWMI, &key), None);
    for text in [
        format!("[Constants]\nglobal $size = 1\n{target} = $size\n$size = 2\n"),
        format!("[Constants]\nglobal $size = 1\npost $size = 2\n$size = 3\n[Present]\n{target} = $size\n"),
        format!("[Present]\n{target} = $\\pack\\sheet\n"),
    ] {
        let lent = Ini::lent("other.ini", "namespace = pack\n[Constants]\nglobal $sheet = 1\n");
        let opened = Mod::open(&WWMI, vec![Ini::own("m.ini", &text), lent]).unwrap();
        let read = opened.ask(&Whole { inis: &["m.ini"] }, &Silent).unwrap().said;
        assert_eq!(read.stated[0].assignments.mesh_scale, None, "{text}");
    }
}
