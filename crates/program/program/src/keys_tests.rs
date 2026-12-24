// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{numbered, Program};

#[test]
fn a_key_is_read_verbatim_and_a_key_with_no_value_is_none() {
    let program = Program::read("[KeyA]\nkey = ;\nkey = [\nkey =\nback = ALT 2\ntype = cycle\n$a = 0,1\nrun = CommandListGo\n[CommandListGo]\n");
    let key = &program.keys()[0];
    assert_eq!((key.keys.as_slice(), key.back.as_slice()), (&[String::from(";"), String::from("[")][..], &[String::from("ALT 2")][..]));
    assert_eq!([key.run(0), key.run(1)], [Some("commandlistgo"), None]);
}

#[test]
fn a_name_is_numbered_where_only_a_kind_or_nothing_stands_before_its_number() {
    let names = ["key_8", "swapvar_toggle_36", "\\m\\7", "Cycle-2", "top", "swapvar_hair", "button_master_toggle"];
    assert_eq!(names.map(numbered), [true, true, true, true, false, false, false]);
}

#[test]
fn a_section_goes_by_its_own_word_or_by_the_variable_it_steps() {
    let program = Program::read("[KeyTop] trailing]\nkey = k\ntype = cycle\n$Top = 0,1\n[KeySwap]\nkey = k\ntype = cycle\n$Hair = 0,1\n[KeyToggleBody]\nkey = j\n[Key上裝]\nkey = a\n[KeyCycle]\nkey = c\ntype = cycle\n$Coat = 0,1\n");
    let words: Vec<String> = program.keys().iter().map(|k| k.word(&program)).collect();
    assert_eq!(words, ["Top", "hair", "Body", "上裝", "coat"]);
    let master = Program::read("namespace = 12\\Master\n[Constants]\nglobal persist $swapvar = 0\n[KeySwap]\nkey = 9\ntype = cycle\n$swapvar = 0,1\n");
    assert_eq!(master.keys()[0].word(&master), "swapvar", "a namespaced variable's word is its own name");
}

#[test]
fn a_section_written_twice_keeps_the_first_and_so_does_a_variable() {
    let program = Program::read("[KeySwap]\nkey = ALT 2\ntype = cycle\n$a = 0,1\n$a = 0,1,2\n$credit = 0\n[KeySwap]\ntype = cycle\nkey = ALT 3\n$b = 0,1\n");
    let key = &program.keys()[0];
    assert_eq!((program.keys().len(), key.keys.as_slice()), (1, &[String::from("ALT 2")][..]));
    assert_eq!(program.key_lists(key), [("a", &[0.0, 1.0][..]), ("credit", &[0.0][..])]);
    assert_eq!(key.positions(), 2);
}

#[test]
fn a_key_condition_the_loader_refuses_is_no_condition() {
    let program = Program::read("[KeyA]\nkey = 1\ncondition = enable_mods\n$a = 0,1\n[KeyB]\nkey = 2\ncondition = $object_detected == 1\n$b = 0,1\n");
    assert!(program.keys()[0].conditions.iter().all(Option::is_none));
    assert!(program.keys()[1].conditions[0].is_some());
}
