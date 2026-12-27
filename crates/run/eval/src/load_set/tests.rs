// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_logic::Condition;

use super::{read, Worked};
use crate::conditions::Conditions;
use xxmi_framework_table::fixture::LOADER;
use xxmi_given::Inputs;
use xxmi_program::Program;

fn switched(name: &str) -> Inputs {
    let mut inputs = Inputs::default();
    inputs.values.insert(name.to_string(), vec![0.0, 1.0]);
    inputs
}

fn draw(found: &Conditions, source: &str, section: &str) -> Vec<String> {
    let line = source.lines().position(|line| line.starts_with("drawindexed")).unwrap();
    found.runs(found.entry(section), line).iter().map(|run| format!("{run:?}")).collect()
}

#[test]
fn no_second_read_where_a_binding_is_joined_only_under_what_a_switch_settles() {
    let source = "namespace = a\n[TextureOverrideA]\nhash = aa\nvb0 = ResourceStill\nif $x == 1\n    vb0 = ResourceMoved\nendif\ndrawindexed = 3, 0, 0\n[Constants]\nglobal persist $x = 0\n[ResourceStill]\n[ResourceMoved]\n";
    let programs = Program::read_beside(&[], &[("a.ini", source)]);
    let (inputs, worked) = (switched(r"\a\x"), Worked::default());
    assert!(read(&LOADER, &programs, &inputs, &worked).taking_written().is_none());
}

#[test]
fn a_program_that_met_nothing_is_run_again_where_what_another_ini_fills_moves_under_a_second_read() {
    let writer = "namespace = a\n[Present]\nif $x == 1 && ps-t1 == 7.5\n    ResourceShared = ref ResourceFile\nendif\n[Constants]\nglobal persist $x = 0\n[ResourceShared]\n[ResourceFile]\n";
    let reader = "namespace = b\n[TextureOverrideB]\nhash = bb\nvb0 = Resource\\a\\Shared\ndrawindexed = 3, 0, 0\n";
    let programs = Program::read_beside(&[], &[("a.ini", writer), ("b.ini", reader)]);
    let (inputs, worked) = (switched(r"\a\x"), Worked::default());
    let first = read(&LOADER, &programs, &inputs, &worked);
    let again = first.taking_written().unwrap();
    let written = Inputs { takes_written: true, ..inputs.clone() };
    let whole = read(&LOADER, &programs, &written, &worked).found;
    assert_eq!(draw(&again[1], reader, "TextureOverrideB"), draw(&whole[1], reader, "TextureOverrideB"));
    assert_ne!(draw(&again[1], reader, "TextureOverrideB"), draw(&first.found[1], reader, "TextureOverrideB"));
}

#[test]
fn a_try_at_one_shader_that_met_what_a_second_read_decides_counts_though_another_try_is_kept() {
    let source = "namespace = a\n[ShaderOverrideOne]\nhash = 1111111111111111\nfilter_index = 1000\n[ShaderOverrideTwo]\nhash = 2222222222222222\nfilter_index = 1001\n[TextureOverrideA]\nhash = aa\nvb0 = ResourceStill\nif ps == 1000\n    if $x == 1 && ps-t1 == 7.5\n        vb0 = ResourceMoved\n    endif\nendif\nif ps == 1001\n    ps-t0 = ResourceSheet\n    ps-t2 = ResourceSheet\nendif\ndrawindexed = 3, 0, 0\n[Constants]\nglobal persist $x = 0\n[ResourceStill]\n[ResourceMoved]\n[ResourceSheet]\n";
    let programs = Program::read_beside(&[], &[("a.ini", source)]);
    let (inputs, worked) = (switched(r"\a\x"), Worked::default());
    assert!(read(&LOADER, &programs, &inputs, &worked).taking_written().is_some());
}

fn writer(variable: &str, wrote: u32) -> String {
    format!("namespace = char\n[Constants]\nglobal $shown = 0\n[Present]\nif $shown == 1\n    ${variable} = {wrote}\nendif\n")
}

fn read_with(sources: &[(&str, &str)]) -> Vec<Conditions> {
    read(&LOADER, &Program::read_beside(&[], sources), &switched(r"\char\shown"), &Worked::default()).found
}

fn at_shown(drawn: &Condition) -> [bool; 2] {
    [0, 1].map(|shown| drawn.holds(&BTreeMap::from([(String::from(r"\char\shown"), shown)])))
}

fn line(source: &str, starts: &str) -> usize {
    source.lines().position(|line| line.trim_start().starts_with(starts)).unwrap()
}

fn drawn_at(declared: u32, wrote: u32) -> [bool; 2] {
    let ui = format!("namespace = ui\n[Constants]\nglobal $on = {declared}\n[TextureOverrideA]\nhash = aa\nif $on == 1\n    drawindexed = 3, 0, 0\nendif\n");
    let found = read_with(&[("ui.ini", &ui), ("char.ini", &writer(r"\ui\on", wrote))]).remove(0);
    at_shown(&found.within(found.entry("TextureOverrideA"), line(&ui, "drawindexed")))
}

#[test]
fn a_variable_only_constants_writes_reads_what_another_ini_leaves_it_at_rest() {
    assert_eq!(drawn_at(0, 1), [false, true]);
}

#[test]
fn where_another_ini_leaves_it_alone_a_variable_only_constants_writes_holds_what_it_declares() {
    assert_eq!(drawn_at(1, 0), [true, false]);
}

fn read_elsewhere(ui: &str, test: &str, section: &str) -> Condition {
    let char = format!("namespace = char\n[Constants]\nglobal persist $shown = 0\n[{section}]\nhash = aa\nif {test}\n    drawindexed = 3, 0, 0\nendif\n");
    let found = read_with(&[("ui.ini", &format!("namespace = ui\n{ui}")), ("char.ini", &char)]).remove(1);
    found.within(found.entry(section), line(&char, "drawindexed"))
}

fn reads(when: &Condition) -> bool {
    when.clauses().iter().flatten().any(|term| term.variable == r"\ui\on")
}

#[test]
fn a_variable_only_constants_set_to_numbers_reads_as_the_last_leaves_it_in_another_ini() {
    let read = |more: &str| at_shown(&read_elsewhere(&format!("[Constants]\nglobal $on = 1\n{more}"), r"$\ui\on == $shown", "TextureOverrideA"));
    assert_eq!([read(""), read("$on = 0\n"), read("if $\\char\\shown == 0\n$on = 0\nendif\n")], [[false, true], [true, false], [true, true]]);
}

#[test]
fn a_variable_another_ini_s_constants_set_holds_that_whichever_ini_loads_first() {
    let own = "namespace = own\n[Constants]\nglobal $on = 0\n[TextureOverrideA]\nhash = aa\nif $on == 1\n    drawindexed = 3, 0, 0\nendif\n";
    let other = "namespace = other\n[Constants]\n$\\own\\on = 1\n";
    let always = |sets: &[(&str, &str)], at: usize| {
        let found = read_with(sets).remove(at);
        found.within(found.entry("TextureOverrideA"), line(own, "drawindexed")).is_always()
    };
    assert_eq!([always(&[("a.ini", own), ("b.ini", other)], 0), always(&[("a.ini", other), ("b.ini", own)], 1)], [true; 2]);
}

#[test]
fn what_present_s_post_lines_change_is_told_to_no_other_ini_but_what_they_take_back_from_an_override() {
    let read = |lines: &str| ["TextureOverrideA", "Present"].map(|section| read_elsewhere(&format!("[Constants]\nglobal $on = 0\n[Present]\n{lines}"), r"$\ui\on == 1", section));
    let open = [read("post $on = 1\n$on = 0\n"), read("$on = 1\npost $on = 0\n"), read("$on = 0\npost run = CommandListUp\n[CommandListUp]\n$on = 1\n")];
    assert!(open.iter().flatten().all(reads), "{open:?}");
    assert!(read("post $on = 0\n[TextureOverrideB]\nhash = bb\n$on = 1\n")[0].is_always());
}

#[test]
fn an_ini_running_a_list_of_the_one_declaring_a_variable_reads_what_a_third_leaves_it() {
    let menu = "namespace = m\n[Constants]\nglobal $gate = 0\n[CommandListNothing]\n";
    let home = "namespace = h\n[TextureOverrideA]\nhash = aa\nrun = CommandList\\m\\Nothing\nif $\\m\\gate == 1\n    drawindexed = 3, 0, 0\nendif\n";
    let found = read_with(&[("h.ini", home), ("m.ini", menu), ("char.ini", &writer(r"\m\gate", 1))]).remove(0);
    assert_eq!(at_shown(&found.within(found.entry("TextureOverrideA"), line(home, "drawindexed"))), [false, true]);
}

#[test]
fn a_list_run_from_another_ini_reads_what_a_third_ini_leaves_a_variable_its_own_constants_declare() {
    let home = "namespace = h\n[TextureOverrideA]\nhash = aa\nrun = CommandList\\m\\Draw\n";
    let menu = "namespace = m\n[Constants]\nglobal $gate = 0\n[CommandListDraw]\nif $gate == 1\n    drawindexed = 3, 0, 0\nendif\n";
    let found = read_with(&[("h.ini", home), ("m.ini", menu), ("char.ini", &writer(r"\m\gate", 1))]).remove(0);
    let drawn = found.within_beside(found.entry("TextureOverrideA"), line(home, "run"), (1, line(menu, "drawindexed"))).expect("the list's draw");
    assert_eq!(at_shown(&drawn), [false, true]);
}

#[test]
fn a_variable_an_ini_writes_past_its_constants_starts_where_they_declare_it_though_an_ini_it_runs_reads_it() {
    let home = "namespace = h\n[Constants]\nglobal $init = 0\nglobal $look = 0\n[Present]\nif $init == 0\n    $look = 1\n    $init = 1\nendif\nrun = CommandList\\b\\Read\n[TextureOverrideA]\nhash = aa\nif $look == 1\n    drawindexed = 3, 0, 0\nendif\n";
    let reader = "namespace = b\n[Constants]\nglobal $seen = 0\n[CommandListRead]\nif $\\h\\init == 1\n    $seen = 1\nendif\n";
    let found = read_with(&[("h.ini", home), ("b.ini", reader)]).remove(0);
    assert_eq!(at_shown(&found.within(found.entry("TextureOverrideA"), line(home, "drawindexed"))), [true, true]);
}
