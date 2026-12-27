// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_framework_table::fixture::LOADER;
use xxmi_host::{Host, Scene};
use xxmi_program::{Program, DEPTH};
use xxmi_logic::expr::Value;

use super::super::{settle, settle_drawn, settle_together};

const MAIN: &str = "namespace = main\n[Constants]\nglobal $pick = 1\n[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 6\n$\\sub\\on = $pick\nrun = CommandList\\sub\\Draw\n";
const SUB: &str = "namespace = sub\n[Constants]\nglobal $on = 0\n[CommandListDraw]\nif $on == 1\n    drawindexed = 6, 0, 0\nendif\n";

const CYCLING: &str = "[Constants]
global $t = 0

[TextureOverrideComponent0]
hash = aa
match_first_index = 0
match_index_count = 6
if $t == 1
    ps-t0 = ResourceA
else
    ps-t0 = ResourceB
endif
drawindexed = 6, 0, 0
if $t == 2
    drawindexed = 3, 0, 0
endif

[Present]
if $t == 3
    $t = 0
else
    $t = $t + 1
endif

[ResourceA]
filename = a.dds

[ResourceB]
filename = b.dds
";

#[test]
fn a_cycle_of_frames_as_long_as_the_run_remembers_rests_with_each_way_a_draw_ran_and_a_draw_of_one_frame_seen_not_sure() {
    let program = Program::read(CYCLING);
    let scene = Scene::drawing(&LOADER, &program);
    let line = |text: &str| CYCLING.lines().position(|l| l.trim() == text).unwrap();
    assert!(settle(&program, &scene, &BTreeMap::new()).steady);
    let settled = settle_drawn(&program, &scene, &BTreeMap::new());
    assert_eq!(settled.drawn("TextureOverrideComponent0", line("drawindexed = 6, 0, 0")).len(), 2);
    let once = line("drawindexed = 3, 0, 0");
    assert!(settled.ran("TextureOverrideComponent0", once));
    assert_eq!(settled.draws().into_iter().filter(|(_, at, _)| *at == once).map(|(_, _, sure)| sure).collect::<Vec<_>>(), [false]);
}

#[test]
fn a_list_another_ini_holds_runs_from_this_one_under_the_values_both_share() {
    let programs = [Program::read(MAIN), Program::read(SUB)];
    let hosts: Vec<Scene> = programs.iter().map(|p| Scene::drawing(&LOADER, p)).collect();
    let hosts: Vec<&dyn Host> = hosts.iter().map(|h| h as &dyn Host).collect();
    let both: Vec<&Program> = programs.iter().collect();
    let none = BTreeMap::new();
    let settled = settle_together(&both, &hosts, &[&none, &none]);
    assert_eq!(settled[0].crossed(), [("textureoverridecomponent0", 1, 5, true)]);
    assert_eq!(settled[1].value(r"\sub\on"), Value::Num(1.0));
    assert!(settled[1].draws().is_empty());
    let off = BTreeMap::from([(String::from(r"\main\pick"), 0.0)]);
    assert!(settle_together(&both, &hosts, &[&off, &none])[0].crossed().is_empty());
}

#[test]
fn every_inis_present_runs_its_pre_lines_before_any_inis_post_lines() {
    let flag = "namespace = a\n[Constants]\nglobal $active = 0\n[Present]\npost $active = 0\n$active = 1\n";
    let reader = "[Constants]\nglobal $seen = 0\n[Present]\nif $\\a\\active == 1\n    $seen = 1\nendif\n";
    let programs = [Program::read(flag), Program::read(reader)];
    let hosts: Vec<Scene> = programs.iter().map(|p| Scene::drawing(&LOADER, p)).collect();
    let hosts: Vec<&dyn Host> = hosts.iter().map(|h| h as &dyn Host).collect();
    let none = BTreeMap::new();
    let settled = settle_together(&programs.iter().collect::<Vec<_>>(), &hosts, &[&none, &none]);
    assert_eq!(settled[1].value("seen"), Value::Num(1.0));
    assert_eq!(settled[0].value(r"\a\active"), Value::Num(0.0));
}

#[test]
fn a_run_naming_the_files_own_namespace_runs_its_own_list() {
    let program = Program::read("namespace = Body\n[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 900\nhandling = skip\nrun = CommandList\\Body\\Draw\n[CommandListDraw]\ndrawindexed = 6, 3, 0\n");
    let settled = settle_drawn(&program, &Scene::drawing(&LOADER, &program), &BTreeMap::new());
    assert!(settled.draws().contains(&("textureoverridecomponent0", 8, true)));
}

#[test]
fn a_list_a_plain_run_calls_runs_its_post_lines_after_the_callers_draw() {
    let program = Program::read("[Constants]\nglobal $v = 0\n[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 900\nhandling = skip\nrun = CommandListSet\nif $v == 1\n    drawindexed = 6, 3, 0\nendif\n[CommandListSet]\n$v = 1\npost $v = 0\n");
    let settled = settle_drawn(&program, &Scene::drawing(&LOADER, &program), &BTreeMap::new());
    assert!(settled.draws().contains(&("textureoverridecomponent0", 9, true)));
    let at_once = Program::read("[Constants]\nglobal $v = 0\n[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 900\nhandling = skip\npre run = CommandListSet\nif $v == 1\n    drawindexed = 6, 3, 0\nendif\n[CommandListSet]\n$v = 1\npost $v = 0\n");
    assert!(!settle_drawn(&at_once, &Scene::drawing(&LOADER, &at_once), &BTreeMap::new()).draws().contains(&("textureoverridecomponent0", 9, true)));
}

#[test]
fn a_list_that_runs_itself_is_followed_to_the_depth_limit_and_no_further() {
    for run in ["run", "pre run"] {
        let program = Program::read(&format!("[Constants]\nglobal $n = 0\n[Present]\n$n = 0\nrun = CommandListAgain\n[CommandListAgain]\n$n = $n + 1\n{run} = CommandListAgain\n"));
        let settled = settle_drawn(&program, &Scene::drawing(&LOADER, &program), &BTreeMap::new());
        assert_eq!(settled.value("n"), Value::Num(DEPTH as f64), "{run}");
    }
}

#[test]
fn a_name_the_hosts_answer_differently_is_unknown_to_every_ini() {
    let programs = [Program::read("[Constants]\nglobal $managed_slot_id = 1\n[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 6\nif $\\manager\\g\\active_slot == 1\n    drawindexed = 6, 0, 0\nendif\n"), Program::read("[Constants]\nglobal $managed_slot_id = 2\n[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 6\nif $\\manager\\g\\active_slot == 2\n    drawindexed = 6, 0, 0\nendif\n")];
    let hosts: Vec<Scene> = programs.iter().map(|p| Scene::drawing(&LOADER, p)).collect();
    let hosts: Vec<&dyn Host> = hosts.iter().map(|h| h as &dyn Host).collect();
    let none = BTreeMap::new();
    let settled = settle_together(&programs.iter().collect::<Vec<_>>(), &hosts, &[&none, &none]);
    assert!(settled.iter().all(|one| one.draws().contains(&("textureoverridecomponent0", 7, false))));
}

#[test]
fn a_run_past_the_most_statements_is_given_up() {
    let program = Program::read("[Present]\n$x = 1\n");
    let (programs, host, wired) = ([&program], Scene::drawing(&LOADER, &program), super::wired(&[&program], false));
    let column = super::column(&programs, &program, &host);
    let most = (0..).map(|bit| 1 << bit).find(|&size| xxmi_logic::limited(1, || xxmi_logic::Spent::default().took(size + 1)).is_none()).unwrap();
    let run = |before: usize| xxmi_logic::limited(xxmi_logic::STEPS, || {
        let mut machine = super::start((&wired, &[&column]), &programs, &[&host], &[&BTreeMap::new()]);
        machine.spent.took(before);
        machine.frame(&xxmi_host::order(&programs, &[&host], false), 0);
    });
    assert_eq!((run(0), run(most)), (Some(()), None));
}
