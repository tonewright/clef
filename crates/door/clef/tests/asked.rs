// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeMap, BTreeSet};

use clef::{Click, Clicked, Draws, Held, Ini, Key, Mod, Pressed, Question, Refused, Reply, Replying, Shape, Silent, Texture, Whole};
use xxmi_frameworks::WWMI;

const BODY: &str = r"Mods\A\z\body.ini";
const MENU: &str = r"Mods\A\a\menu.ini";

const PART: &str = "namespace = m
[Constants]
global persist $top = 0
global persist $hat = 1
[KeyHat]
key = H
type = cycle
$hat = 0,1
[TextureOverrideComponent0]
hash = c4df4691
match_first_index = 0
match_index_count = 30
if $top == 1
    drawindexed = 10, 0, 0
endif
if $hat == 1
    drawindexed = 20, 10, 0
endif
";

const CLICKS: &str = "namespace = menu
[Constants]
global $clicked = 0
[KeyClick]
key = VK_LBUTTON
type = hold
$clicked = 1
[Present]
if $clicked == 1
    if cursor_x > 0.1 && cursor_x < 0.2
        $\\m\\top = 1 - $\\m\\top
    endif
endif
";

fn both() -> Mod {
    Mod::open(&WWMI, vec![Ini::own(BODY, PART), Ini::own(MENU, CLICKS)]).unwrap()
}

#[test]
fn inis_asked_together_answer_in_the_order_asked_and_one_asked_alone_is_read_beside_the_rest() {
    let of = both();
    let whole = of.ask(&Whole { inis: &[BODY, MENU] }, &Silent).unwrap().said;
    assert_eq!(whole.menus.iter().map(|menu| menu.buttons.len()).collect::<Vec<_>>(), [0, 1]);
    let alone = of.ask(&Whole { inis: &[BODY] }, &Silent).unwrap().said;
    assert_eq!(alone.draws, [whole.draws[0].clone()]);
    let sources = of.sources(&[BODY, &MENU.to_lowercase(), BODY]).unwrap();
    assert_eq!(sources.iter().map(|ini| ini.path.as_str()).collect::<Vec<_>>(), [BODY, MENU, BODY]);
    let twice = of.ask(&Draws { inis: &[BODY, MENU, BODY] }, &Silent).unwrap().said;
    assert_eq!(twice, [&whole.draws[0], &whole.draws[1], &whole.draws[0]].map(Clone::clone));
    assert_eq!(of.ask(&Draws { inis: &[BODY] }, &Silent).unwrap().said, alone.draws);
}

#[test]
fn an_ask_naming_an_ini_that_is_not_the_mod_s_own_is_refused_by_its_path() {
    let of = Mod::open(&WWMI, vec![Ini::own(BODY, PART), Ini::lent(MENU, CLICKS)]).unwrap();
    assert_eq!(of.sources(&[BODY, MENU]).unwrap_err(), Refused::NotHere(String::from(MENU)));
    assert_eq!(of.ask(&Whole { inis: &[BODY, MENU] }, &Silent).unwrap_err(), Refused::NotHere(String::from(MENU)));
}

#[test]
fn a_call_is_drawn_at_the_values_held() {
    let of = both();
    let states = [BTreeMap::new(), BTreeMap::from([(String::from(r"\m\top"), 1.0)]), BTreeMap::from([(String::from(r"\m\hat"), 0.0)])];
    assert_eq!(of.ask(&Held { ini: BODY, states: &states }, &Silent).unwrap().said, [BTreeSet::from([1]), BTreeSet::from([0, 1]), BTreeSet::new()]);
    assert_eq!(of.ask(&Shape { ini: BODY }, &Silent).unwrap().said.calls.iter().map(|call| call.count).collect::<Vec<_>>(), [10, 20]);
}

#[test]
fn a_mod_s_inis_are_handed_back_in_the_order_they_are_named_and_as_they_were_given() {
    let of = both();
    let texts = |paths: &[&str]| of.sources(paths).unwrap().into_iter().map(|ini| (ini.path.clone(), ini.text.clone())).collect::<Vec<_>>();
    let [body, menu] = [(BODY, PART), (MENU, CLICKS)].map(|(path, text)| (path.to_string(), text.to_string()));
    assert_eq!([texts(&[BODY, MENU]), texts(&[&MENU.to_uppercase(), BODY])], [vec![body.clone(), menu.clone()], vec![menu, body]]);
}

#[test]
fn a_click_and_a_run_of_presses_say_what_they_leave() {
    let (of, inis) = (both(), [BODY, MENU]);
    let clicks = [Click { pinned: &BTreeMap::new(), places: &[(0.15, 0.5)] }, Click { pinned: &BTreeMap::new(), places: &[(0.5, 0.5)] }];
    let clicked = of.ask(&Clicked { inis: &inis, clicks: &clicks }, &Silent).unwrap().said;
    let parts: Vec<_> = inis.iter().map(|ini| of.interactive(&clef::Whole { inis: &[*ini] }, &Silent, None).unwrap().1.remove(0)).collect();
    let joined = clef::clicks(&parts.iter().collect::<Vec<_>>(), &clicks).unwrap();
    assert_eq!(joined, clicked);
    let top = |[before, after]: &[Vec<BTreeMap<String, xxmi_logic::expr::Value>>; 2]| [before, after].map(|at| at[0].iter().find(|(name, _)| name.ends_with("top")).map(|(_, value)| *value));
    let number = |n: f64| Some(xxmi_logic::expr::Value::Num(n));
    assert_eq!(clicked.iter().map(|run| run.as_ref().map(top)).collect::<Vec<_>>(), [Some([number(0.0), number(1.0)]), Some([number(0.0), number(0.0)])]);
    let run = vec![Key::bare(u32::from(b'H')); 2];
    let pressed = of.ask(&Pressed { inis: &inis, runs: &[run], guarding: &BTreeSet::new() }, &Silent).unwrap().said;
    let hat = |state: &clef::State| state.values.iter().find(|(name, _)| name.ends_with("hat")).map(|(_, value)| *value);
    assert_eq!((hat(&pressed.start), pressed.runs[0].iter().map(hat).collect::<Vec<_>>()), (Some(1.0), vec![Some(0.0), Some(1.0)]));
}

const TESTED: &str = "[Constants]
global persist $page = 0
global persist $shade = 0
global persist $wet = 0
global $clicked = 0
[KeyClick]
key = VK_LBUTTON
type = hold
$clicked = 1
[KeyWet]
key = W
condition = $shade == 0 && $page == 0
type = cycle
$wet = 0,1
[Present]
if $clicked == 1 && cursor_x < 0.2
    $shade = 1 - $shade
endif
if $clicked == 1 && cursor_x > 0.8
    $page = 1 - $page
endif
[TextureOverrideSkin]
hash = 0000000b
filter_index = 7
match_priority = 0
[TextureOverrideComponent0]
hash = c4df4691
match_first_index = 0
match_index_count = 30
if ps-t1 == 7 && $wet == 1
    drawindexed = 10, 0, 0
endif
if ps-t2->format == 98
    drawindexed = 20, 10, 0
endif
";

#[test]
fn an_answer_rests_on_the_questions_its_tests_ask_and_on_the_same_ones_at_any_number_of_hands() {
    let world = Replying(|question: &Question| match question {
        Question::Texture { .. } => Reply::Texture(Texture { binds: true, shifted: false, format: Some(98) }),
        Question::Tagged { hash, .. } => Reply::Is(*hash == 0xb),
        _ => Reply::Unknown,
    });
    let read = |hands: usize| {
        let of = Mod::open(&WWMI, vec![Ini::own(BODY, TESTED)]).unwrap();
        let answer = on_hands(hands, || of.ask(&Whole { inis: &[BODY] }, &world).unwrap());
        (format!("{:?}", answer.said.draws), answer.asked)
    };
    let (alone, many) = (read(1), read(6));
    assert_eq!(alone, many);
    let part = (Some(0), Some(30));
    assert!([Question::Tagged { part, register: 1, hash: 0xb }, Question::Texture { part, register: 2 }].iter().all(|question| alone.1.contains_key(question)), "{:?}", alone.1);
    assert!(!alone.1.keys().any(|question| matches!(question, Question::Bytes { .. } | Question::Target { .. } | Question::Holds { .. })), "{:?}", alone.1);
}

#[test]
fn presses_rest_on_what_the_game_replies_now_whatever_the_whole_was_asked_under() {
    let of = Mod::open(&WWMI, vec![Ini::own(BODY, TESTED)]).unwrap();
    let knowing = |format| Replying(move |question: &Question| match question {
        Question::Texture { .. } => Reply::Texture(Texture { binds: true, shifted: false, format: Some(format) }),
        _ => Reply::Unknown,
    });
    let whole = |format| of.ask(&Whole { inis: &[BODY] }, &knowing(format)).unwrap().asked;
    let pressed = |format| of.ask(&Pressed { inis: &[BODY], runs: &[], guarding: &BTreeSet::new() }, &knowing(format)).unwrap().asked;
    let known = whole(98);
    assert_eq!([pressed(98), pressed(71)], [known.clone(), whole(71)]);
    assert_ne!(known, pressed(71));
}

fn on_hands<T>(count: usize, read: impl FnOnce() -> T) -> T {
    side_by_side::Hands::of(count).lend(read)
}

#[test]
fn a_probe_tests_the_original_constant_without_editing_the_source() {
    let source = "[Constants]\nglobal $gate = 0\n[TextureOverrideComponent0]\nhash = 12345678\nif $gate == 1\ndrawindexed = 3, 0, 0\nendif\n";
    let opened = Mod::open(&WWMI, vec![Ini::own(BODY, source)]).unwrap();
    let result = opened.with_probes(&[BODY], |probes| {
        let probe = &probes[0];
        (probe.declared("gate"), probe.draws(None), probe.draws(Some(("gate", 1))))
    }).unwrap();
    assert_eq!(result, (Some(0.0), false, true));
}

#[test]
fn a_probe_tells_a_part_by_what_its_section_claims_whatever_it_is_called_and_a_call_of_nothing_draws_nothing() {
    let draws = |name: &str, drawn: &str| {
        let source = format!("[TextureOverride{name}]\nhash = 12345678\nmatch_first_index = 0\nmatch_index_count = 30\nhandling = skip\ndrawindexed = {drawn}\n");
        let of = Mod::open(&WWMI, vec![Ini::own(BODY, &source)]).unwrap();
        of.with_probes(&[BODY], |probes| (probes[0].has_calls(), probes[0].draws(None))).unwrap()
    };
    assert_eq!(["30, 0, 0", "auto", "0, 0, 0"].map(|drawn| draws("Component0", drawn)), [(true, true), (true, true), (true, false)]);
    assert_eq!(draws("Body", "30, 0, 0"), (true, true));
}

#[test]
fn a_key_asked_alone_is_guarded_by_what_another_ini_declares_as_beside_it() {
    let hat = "namespace = m\n[KeyHat]\ncondition = $open == 1\nkey = H\ntype = cycle\n$hat = 0,1\n[Constants]\nglobal persist $hat = 0\n";
    let open = "namespace = m\n[Constants]\nglobal persist $open = 0\n[KeyOpen]\nkey = O\ntype = cycle\n$open = 0,1\n";
    let of = Mod::open(&WWMI, vec![Ini::own(BODY, hat), Ini::own(MENU, open)]).unwrap();
    let read = |inis: &[&str]| of.ask(&Whole { inis }, &Silent).unwrap().said.keys;
    let (together, alone) = (read(&[BODY, MENU]), read(&[BODY]));
    assert!(together[0].contains_key("keyhat"));
    assert_eq!(alone[0], together[0]);
}
