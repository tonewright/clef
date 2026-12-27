// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use clef::{Draws, Ini, Mod, Question, Refused, Reply, Replying, Silent, Texture, Whole};
use xxmi_frameworks::WWMI;

const HERE: &str = r"Mods\A\mod.ini";
const OTHER: &str = r"Mods\A\b\other.ini";
const PLAIN: &str = "[TextureOverrideComponent1]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 9\nif $hat == 1\ndrawindexed = 9, 0, 0\nendif\n";

fn part(body: &str) -> String {
    format!("[Constants]\nglobal $hat = 0\nglobal $n = 0\n[KeyHat]\nkey = H\ntype = cycle\n$hat = 0,1\n[TextureOverrideComponent0]\nhash = aabbccdd\nmatch_first_index = 0\nmatch_index_count = 30\n{body}\n")
}

fn asked(ini: &str) -> Result<clef::Read, Refused> {
    Mod::open(&WWMI, vec![Ini::own(HERE, ini)])?.ask(&Whole { inis: &[HERE] }, &Silent).map(|answer| answer.said)
}

fn nested(levels: usize) -> String {
    part(&format!("{}drawindexed = 3, 0, 0\n{}", "if $hat == 1\n".repeat(levels), "endif\n".repeat(levels)))
}

#[test]
fn a_mod_asking_more_work_than_is_done_for_one_is_refused() {
    let joined = |count: usize, with: &str| part(&format!("if {}\ndrawindexed = 3, 0, 0\nendif", vec!["$hat"; count].join(with)));
    let lists = |runs: usize, last: usize| format!("run = CommandList0\n{}[CommandList{last}]\n$hat = 1", (0..last).map(|i| format!("[CommandList{i}]\n{}", format!("run = CommandList{}\n", i + 1).repeat(runs))).collect::<String>());
    let arms: String = (0..2000).map(|i| format!("else if $hat == {i}\n$hat = 1\n")).collect();
    let deep = [nested(2000), joined(2000, " && "), joined(20_000, " + "), part(&format!("if {}$hat\nendif", "!".repeat(2000))), part(&format!("if $hat == 5\n{arms}endif")), part(&lists(9, 14)), part(&lists(1, 17))];
    for (at, ini) in deep.iter().enumerate() {
        assert_eq!(asked(ini).err(), Some(Refused::TooLarge), "{at}");
    }
}

#[test]
fn a_mod_whose_parts_pair_with_or_ask_of_more_than_is_held_is_refused() {
    let many = |count: usize, text: &dyn Fn(usize) -> String| (0..count).map(text).collect::<String>();
    let pairs = many(1000, &|i| format!("[TextureOverrideA{i}]\nhash = aabbccdd\nmatch_first_index = {i}\nmatch_index_count = 3\n[TextureOverrideZ{i}]\nhash = aabbccdd\ndrawindexed = auto\n"));
    let parts = many(200, &|i| format!("[TextureOverrideP{i}]\nhash = 11111111\nmatch_first_index = {i}\nmatch_index_count = 3\ndrawindexed = 3, 0, 0\n"));
    let tests = many(64, &|i| format!("if ps-t{i} == 7\n$x = 1\nendif\n"));
    let tags = many(200, &|i| format!("[TextureOverrideT{i}]\nhash = {:08x}\nfilter_index = 7\n", 0x2000_0000 + i));
    for ini in [pairs, format!("[Constants]\nglobal $x = 0\n[Present]\n{tests}{parts}{tags}")] {
        assert_eq!(asked(&ini).err(), Some(Refused::TooLarge));
    }
}

#[test]
fn lists_run_from_each_other_are_followed_across_inis_to_the_depth_limit_past_which_the_mod_is_refused() {
    let chain = |last: usize| {
        let list = |i: usize| if i == last { format!("[CommandList{i}]\n$hat = 1\n") } else { format!("[CommandList{i}]\nrun = CommandList\\{}\\{}\n", ["a", "b"][(i + 1) % 2], i + 1) };
        let ini = |at: usize| format!("namespace = {}\n[Constants]\nglobal $hat = 0\n{}", ["a", "b"][at], (0..=last).filter(|i| i % 2 == at).map(list).collect::<String>());
        Mod::open(&WWMI, vec![Ini::own(HERE, &format!("{}[Present]\nrun = CommandList0\n", ini(0))), Ini::own(OTHER, &ini(1))]).err()
    };
    assert_eq!((chain(15), chain(16)), (None, Some(Refused::TooLarge)));
    assert!(asked("[CommandListTurn]\n$n = $n + 1\nrun = CommandListTurn\n[Present]\nrun = CommandListTurn\n").is_ok());
    let ring = |first: bool| {
        let lists: String = (0..13).map(|i| if i == 12 { String::from("[CommandListC12]\ndrawindexed = 3, 0, 0\n") } else { format!("[CommandListC{i}]\nrun = CommandListC{}\n", i + 1) }).collect();
        let (a, b) = ("[CommandListA]\nrun = CommandListB\nrun = CommandListC0\n", "[CommandListB]\nrun = CommandListA\n[CommandListD]\nrun = CommandListE\n[CommandListE]\nrun = CommandListB\n");
        let part = "[TextureOverrideP]\nhash = 11111111\nmatch_first_index = 0\nmatch_index_count = 3\nrun = CommandListD\n";
        asked(&if first { format!("{part}{b}{a}{lists}") } else { format!("{a}{b}{lists}{part}") }).err()
    };
    assert_eq!([ring(true), ring(false)], [const { Some(Refused::TooLarge) }; 2], "lists that run each other nest as deep whichever is written first");
}

#[test]
fn an_ini_nested_nearly_as_deep_as_is_followed_is_answered_on_a_thread_of_little_stack() {
    let run = || asked(&nested(500)).map(|read| read.draws[0].calls[0].condition.holds(&BTreeMap::from([(String::from("hat"), 1)])));
    let small = std::thread::Builder::new().stack_size(512 << 10).spawn(run).unwrap();
    assert_eq!(small.join().unwrap(), Ok(true));
}

fn names(count: usize) -> Vec<String> {
    (0..count).flat_map(|i| [format!("a{i}"), format!("b{i}")]).collect()
}

fn odd(count: usize) -> String {
    names(count).iter().fold(String::from("0"), |sum, name| format!("({sum} != ${name})"))
}

fn switched(body: &str) -> String {
    let globals: String = names(40).iter().map(|name| format!("global ${name} = 0\n[Key{name}]\nkey = K\ntype = cycle\n${name} = 0,1\n[Constants]\n")).collect();
    format!("[Constants]\n{globals}{}", part(body))
}

#[test]
fn a_condition_too_large_to_follow_or_to_write_holds_anywhere_and_is_named_and_the_rest_is_answered() {
    let pairs = |count: usize| (0..count).map(|i| format!("($a{i} == 1 && $b{i} == 1)")).collect::<Vec<_>>().join(" || ");
    let drawn = |condition: String| {
        let read = asked(&format!("{}{PLAIN}", switched(&format!("if {condition}\ndrawindexed = 3, 0, 0\nendif")))).unwrap();
        let [wide, plain] = &read.draws[0].calls[..] else { panic!("two parts are drawn") };
        assert!(!plain.condition.is_always());
        (wide.condition.is_always(), read.draws[0].given_up.clone())
    };
    let named = || vec![String::from("[textureoverridecomponent0]")];
    assert_eq!((drawn(pairs(4)), drawn(odd(4))), ((false, Vec::new()), (false, Vec::new())));
    assert_eq!((drawn(pairs(40)), drawn(odd(40))), ((true, named()), (true, named())));
}

#[test]
fn lists_of_two_inis_running_each_other_without_end_are_refused() {
    let list = |theirs: &str| format!("[CommandListL]\n{}{}", "$w = $big\n".repeat(20), format!("run = CommandList\\{theirs}\\L\n").repeat(9));
    let big: Vec<String> = (0..10).map(|i| format!("($a{i} && $b{i})")).collect();
    let mine = format!("namespace = mine\n{}[TextureOverrideComponent1]\nhash = aabbccdd\n$big = {}\nrun = CommandListL\n{}", switched("").replacen("global $hat", "global $big = 0\nglobal $w = 0\nglobal $hat", 1), big.join(" || "), list("theirs"));
    let theirs = format!("namespace = theirs\n{}", list("mine").replace("$w = $big\n", ""));
    let of = Mod::open(&WWMI, vec![Ini::own(HERE, &mine), Ini::own(OTHER, &theirs)]).unwrap();
    assert_eq!(of.ask(&Whole { inis: &[HERE, OTHER] }, &Silent).err(), Some(Refused::TooLarge));
}

#[test]
fn what_a_condition_too_large_to_follow_binds_is_known_on_neither_side_of_it() {
    let sides = |test: &str| {
        let read = asked(&switched(&format!("if {}\n{test}\ndrawindexed = 3, 0, 0\nelse\ndrawindexed = 6, 0, 0\nendif\n[ResourceA]\nfilename = a.dds\n[ResourceF]\nfilename = f.dds", odd(40)))).unwrap();
        read.draws[0].calls.iter().map(|call| (call.count, call.condition.is_always())).collect::<Vec<_>>()
    };
    assert_eq!(sides("ps-t5 = ResourceA\nendif\nif ps-t5 === ResourceA"), [(3, true), (6, true)]);
    assert_eq!(sides("ResourceF = null\nendif\nif ResourceF === null"), [(3, true), (6, true)]);
    assert_eq!(sides("$n = 5\nelse\n$n = 6\nendif\n$n = $n + 1\nif $n == 6\nps-t5 = ResourceA\nendif\nif ps-t5 === ResourceA"), [(3, true), (6, true)]);
}

#[test]
fn a_condition_too_large_is_named_by_the_section_it_stands_in_or_the_one_running_the_list_that_holds_it() {
    let wide = format!("if {}\ndrawindexed = 3, 0, 0\nendif", odd(40));
    let own = switched(&format!("{wide}\nrun = CommandListX\n[CommandListX]\n$hat = 1"));
    let away = switched("run = CommandList\\o\\L");
    let list = format!("namespace = o\n{}[CommandListL]\n{wide}\n", switched("").split("[KeyHat]").next().unwrap());
    for ini in [own, away] {
        let of = Mod::open(&WWMI, vec![Ini::own(HERE, &ini), Ini::own(OTHER, &list)]).unwrap();
        let read = of.ask(&Whole { inis: &[HERE] }, &Silent).unwrap().said;
        assert_eq!(read.draws[0].given_up, ["[textureoverridecomponent0]"]);
    }
}

#[test]
fn a_key_whose_condition_is_too_large_to_follow_is_named_and_says_what_it_may_set() {
    let keyed = |count: usize| {
        let read = asked(&switched(&format!("if $n == 1\ndrawindexed = 3, 0, 0\nendif\n[KeyQ]\nkey = Q\ntype = cycle\n$n = 0,1\ncondition = {}", odd(count)))).unwrap();
        let positions = &read.keys[0]["keyq"];
        (positions.iter().map(|taken| (taken.guard.is_always(), taken.unsaid.clone())).collect::<Vec<_>>(), read.draws[0].given_up.clone())
    };
    assert_eq!(keyed(4), (vec![(false, Vec::new()); 2], Vec::new()));
    assert_eq!(keyed(40), (vec![(true, vec![String::from("n")]); 2], vec![String::from("[keyq]")]));
}

#[test]
fn a_variable_another_ini_leaves_too_large_to_follow_is_named_in_what_reads_it() {
    let theirs = format!("namespace = o\n{}[Present]\nif {}\n$x = 1\nelse\n$x = 0\nendif\n", switched("").replacen("global $hat", "global $x = 0\nglobal $hat", 1).split("[KeyHat]").next().unwrap(), odd(40));
    let of = Mod::open(&WWMI, vec![Ini::own(HERE, &part("if $\\o\\x == 1\ndrawindexed = 3, 0, 0\nendif")), Ini::own(OTHER, &theirs)]).unwrap();
    let read = of.ask(&Whole { inis: &[HERE] }, &Silent).unwrap().said;
    assert_eq!((read.draws[0].calls[0].condition.is_always(), &read.draws[0].given_up[..]), (true, &[String::from("$\\o\\x")][..]));
}

#[test]
fn what_is_too_large_to_join_is_named_by_every_ask_that_meets_it() {
    let pairs = |from: usize| (from..from + 12).map(|i| format!("($a{i} && $b{i})")).collect::<Vec<_>>().join(" || ");
    let ini = format!("{}\nglobal $x = 0\nglobal $y = 0\nglobal $z = 0\n[KeyZ]\nkey = Z\ntype = cycle\n$z = 0,1\n{}", switched("").split("[KeyHat]").next().unwrap(), format_args!(
        "[TextureOverrideComponent0]\nhash = aabbccdd\nmatch_first_index = 0\nmatch_index_count = 30\n$x = {}\n$y = {}\nif ps-t1->format == 98\n$x = $x\nendif\nif time > 5 && $z == 1\n$x = $x + 2\nelse\n$x = $y\nendif\nif $x == 7\ndrawindexed = 3, 0, 0\nendif\n",
        pairs(0), pairs(12)
    ));
    let of = Mod::open(&WWMI, vec![Ini::own(HERE, &ini)]).unwrap();
    let named = |format| {
        let world = Replying(move |question: &Question| match question {
            Question::Texture { .. } => Reply::Texture(Texture { binds: true, shifted: false, format: Some(format) }),
            _ => Reply::Unknown,
        });
        of.ask(&Draws { inis: &[HERE] }, &world).unwrap().said[0].given_up.clone()
    };
    assert_eq!([named(71), named(98)], [["[textureoverridecomponent0]"]; 2]);
}

#[test]
fn work_every_section_adds_to_or_every_shared_name_repeats_is_counted_as_one_mod_s() {
    let lists: String = (0..7).map(|i| format!("[CommandList{i}]\n{}", format!("run = CommandList{}\n", i + 1).repeat(7))).collect::<String>() + "[CommandList7]\n$hat = 1\n";
    let parts: String = (0..60).map(|i| format!("[TextureOverrideComponent{i}]\nhash = aabbccdd\nmatch_first_index = {i}\nmatch_index_count = 30\nrun = CommandList0\n")).collect();
    let many = format!("[Constants]\nglobal $hat = 0\n{parts}{lists}");
    assert_eq!(asked(&many).err(), Some(Refused::TooLarge));
    let shared: String = (0..1500).map(|i| format!("global $v{i} = 0\n")).collect();
    let set: String = (0..1500).map(|i| format!("$v{i} = 1\n")).collect();
    let named = format!("[Constants]\n{shared}global $hat = 0\n[Present]\nrun = CommandList0\n{set}{lists}");
    assert_eq!(Mod::open(&WWMI, vec![Ini::own(HERE, &named), Ini::own(OTHER, &named)]).err(), Some(Refused::TooLarge));
}
