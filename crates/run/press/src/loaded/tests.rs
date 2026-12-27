// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use key_chord::Key;
use xxmi_eval::Taken;
use xxmi_program::Program;
use xxmi_logic::{Compare, Condition, Diagram};

use super::{clicked, pressed, Loaded};
use crate::Ini;

fn pressed_times(texts: &[&str], taken: &BTreeMap<String, Vec<Taken>>, variable: &str, times: usize) -> (Vec<f64>, usize) {
    let programs: Vec<Program> = texts.iter().map(|t| Program::read(t)).collect();
    let paths: Vec<String> = (0..texts.len()).map(|n| format!("Part{n}.ini")).collect();
    let loaded: Vec<String> = paths.iter().map(|p| format!(r"Mods\One\{p}")).collect();
    let inis: Vec<Ini> = programs.iter().zip(&paths).zip(&loaded).map(|((program, path), loaded)| Ini { loaded, path, program }).collect();
    let taken = vec![taken; inis.len()];
    let mut now = Loaded::declared(&inis, &taken);
    for _ in 0..times {
        pressed(&inis, &taken, Key::bare(0x31), &mut now, &|_| false);
    }
    let held = now.values.iter().map(|copy| copy[variable]).collect();
    (held, now.stepped.get(variable).copied().unwrap_or(0))
}

fn hair(start: u32) -> String {
    format!("[Constants]\nglobal persist $hair = {start}\n\n[KeyHair]\nkey = 1\ntype = cycle\n$hair = 0,1,2\n")
}

#[test]
fn each_ini_steps_its_own_copy_once_through_its_longest_list_from_its_own_declaration_and_a_namespaced_variable_is_one_for_all() {
    let none = BTreeMap::new();
    assert_eq!(pressed_times(&[&hair(0), &hair(1)], &none, "hair", 1), (vec![1.0, 2.0], 2));
    let runs = "[Constants]\n\n[KeyBow]\nkey = 1\ntype = cycle\n$bow = 0,1\nrun = CommandListA,CommandListB,CommandListC\n[CommandListA]\n[CommandListB]\n[CommandListC]\n";
    assert_eq!([2, 3].map(|times| pressed_times(&[runs], &none, "bow", times).0), [[1.0], [0.0]]);
    let shared = "[Constants]\n\n[KeyTail]\nkey = 1\ntype = cycle\n$\\x\\tail = 0,1\n";
    assert_eq!(pressed_times(&[shared, shared], &none, "\\x\\tail", 1), (vec![0.0, 0.0], 2));
    let own = "namespace = x\n[Constants]\nglobal $tail = 0\n[KeyTail]\nkey = 1\ntype = cycle\n$tail = 0,1,2\n";
    assert_eq!(pressed_times(&[own, "[Constants]\n$\\x\\tail = 1\n"], &none, "\\x\\tail", 1).0[0], 2.0);
}

#[test]
fn what_a_keys_run_list_reads_and_writes_stands_at_its_declaration_and_is_held_as_the_ini_that_writes_it_holds_it() {
    let theirs = Program::read("[Constants]\nglobal $from = 1\nglobal $listed = 1\n").renamed(&|name| Some(format!(r"\x\{name}")));
    let mine = "[Constants]\nglobal $shape = 1\nglobal $to = 0\n\n[KeyShape]\nkey = 1\nrun = CommandListShape\n\n[KeyListed]\nkey = 2\ntype = cycle\n$\\x\\listed = 0,1,2\n";
    let programs = [theirs, Program::read(mine)];
    let inis = [Ini { loaded: r"Mods\One\A.ini", path: "A.ini", program: &programs[0] }, Ini { loaded: r"Mods\One\B.ini", path: "B.ini", program: &programs[1] }];
    let piece = |var: &str, is: i32, sets: &str, to: f64| (Condition::of(&Diagram::compare(var, Compare::Eq, is)), vec![(sets.to_string(), to)]);
    let groups = vec![vec![piece("shape", 1, "shape", 0.0), piece("shape", 0, "shape", 1.0)], vec![piece(r"\x\from", 1, "to", 1.0), piece(r"\x\from", 0, "to", 0.0)]];
    let none = BTreeMap::new();
    let runs = BTreeMap::from([("keyshape".to_string(), vec![Taken { guard: Condition::always(), groups, unsaid: Vec::new(), on_screen: false, runs: true }])]);
    let taken = [&none, &runs];
    let mut now = Loaded::declared(&inis, &taken);
    let at = |now: &Loaded| ["shape", "to"].map(|v| now.held().get(v).copied());
    assert_eq!(at(&now), [Some(1.0), Some(0.0)]);
    assert_eq!(now.held()[r"\x\listed"], 1.0);
    pressed(&inis, &taken, Key::bare(0x31), &mut now, &|_| false);
    assert_eq!(at(&now), [Some(0.0), Some(1.0)]);
}

#[test]
fn a_pulse_starts_where_present_puts_it_back_and_every_press_wears_it_while_a_running_key_starts_where_declared() {
    let text = "[Constants]
global persist $hat = 1
global persist $preset = 1

[KeyPreset]
key = 1
type = cycle
$preset = 0,1

[KeyHat]
key = 2
type = cycle
$hat = 0,1
run = CommandListHat

[CommandListHat]

[Present]
if $preset == 1
    $hat = 0
    $preset = 0
endif
";
    let open = Taken { guard: Condition::always(), groups: Vec::new(), unsaid: Vec::new(), on_screen: false, runs: true };
    let worn = vec![vec![(Condition::always(), vec![("hat".to_string(), 0.0), ("preset".to_string(), 0.0)])]];
    let hat = |at: f64| Taken { groups: vec![vec![(Condition::always(), vec![("hat".to_string(), at)])]], ..open.clone() };
    let taken = BTreeMap::from([("keypreset".to_string(), vec![open.clone(), Taken { groups: worn, ..open.clone() }]), ("keyhat".to_string(), vec![hat(0.0), hat(1.0)])]);
    assert_eq!(pressed_times(&[text], &taken, "preset", 0).0, vec![0.0]);
    assert_eq!(pressed_times(&[text], &taken, "hat", 0).0, vec![1.0]);
    assert_eq!(pressed_times(&[text], &taken, "hat", 2).0, vec![0.0]);
    assert_eq!(pressed_times(&[text], &taken, "preset", 2).0, vec![0.0]);
}

#[test]
fn a_chord_runs_only_the_sections_bound_to_exactly_it() {
    let text = "[Constants]\nglobal $a = 0\nglobal $b = 0\nglobal $c = 0\n\n[KeyA]\nkey = ctrl 1\ntype = cycle\n$a = 0,1\n\n[KeyB]\nkey = ctrl alt 1\ntype = cycle\n$b = 0,1\n\n[KeyC]\nkey = no_shift 1\ntype = cycle\n$c = 0,1\n\n[KeyD]\nkey = ctrl alt shift 1\ntype = hold\n$b = 1\n";
    let program = Program::read(text);
    let inis = [Ini { loaded: r"Mods\One\Part.ini", path: "Part.ini", program: &program }];
    let none = BTreeMap::new();
    let held = |ctrl: bool, alt: bool, shift: bool| {
        let mut now = Loaded::declared(&inis, &[&none]);
        pressed(&inis, &[&none], Key { vk: 0x31, ctrl, alt, shift }, &mut now, &|_| false);
        ["a", "b", "c"].map(|v| now.values[0][v])
    };
    assert_eq!(held(true, true, false), [0.0, 1.0, 0.0]);
    assert_eq!(held(true, false, false), [1.0, 0.0, 0.0]);
    assert_eq!(held(true, false, true), [0.0, 0.0, 0.0]);
    assert_eq!(held(false, false, false), [0.0, 0.0, 1.0]);
    assert_eq!(held(true, true, true), [0.0, 0.0, 0.0]);
}

#[test]
fn a_position_whose_condition_fails_is_stepped_to_and_not_applied() {
    let open = Taken { guard: Condition::always(), groups: Vec::new(), unsaid: Vec::new(), on_screen: false, runs: false };
    let shut = Taken { guard: Condition::of(&Diagram::compare("hair", Compare::Eq, 5)), ..open.clone() };
    let taken = BTreeMap::from([("KeyHair".to_string(), vec![open.clone(), shut, open])]);
    assert_eq!(pressed_times(&[&hair(0).replace("type = cycle", "type = cycle\nsmart = false")], &taken, "hair", 3).0, vec![2.0]);
}

#[test]
fn a_click_fires_every_section_bound_to_the_bare_left_button_a_held_one_too() {
    let program = Program::read("[KeyHold]\nkey = no_ctrl VK_LBUTTON\ntype = hold\n$hold = 1\n[KeyMenu]\nkey = alt k\ntype = cycle\n$menu = 0,1\n[KeyShift]\nkey = shift VK_LBUTTON\n$a = 1\n[KeyBack]\nkey = k\nback = VK_LBUTTON\ntype = cycle\n$b = 0,1\n[KeyClick]\nkey = VK_LBUTTON\nkey = VK_RBUTTON\n$c = 1\n");
    assert_eq!(clicked(&program), [0, 4]);
}

#[test]
fn shared_constants_start_in_loader_order_even_when_the_folder_was_asked_backwards() {
    let a = Program::read("namespace = x\n[Constants]\nglobal $tail = 0\n$tail = 1\n[KeyTail]\nkey = 1\ntype = cycle\n$tail = 0,1,2\n");
    let b = Program::read("[Constants]\n$\\x\\tail = 2\n");
    let a = Ini { loaded: r"Mods\One\a.ini", path: "a.ini", program: &a };
    let b = Ini { loaded: r"Mods\One\B.ini", path: "B.ini", program: &b };
    let none = BTreeMap::new();
    let start = |inis: &[Ini]| Loaded::declared(inis, &[&none, &none]).held()[r"\x\tail"];
    assert_eq!(start(&[a, b]), 2.0);
    assert_eq!(start(&[b, a]), 2.0);
}
