// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What presses and clicks leave, held to each other: one rule runs both.

use std::collections::{BTreeMap, BTreeSet};

use clef::{Click, Clicked, Ini, Key, Mod, Pressed, Presses, Silent, State, Whole};
use xxmi_frameworks::WWMI;
use xxmi_logic::expr::Value;

const A: &str = r"Mods\One\a.ini";
const B: &str = r"Mods\One\B.ini";

fn vk(name: &str) -> Key {
    Key::bare(key_chord::named(name).unwrap())
}

fn asked(texts: &[(&str, &str)], inis: &[&str], chords: &[&str], guarding: &[&str]) -> Presses {
    let of = Mod::open(&WWMI, texts.iter().map(|(at, text)| Ini::own(*at, text)).collect()).unwrap();
    let guarding = guarding.iter().map(|name| name.to_string()).collect();
    of.ask(&Pressed { inis, runs: &[chords.iter().map(|chord| vk(chord)).collect()], guarding: &guarding }, &Silent).unwrap().said
}

fn run(text: &str, chords: &[&str], guarding: &[&str]) -> Vec<State> {
    let Presses { start, runs } = asked(&[(A, text)], &[A], chords, guarding);
    std::iter::once(start).chain(runs.into_iter().next().unwrap()).collect()
}

fn each(states: &[State], name: &str) -> Vec<f64> {
    states.iter().map(|state| state.values[name]).collect()
}

#[test]
fn a_press_and_a_click_of_the_keys_on_the_left_button_leave_the_same_whichever_order_their_inis_are_asked_in() {
    let a = "namespace = x\n[Constants]\nglobal $tail = 0\nglobal $seen = 0\n$tail = 1\n[KeyB]\nkey = VK_LBUTTON\n$tail = 2\nrun = CommandListSee\n[KeyA]\nkey = VK_LBUTTON\n$tail = 3\n[CommandListSee]\n$seen = $tail\n";
    let b = "[Constants]\n$\\x\\tail = 4\n";
    let texts = [(A, a), (B, b)];
    let of = Mod::open(&WWMI, texts.iter().map(|(at, text)| Ini::own(*at, text)).collect()).unwrap();
    for inis in [[A, B], [B, A]] {
        let pressed = asked(&texts, &inis, &["LBUTTON"], &[]);
        let clicks = [Click { pinned: &BTreeMap::new(), places: &[(0.5, 0.5)] }];
        let clicked = of.ask(&Clicked { inis: &inis, clicks: &clicks }, &Silent).unwrap().said.remove(0).unwrap();
        let at = inis.iter().position(|ini| *ini == A).unwrap();
        for (state, side) in [&pressed.start, &pressed.runs[0][0]].into_iter().zip(&clicked) {
            for name in [r"\x\tail", r"\x\seen"] {
                assert_eq!(side[at][name], Value::Num(state.values[name]), "{name} of {inis:?}");
            }
        }
        assert_eq!(pressed.start.values[r"\x\tail"], 4.0, "B.ini is loaded last");
        assert_eq!(pressed.runs[0][0].values[r"\x\tail"], 2.0, "KeyB is looked at last");
        assert_eq!(pressed.runs[0][0].values[r"\x\seen"], 4.0, "no list of the frame sees what the keys set");
        assert_eq!(pressed.runs[0][0].stepped[r"\x\tail"], 2);
    }
}

#[test]
fn an_ini_asked_twice_steps_its_keys_once() {
    let text = "[Constants]\nglobal $hair = 0\n[KeyHair]\nkey = H\ntype = cycle\n$hair = 0,1,2\nrun = CommandListA\n[CommandListA]\n";
    let pressed = asked(&[(A, text)], &[A, A], &["H"], &[]);
    assert_eq!((pressed.runs[0][0].values["hair"], pressed.runs[0][0].stepped["hair"]), (1.0, 1));
}

#[test]
fn a_toggle_let_go_puts_back_its_own_values_alone_and_only_then_runs_its_post_lines_which_still_see_them() {
    let text = "[Constants]\nglobal $a = 0\nglobal $listed = 0\nglobal $saw = 9\n[KeyT]\nkey = T\ntype = toggle\n$a = 1\nrun = CommandListT\n[CommandListT]\n$listed = $listed + 1\npost $saw = $a\n";
    let states = run(text, &["T", "T", "T"], &[]);
    assert_eq!(each(&states, "a"), [0.0, 1.0, 0.0, 1.0]);
    assert_eq!(each(&states, "listed"), [0.0, 1.0, 1.0, 2.0]);
    assert_eq!(each(&states, "saw"), [9.0, 9.0, 1.0, 1.0]);
}

#[test]
fn a_toggle_whose_condition_a_clock_decides_may_not_have_let_go() {
    let unsaid = |text: &str, chords: &[&str]| run(text, chords, &["c"]).last().is_some_and(|state| state.unsaid.contains("x"));
    let clock = "[Constants]\nglobal $x = 0\nglobal $c = 0\n[KeyT]\nkey = T\ntype = toggle\ncondition = $c < 3\n$x = 1\n[KeyC]\nkey = C\nrun = CommandListC\n[CommandListC]\npost $c = time\n";
    assert!(unsaid(clock, &["T", "C", "T"]));
    let two = format!("{clock}[KeyU]\nkey = U\ntype = toggle\n$x = 2\n");
    assert!(unsaid(&two, &["T", "U", "C", "T", "U"]), "what the other toggle puts back hangs on whether this one let go");
}

#[test]
fn two_toggles_of_one_variable_let_go_in_the_order_they_were_pressed_leave_what_it_was_before_both() {
    let text = "[Constants]\nglobal $a = 5\n[KeyOne]\nkey = 1\ntype = toggle\n$a = 1\n[KeyTwo]\nkey = 2\ntype = toggle\n$a = 2\n";
    assert_eq!(each(&run(text, &["1", "2", "1", "2"], &[]), "a"), [5.0, 1.0, 2.0, 5.0, 5.0]);
}

#[test]
fn a_position_whose_condition_fails_is_stepped_to_and_not_applied_and_a_fraction_is_tested_whole() {
    let text = "[Constants]\nglobal $hair = 0\nglobal $size = 0.5\n[KeyHair]\nkey = H\ntype = cycle\nsmart = false\n$hair = 1,2,3\ncondition = $size < 0.6,$size > 0.6,$size > 0.4\n";
    assert_eq!(each(&run(text, &["H", "H", "H"], &["size"]), "hair"), [0.0, 1.0, 1.0, 3.0]);
    assert_eq!(each(&run(text, &["H", "H", "H"], &[]), "hair"), [0.0, 1.0, 2.0, 3.0], "guards that are not held to are met");
}

#[test]
fn a_value_a_clock_gives_is_unsaid_and_so_is_what_a_key_only_it_guards_may_have_set() {
    let text = "[Constants]\nglobal $a = 0\nglobal $b = 0\nglobal $c = 0\n[KeyA]\nkey = 1\nrun = CommandListA\n[CommandListA]\npost $a = time\n[KeyB]\nkey = 2\ncondition = $a > 3\n$b = 1\n[KeyC]\nkey = 3\n$c = 1\n";
    let states = run(text, &["1", "2", "3"], &["a"]);
    let unsaid: Vec<Vec<&str>> = states.iter().map(|state| state.unsaid.iter().map(String::as_str).collect()).collect();
    assert_eq!(unsaid, [vec![], vec!["a"], vec!["a", "b"], vec!["a", "b"]]);
    assert_eq!(states[3].values, BTreeMap::from([(String::from("c"), 1.0)]));
}

#[test]
fn a_mod_that_counts_its_frames_for_ever_rests_all_the_same_with_the_count_unsaid() {
    let text = "[Constants]\nglobal $frames = 0\nglobal $hat = 0\nglobal $bow = 0\n[KeyHat]\nkey = H\ntype = cycle\n$hat = 0,1\nrun = CommandListHat\n[CommandListHat]\nif $frames == 2\n    $bow = 5\nendif\n[Present]\n$frames = $frames + 1\n";
    let states = run(text, &["H", "H"], &[]);
    assert_eq!(each(&states, "hat"), [0.0, 1.0, 0.0]);
    assert_eq!(states.iter().map(|state| (state.unsaid.contains("frames"), state.unsaid.contains("bow"))).collect::<Vec<_>>(), [(true, false), (true, true), (true, true)]);
}

#[test]
fn a_key_present_puts_back_is_pressed_from_there_and_what_it_sets_off_stands() {
    let text = "[Constants]\nglobal persist $hat = 1\nglobal persist $preset = 1\n[KeyPreset]\nkey = 1\ntype = cycle\n$preset = 0,1\n[KeyHat]\nkey = 2\ntype = cycle\n$hat = 0,1\n[Present]\nif $preset == 1\n    $hat = 0\n    $preset = 0\nendif\n";
    let states = run(text, &["2", "1", "2"], &[]);
    assert_eq!((each(&states, "hat"), each(&states, "preset")), (vec![0.0, 1.0, 0.0, 1.0], vec![0.0; 4]));
}

#[test]
fn separately_opened_inis_run_as_one_load_set_and_what_none_of_them_declares_is_unsaid() {
    let a = "namespace = x\n[Constants]\nglobal $tail = 0\nglobal $hair = 0\n[KeyHair]\nkey = H\ntype = cycle\n$hair = 0,1,2\n$tail = 0,1,2\n";
    let b = "[Constants]\nglobal $hat = 0\nglobal $shoe = 0\n[KeyHair]\nkey = H\ntype = cycle\n$hat = 0,1,2\n$\\x\\tail = 0,1,2\n[KeyShoe]\nkey = S\ntype = cycle\n$shoe = 0,1\n";
    let open = |at: &str, text: &str| Mod::open(&WWMI, vec![Ini::own(at, text), Ini::lent(r"Mods\Tail\t.ini", a)]).unwrap().interactive(&Whole { inis: &[at] }, &Silent, None).unwrap().1.remove(0);
    let (a, b) = (open(A, a), open(B, b));
    let mut sequence = clef::Sequence::start(&[&b, &a]).unwrap();
    let state = sequence.press(vk("H"), &BTreeSet::new()).unwrap();
    assert_eq!(["hat", r"\x\hair", r"\x\tail"].map(|name| (state.values[name], state.stepped[name])), [(1.0, 1), (0.0, 1), (0.0, 2)], "the second key finds the first's values, which are none of its own");
    let mut alone = clef::Sequence::start(&[&b]).unwrap();
    alone.press(vk("H"), &BTreeSet::new()).unwrap();
    let state = alone.press(vk("S"), &BTreeSet::new()).unwrap();
    assert_eq!((state.values["shoe"], state.unsaid.iter().map(String::as_str).collect::<Vec<_>>()), (1.0, vec![r"\x\tail", "hat"]));
}

#[test]
fn what_a_toggle_s_list_does_as_it_lets_go_is_named_and_not_said_of_the_press() {
    let taken = |kind: &str| {
        let text = format!("[Constants]\nglobal persist $a = 0\nglobal $saw = 0\n[KeyT]\nkey = T\ntype = {kind}\n$a = 1\nrun = CommandListT\n[CommandListT]\npost $saw = 1\n[Present]\nif $saw == 1 && $a == 1\n$a = $a\nendif\n");
        let of = Mod::open(&WWMI, vec![Ini::own(A, &text)]).unwrap();
        let read = of.ask(&Whole { inis: &[A] }, &Silent).unwrap().said;
        let press = &read.keys[0]["keyt"][0];
        (press.groups.iter().flatten().any(|(_, sets)| sets.iter().any(|(name, _)| name == "saw")), press.unsaid.clone())
    };
    assert_eq!([taken("cycle"), taken("hold"), taken("toggle")], [(true, Vec::new()), (true, Vec::new()), (false, vec![String::from("saw")])]);
}

#[test]
fn a_list_of_an_ini_not_asked_leaves_unsaid_what_its_test_decides_in_a_part_of_one_asked() {
    let a = "namespace = x\n[Constants]\nglobal $hair = 0\n[KeyHair]\nkey = H\ntype = cycle\ncondition = $\\y\\seen < 2\n$hair = 0,1\n[TextureOverrideHair]\nhash = 1234abcd\nmatch_first_index = 0\nmatch_index_count = 60\nif ps-t0->format == 98\nrun = CommandList\\y\\See\nendif\n";
    let b = "namespace = y\n[Constants]\nglobal $seen = 0\n[CommandListSee]\nif ps-t2->format == 98 && ps-cb1 == 3\n$seen = 1\nendif\n";
    let state = asked(&[(A, a), (B, b)], &[A], &["H"], &[]).runs.remove(0).remove(0);
    assert_eq!((state.values, state.unsaid), (BTreeMap::from([(String::from(r"\x\hair"), 1.0)]), BTreeSet::from([String::from(r"\y\seen")])));
}

#[test]
fn a_held_key_lets_go_after_an_ini_with_more_parts_than_its_own_was_the_last_to_run() {
    let steps = "post $let = $let + 1\n".repeat(100);
    let a = format!("namespace = x\n[Constants]\nglobal $let = 0\nglobal $worn = 0\n[KeyM]\nkey = M\ntype = hold\nrun = CommandListM\n[CommandListM]\n{steps}");
    let parts: String = (0..20).map(|part| format!("[TextureOverride{part}]\nhash = 1234abcd\nmatch_first_index = {part}\n$\\x\\worn = 1\n")).collect();
    let pressed = asked(&[(A, &a), (B, &format!("{parts}[Present]\n$\\x\\worn = 0\n"))], &[A], &["M", "M"], &[]);
    assert_eq!(each(&pressed.runs[0], r"\x\let"), [100.0, 200.0]);
}
