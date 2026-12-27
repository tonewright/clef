// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_framework_table::fixture::LOADER;
use xxmi_pieces::Piece;
use xxmi_program::{Program, ToggleKind};
use xxmi_host::Scene;
use xxmi_kinds::{inputs, kinds};
use xxmi_logic::symbolic::Leaf;

use crate::conditions::{line_of, run};

fn state(pairs: &[(&str, i32)]) -> BTreeMap<String, i32> {
    pairs.iter().map(|(name, value)| (name.to_string(), *value)).collect()
}

#[test]
fn a_section_with_no_type_writes_one_value_and_a_list_on_it_writes_nothing() {
    let program = Program::read("[KeyReset]\nkey = 1\n$hat = 0\n$coat = 0,1\n\n[KeyCoat]\nkey = 2\ntype = cycle\ntype = hold\n$coat = 0,1\n");
    let (reset, coat) = (&program.keys()[0], &program.keys()[1]);
    assert_eq!((reset.kind, reset.positions()), (ToggleKind::Activate, 1));
    let read = run(&["[Constants]\nglobal persist $hat = 1\nglobal persist $coat = 0\nglobal $size = 0\nglobal $mode = 0\n[KeyReset]\nkey = 1\n$hat = 0\n$coat = 0,1\n$size = 0x10\n$mode = 1+1\n"]);
    let sets: Vec<(&str, f64)> = read[0].pressed("keyreset")[0].sets.iter().map(|(name, value)| (name.as_str(), *value)).collect();
    assert_eq!(sets, [("hat", 0.0), ("size", 16.0), ("mode", 2.0)], "a value the loader evaluates at load is its number");
    let glow = Program::read("[KeyGlow]\nkey = 3\ntype = cycle\nx = 0,0.5,1\n$glow = 0,1\n");
    assert_eq!(glow.keys()[0].positions(), 3, "an ini param's list steps with the rest");
    assert_eq!((coat.kind, coat.positions()), (ToggleKind::Cycle, 2), "the first `type` stated is the one read");
}

#[test]
fn a_cycle_steps_its_conditions_and_runs_with_its_lists_and_reads_wrap_and_smart() {
    let source = r"
[Constants]
global persist $top = 0
global persist $lock = 0
global persist $count = 0

[KeyTop]
key = 1
type = cycle
wrap = off
$top = 0,1,2
condition = $lock == 0, $lock == 1
run = CommandListCount, , CommandListCount ; the counter

[CommandListCount]
if $lock == 1
    $count = 7
endif
post $count = $top
";
    let read = run(&[source]);
    let program = Program::read(source);
    let key = &program.keys()[0];
    assert_eq!((key.positions(), key.wrap, key.smart), (3, false, true));
    let positions = read[0].pressed("keytop");
    let guard = |at: usize, lock: i32| *positions[at].guard.at_state(&state(&[("lock", lock)]));
    assert_eq!([guard(0, 0), guard(0, 1), guard(1, 0), guard(1, 1), guard(2, 1)], [true, false, false, true, true]);
    assert!(positions[1].before.is_empty() && positions[1].after.is_empty(), "an empty entry runs nothing");
    let (name, before) = &positions[0].before[0];
    let at = |lock: i32| *before.at_state(&state(&[("lock", lock)]));
    assert_eq!((name.as_str(), at(1)), ("count", Leaf::Num(7.0)), "the list runs from the state it is pressed at");
    assert!(matches!(at(0), Leaf::Input(_)), "and leaves what it does not write as it was");
    assert_eq!(positions[2].sets, [(String::from("top"), 2.0)]);
    assert!(positions[2].before.is_empty(), "a name with a `;` after it names no list");
    assert!(read[0].line(line_of(source, "$count = 7")).is_never(), "a press is no line the frame ran");
    assert!(matches!(positions[0].after[0].1.at_state(&state(&[])), Leaf::Input(_)), "after the values, the list reads them as they then are");
}

#[test]
fn a_position_running_a_list_writes_pieces_over_the_state_it_is_pressed_at() {
    let source = r"
[Constants]
global persist $hat = 0
global persist $coat = 0

[KeyCoat]
key = 2
type = cycle
$coat = 0,1

[KeyHat]
key = 1
run = CommandListFlip

[CommandListFlip]
if $hat == 0
    $hat = 1
else
    $hat = 0
endif
$coat = $hat
";
    let read = run(&[source]);
    let groups = read[0].pressed("keyhat")[0].groups.clone();
    assert_eq!(groups.len(), 1, "writes that vary together are one group");
    let at = |hat: i32| written(&groups, &[("hat", hat)]);
    assert_eq!(at(0), [(String::from("coat"), 1.0), (String::from("hat"), 1.0)]);
    assert_eq!(at(1), [(String::from("coat"), 0.0), (String::from("hat"), 0.0)]);
    let cursor = run(&[&source.replace("$coat = $hat", "$coat = $cursor_x")])[0].pressed("keyhat")[0].clone();
    let said: Vec<Vec<&str>> = cursor.groups.iter().flatten().map(|p| p.sets.iter().map(|(name, _)| name.as_str()).collect()).collect();
    assert_eq!((said, cursor.unsaid), (vec![vec!["hat"], vec!["hat"]], vec![String::from("coat")]), "a value nobody's choices give is unsaid");
}

#[test]
fn writes_that_vary_alone_are_pieces_of_their_own_under_one_guard_never_of_every_combination() {
    let names = ["hat", "coat", "shoes"];
    let declared = names.map(|name| format!("global persist ${name} = 0\nglobal persist $saved{name} = 0\n"));
    let keys = names.map(|name| format!("[Key{name}]\nkey = {name}\ntype = cycle\n${name} = 0,1,2,3\n"));
    let save = names.map(|name| format!("$saved{name} = ${name}\n"));
    let on = "global persist $on = 0\n[KeyOn]\nkey = o\ntype = cycle\n$on = 0,1\n";
    let source = format!("[Constants]\n{}{on}{}[KeySave]\nkey = 9\nrun = CommandListSave\n[CommandListSave]\nif $on == 1\n{}endif\n", declared.concat(), keys.concat(), save.concat());
    let groups = run(&[&source])[0].pressed("keysave")[0].groups.clone();
    assert_eq!(groups.iter().map(Vec::len).collect::<Vec<_>>(), [5, 5, 5]);
    let sets = written(&groups, &[("on", 1), ("hat", 1), ("coat", 3), ("shoes", 2)]);
    assert_eq!(sets, [(String::from("savedcoat"), 3.0), (String::from("savedhat"), 1.0), (String::from("savedshoes"), 2.0)]);
}

#[test]
fn a_key_whose_condition_reads_what_its_inis_overrides_set_asks_what_is_on_screen() {
    let source = r"
[Constants]
global $object_detected = 0
global persist $hat = 0

[Present]
post $object_detected = 0

[KeyHat]
condition = $object_detected
key = 1
type = cycle
$hat = 0,1

[KeyCoat]
condition = $hat == 1
key = 2
type = cycle
$hat = 0,1

[TextureOverrideBody]
hash = 12345678
$object_detected = 1
if $hat == 1
    drawindexed = 3, 0, 0
endif

[TextureOverrideReset]
hash = 87654321
$hat = 0
";
    let read = run(&[source]);
    let asks = |key: &str| read[0].pressed(key).iter().all(|p| p.on_screen);
    assert_eq!((asks("keyhat"), asks("keycoat")), (true, false));
    let cape = "[Constants]
global $seen = 0
global persist $hat = 0
global persist $cape = 0
[Present]
post $seen = 0
[KeyCape]
condition = $seen == 1
key = 1
type = cycle
$cape = 0,1
[KeyHat]
key = 2
type = cycle
$hat = 0,1
[TextureOverrideHat]
hash = 12345678
handling = skip
if DRAW_TYPE == 1
    draw = 6, 0
    if $hat == 1
        $seen = 1
    endif
endif
";
    let open = |hat: i32| *run(&[cape])[0].pressed("keycape")[0].guard.at_state(&state(&[("hat", hat), ("seen", 0)]));
    assert_eq!([open(0), open(1)], [true, true]);
}

#[test]
fn a_key_running_a_list_another_ini_holds_writes_what_that_list_writes_at_every_position_and_one_nothing_holds_runs_nothing() {
    let mine = "namespace = Mine\n[KeyArm]\nkey = 1\ntype = cycle\n$hat = 0,1\nrun = CommandList\\Theirs\\Flip\n[KeyGone]\nkey = 2\nrun = CommandList\\Nobody\\Gone\n";
    let theirs = "namespace = Theirs\n[Constants]\nglobal $arm = 0\n[CommandListFlip]\nif $arm == 0\n    $arm = 1\nelse\n    $arm = 0\nendif\n";
    let programs = Program::read_beside(&[], &[("mine.ini", mine), ("theirs.ini", theirs)]);
    let inputs = inputs(&kinds(&LOADER, &programs.iter().collect::<Vec<_>>()), &Scene::at_rest(&LOADER));
    let read = xxmi_eval::load_set::read(&LOADER, &programs, &inputs, &Default::default()).found;
    let arm = |position: usize, arm: i32| {
        let sets = written(&read[0].pressed("keyarm")[position].groups, &[(r"\theirs\arm", arm)]);
        sets.into_iter().find(|(name, _)| name == r"\theirs\arm").map(|(_, value)| value)
    };
    assert_eq!([arm(0, 0), arm(0, 1), arm(1, 0), arm(1, 1)], [Some(1.0), Some(0.0), Some(1.0), Some(0.0)]);
    assert!(!read[0].pressed("keygone")[0].runs);
}

#[test]
fn a_key_whose_variable_present_resets_under_its_own_test_wears_what_present_then_writes_and_one_reset_deeper_none() {
    let source = r"
[Constants]
global persist $hat = 1
global persist $coat = 0
global persist $preset = 1
global persist $plain = 0
global persist $help = 0
global $click = 0
global $skirt = 0

[KeyPreset]
key = 1
type = cycle
$preset = 0,1

[KeyPlain]
key = 2
type = cycle
$plain = 0,1

[KeyHat]
key = 4
type = cycle
$hat = 0,1

[KeyCoat]
key = 5
type = cycle
$coat = 0,1

[KeyForce]
key = 6
$preset = 0
run = CommandListForce

[CommandListForce]
post $preset = 1

[KeyHelp]
key = 3
type = cycle
$help = 0,1

[Present]
$plain = 0
if $preset == 1
    $hat = 0
    $coat = 1
    $skirt = 1
    $preset = 0
endif
if $help == 1
    if $click == 1
        $help = 0
    endif
endif

[TextureOverrideBody]
hash = 12345678
if $hat + $coat + $plain + $help + $skirt == 1
    drawindexed = 3, 0, 0
endif
";
    let read = run(&[source]);
    let preset = read[0].pressed("keypreset");
    let at_rest = [("hat", 1), ("coat", 0), ("preset", 0), ("plain", 0)];
    let mut worn = written(&preset[1].groups, &at_rest);
    worn.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(worn, [("coat".to_string(), 1.0), ("hat".to_string(), 0.0), ("preset".to_string(), 0.0), ("skirt".to_string(), 1.0)]);
    assert_eq!(written(&preset[0].groups, &at_rest), [("preset".to_string(), 0.0)]);
    assert!(written(&read[0].pressed("keyforce")[0].groups, &at_rest).contains(&("hat".to_string(), 0.0)));
    assert!(!read[0].pressed("keyplain").iter().chain(read[0].pressed("keyhelp")).any(|p| p.runs));
}

fn written(groups: &[Vec<Piece>], at: &[(&str, i32)]) -> Vec<(String, f64)> {
    groups.iter().flat_map(|group| group.iter().find(|p| *p.when.at_state(&state(at))).map(|p| p.sets.clone()).unwrap()).collect()
}

#[test]
fn a_key_whose_condition_reads_a_copy_of_what_an_override_sets_asks_what_is_on_screen() {
    let source = "[Constants]\nglobal $body_seen = 0\nglobal persist $hat = 0\n[Present]\n$\\part\\seen = $body_seen\npost $body_seen = 0\n[KeyHat]\ncondition = $\\part\\seen == 1\nkey = 1\ntype = cycle\n$hat = 0,1\n[TextureOverrideBody]\nhash = 12345678\n$body_seen = 1\nif $hat == 1\n    drawindexed = 3, 0, 0\nendif\n";
    let part = "namespace = part\n[Constants]\nglobal $seen = 0\n";
    assert!(run(&[source, part])[0].pressed("keyhat").iter().all(|p| p.on_screen));
}

#[test]
fn a_key_gated_on_what_the_frame_sets_two_ways_is_open_wherever_its_switches_are() {
    let source = r"
[Constants]
global $ready = 0
global $saw = 0
global $streak = 0
global $once = 0
global persist $hat = 0
global $shown = 0
global $gate = 0

[Present]
local $seen = $saw
$saw = 0
$ready = 0
if $seen
    $once = 1
    $streak = $streak + 1
    if $streak >= 2
        $ready = 1
    endif
else
    $streak = 0
endif
$once = 1
if $hat == 1
    $shown = 1
else
    $shown = 0
endif
$gate = 0
if $hat == 1
    $gate = 1
else if $ready
    $gate = 2
endif

[TextureOverrideBody]
hash = 12345678
if ps-t0->format == 99
    $saw = 1
endif
if $hat == 1
    drawindexed = 3, 0, 0
endif

[KeyHat]
condition = $ready && $hat != 2
key = 1
type = cycle
$hat = 0,1,2

[KeyFirst]
condition = $once == 0
key = 2
type = cycle
$hat = 0,1

[KeyShown]
condition = $shown == 1
key = 3
type = cycle
$hat = 0,1

[KeyGate]
condition = $gate == 1
key = 5
type = cycle
$hat = 0,1

[KeyCounted]
condition = $streak >= 2
key = 4
type = cycle
$hat = 0,1
";
    let read = run(&[source]);
    let open = |key: &str, hat: i32| *read[0].pressed(key)[0].guard.at_state(&state(&[("hat", hat)]));
    assert_eq!([open("keyhat", 0), open("keyhat", 2)], [true, false]);
    assert_eq!([open("keyfirst", 0), open("keyfirst", 1)], [false, false], "a gate the frame sets one way is read as it rests");
    assert_eq!([open("keyshown", 0), open("keyshown", 1)], [false, true], "one a switch decides is that switch");
    assert_eq!([open("keygate", 0), open("keygate", 1)], [false, true], "one the frame sets that rests on a switch is read as it rests");
    assert_eq!([open("keycounted", 0), open("keycounted", 1)], [false, false], "a counter is read as it rests");
}

#[test]
fn a_key_s_list_writes_nothing_a_part_wrote_under_the_test_it_makes() {
    let read = run(&["
[Constants]
global $n = 0
global $f = 0
global $u = 0
global $g = 0
[KeyKept]
key = 1
run = CommandListKept
[CommandListKept]
if $u == 1
    $g = $f
endif
[TextureOverrideFirst]
hash = 11111111
match_first_index = 0
match_index_count = 3
$u = time
if $u == 1
    $f = 1
else
    $f = 2
endif
$n = 1
[TextureOverrideLast]
hash = 11111111
match_first_index = 3
match_index_count = 3
$f = 0
"]);
    let wrote: Vec<&str> = read[0].pressed("keykept")[0].before.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(wrote, ["g"]);
}
