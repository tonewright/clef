// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use super::{read, Worked};
use crate::conditions::Conditions;
use xxmi_framework_table::fixture::LOADER;
use xxmi_given::Inputs;
use xxmi_program::Program;

const CORE: &str = "namespace = Water\n[Constants]\nglobal $shape = 0\n";
const ROUTES: &str = "namespace = Water\n[CommandListRoute]\nif $\\Water\\shape == 0\n    drawindexed = 3, 0, 0\nendif\n";

fn main(hair: &str, part: &str) -> String {
    format!("[Constants]\nglobal persist $waist = 0\nglobal $kept = 0\n[TextureOverrideHair]\nhash = bb\n{hair}[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 9\n{part}if $kept == 1\n    drawindexed = 9, 0, 0\nendif\nrun = CommandList\\Water\\Route\n")
}

fn inputs(copies: bool) -> Inputs {
    let mut inputs = Inputs::default();
    inputs.values.insert(String::from("waist"), vec![0.0, 1.0]);
    inputs.values.insert(String::from(r"\water\shape"), vec![0.0, 1.0]);
    if copies {
        inputs.copies.insert(String::from(r"\water\shape"), String::from("waist"));
    }
    inputs
}

fn line(source: &str, starts: &str) -> usize {
    source.lines().position(|line| line.trim_start().starts_with(starts)).unwrap()
}

fn read_main(main: &str, copies: bool) -> Conditions {
    let programs = Program::read_beside(&[], &[("mod.ini", main), ("core.ini", CORE), ("routes.ini", ROUTES)]);
    read(&LOADER, &programs, &inputs(copies), &Worked::default()).found.remove(0)
}

fn routed(main: &str, copies: bool, at: &[(&str, i32)]) -> bool {
    let found = read_main(main, copies);
    let entry = found.entry("TextureOverrideComponent3");
    let drawn = found.within_beside(entry, line(main, "run ="), (2, line(ROUTES, "drawindexed"))).expect("the route's draw");
    drawn.holds(&at.iter().map(|&(name, value)| (name.to_string(), value)).collect::<BTreeMap<_, _>>())
}

#[test]
fn a_copy_an_override_makes_before_running_another_ini_s_list_is_what_it_copies_there() {
    let main = main("", "$\\Water\\shape = $waist\n");
    assert!(routed(&main, true, &[("waist", 0), (r"\water\shape", 1)]));
    assert!(!routed(&main, true, &[("waist", 1), (r"\water\shape", 0)]));
}

#[test]
fn a_write_to_a_switch_that_is_not_a_copy_leaves_the_switch() {
    let copied = main("", "$\\Water\\shape = $waist\n");
    assert!(routed(&copied, false, &[("waist", 1), (r"\water\shape", 0)]));
}

#[test]
fn an_override_the_game_may_not_draw_leaves_a_copy_read_as_what_it_copies_and_a_value_it_changes_unknown() {
    let main = main("$\\Water\\shape = $waist\n$kept = 1\n", "");
    assert!(routed(&main, true, &[("waist", 0), (r"\water\shape", 1)]));
    assert!(!routed(&main, true, &[("waist", 1), (r"\water\shape", 0)]));
    let found = read_main(&main, true);
    assert!(!found.within(found.entry("TextureOverrideComponent3"), line(&main, "drawindexed")).is_never());
}

#[test]
fn a_value_an_ini_computes_from_a_copy_of_a_switch_reads_that_switch_in_another_ini() {
    let part = "namespace = part\n[Constants]\nglobal $key = 0\nglobal $shown = 0\n[Present]\n$shown = $key\n";
    let hair = "[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 3\nif $\\part\\shown == 1\n    drawindexed = 3, 0, 0\nendif\n";
    let programs = Program::read_beside(&[], &[("part.ini", part), ("hair.ini", hair)]);
    let mut inputs = Inputs::default();
    inputs.values.insert(String::from(r"\ui\value"), vec![0.0, 1.0]);
    inputs.values.insert(String::from(r"\part\key"), vec![0.0, 1.0]);
    inputs.copies.insert(String::from(r"\part\key"), String::from(r"\ui\value"));
    for worked in [Worked::default(), Worked::keeping()] {
        let found = read(&LOADER, &programs, &inputs, &worked).found;
        let drawn = found[1].within(found[1].entry("TextureOverrideComponent0"), line(hair, "drawindexed"));
        let at = |value: i32| drawn.holds(&BTreeMap::from([(String::from(r"\ui\value"), value)]));
        assert!(at(1) && !at(0) && drawn.variables().iter().all(|v| *v == r"\ui\value"), "{drawn:?}");
    }
}
