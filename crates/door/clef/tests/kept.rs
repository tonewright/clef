// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use clef::{Click, Clicked, Draws, Held, Ini, Mod, Pressed, Question, Reply, Replying, Shape, Silent, Store, Texture, Whole, READING};

const AT: &str = r"Mods\A\mod.ini";
const INI: &str = "namespace = a\n[Constants]\nglobal persist $hat = 1\nglobal persist $coat = 0\n[KeyHat]\nkey = H\ntype = cycle\n$hat = 0,1,2\n\
    [KeyCoat]\nkey = C\ncondition = $hat != 2\ntype = toggle\n$coat = 1\n[ResourceCloth]\nfilename = cloth.dds\n\
    [TextureOverrideComponent0]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 900\nhandling = skip\n\
    if $hat == 1 && ps-t1->format == 98\n    ps-t0 = ResourceCloth\n    drawindexed = 600, 0, 0\nelse if $coat\n    drawindexed = 300, 600, 0\nendif\n";

#[derive(Default)]
struct Kept {
    held: Mutex<BTreeMap<String, Vec<u8>>>,
    written: Mutex<usize>,
}

impl Kept {
    fn writes(&self) -> usize {
        std::mem::take(&mut self.written.lock().unwrap())
    }
}

impl Store for Kept {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        self.held.lock().unwrap().get(name).cloned()
    }

    fn write(&self, name: &str, bytes: &[u8]) {
        *self.written.lock().unwrap() += 1;
        self.held.lock().unwrap().insert(name.into(), bytes.into());
    }
}

fn open(ini: &str) -> Mod {
    Mod::open(&xxmi_frameworks::WWMI, vec![Ini::own(AT, ini)]).unwrap()
}

fn drawn_with(format: u32) -> Replying<impl Fn(&Question) -> Reply + Sync> {
    Replying(move |question: &Question| match question {
        Question::Texture { register: 1, .. } => Reply::Texture(Texture { binds: true, shifted: false, format: Some(format) }),
        _ => Reply::Unknown,
    })
}

macro_rules! each_again {
    ($store:expr, $($ask:expr),*) => {$(
        let first = open(INI).ask_kept(&$ask, &drawn_with(98), $store).unwrap();
        assert_eq!($store.writes(), 2, "the answer, and what it rests on");
        assert_eq!(open(INI).ask(&$ask, &drawn_with(98)).unwrap(), first);
        assert_eq!(open(INI).ask_kept(&$ask, &drawn_with(98), $store).unwrap(), first);
        assert_eq!($store.writes(), 0, "worked out again");
    )*};
}

#[test]
fn every_ask_is_answered_from_what_was_kept_the_same() {
    let hat = of_vk('H');
    let (pinned, states) = (BTreeMap::new(), [BTreeMap::from([(String::from("coat"), 1.0)])]);
    let clicks = [Click { pinned: &pinned, places: &[(0.5, 0.5)] }];
    let (runs, guarding) = ([vec![hat, hat]], BTreeSet::new());
    let store = Kept::default();
    each_again!(&store, Whole { inis: &[AT] }, Draws { inis: &[AT] }, Shape { ini: AT }, Held { ini: AT, states: &states }, Clicked { inis: &[AT], clicks: &clicks }, Pressed { inis: &[AT], runs: &runs, guarding: &guarding });
}

fn of_vk(letter: char) -> clef::Key {
    key_chord::xxmi::of_ini(&letter.to_string()).unwrap()
}

#[test]
fn an_answer_is_kept_for_each_way_the_world_replies() {
    let store = Kept::default();
    let ask = |format| open(INI).ask_kept(&Draws { inis: &[AT] }, &drawn_with(format), &store).unwrap();
    let (cloth, bare) = (ask(98), ask(71));
    assert_ne!(cloth, bare);
    store.writes();
    assert_eq!((ask(98), ask(71)), (cloth, bare));
    assert_eq!(store.writes(), 0);
}

#[test]
fn a_lookup_asks_the_world_each_question_once_whether_or_not_it_finds() {
    let store = Kept::default();
    for (format, read) in [(98, "nothing kept"), (71, "one list and no answer"), (98, "kept")] {
        let asked: Mutex<BTreeMap<Question, usize>> = Mutex::default();
        let world = Replying(|question: &Question| {
            *asked.lock().unwrap().entry(question.clone()).or_default() += 1;
            clef::World::reply(&drawn_with(format), question)
        });
        open(INI).interactive(&Whole { inis: &[AT] }, &world, Some(&store)).unwrap();
        assert!(asked.into_inner().unwrap().values().all(|times| *times == 1), "{read}");
    }
}

#[test]
fn another_ini_is_never_answered_by_what_was_kept_of_the_one_before() {
    let store = Kept::default();
    let ask = |ini: &str| open(ini).ask_kept(&Whole { inis: &[AT] }, &Silent, &store).unwrap();
    let before = ask(INI);
    let after = ask(&INI.replace("$hat = 0,1,2", "$hat = 0,1"));
    assert_ne!(before.said.stated[0].keys, after.said.stated[0].keys);
}

#[test]
fn what_a_disk_spoiled_is_worked_out_again() {
    let store = Kept::default();
    let ask = || open(INI).ask_kept(&Whole { inis: &[AT] }, &Silent, &store).unwrap();
    let first = ask();
    for spoil in [|bytes: &mut Vec<u8>| bytes.truncate(bytes.len() / 2), |bytes: &mut Vec<u8>| *bytes.last_mut().unwrap() ^= 1, |bytes: &mut Vec<u8>| bytes.clear()] {
        store.held.lock().unwrap().values_mut().for_each(spoil);
        assert_eq!(ask(), first);
    }
}

#[test]
fn an_answer_that_moved_or_is_spelled_otherwise_is_read_by_another_number() {
    let menu = "[Constants]\nglobal persist $open = 0\nglobal persist $row = 1\n[KeyClick]\nkey = VK_LBUTTON\ncondition = $open == 1 && cursor_x > 0.2 && cursor_x < 0.4\ntype = cycle\n$row = 1,2\n\
        [Present]\nif $open == 1\n    run = CustomShaderIcon\nendif\n[CustomShaderIcon]\nps = icon.hlsl\nps-t100 = ResourceIcon\ndraw = 4,0\n[ResourceIcon]\nfilename = icon.dds\n\
        [TextureOverrideComponent1]\nhash = 0a0b0c0d\nmatch_first_index = 900\nmatch_index_count = 300\nif $row == 2\n    drawindexed = 300, 900, 0\nendif\n";
    let own = Mod::open(&xxmi_frameworks::WWMI, vec![Ini::own(AT, INI), Ini::own(r"Mods\A\menu.ini", menu)]).unwrap();
    let inis = [AT, r"Mods\A\menu.ini"];
    let digest = |ask: &dyn Fn(&Kept)| {
        let store = Kept::default();
        ask(&store);
        let bytes: Vec<u8> = store.held.lock().unwrap().values().flatten().copied().collect();
        fnv_hash::bytes(&bytes)
    };
    let (states, runs, guarding) = ([BTreeMap::from([(String::from("hat"), 0.0)])], [vec![of_vk('H'); 3]], BTreeSet::new());
    let clicks = [Click { pinned: &BTreeMap::from([(String::from("open"), 1.0)]), places: &[(0.3, 0.5)] }];
    let found = [
        digest(&|store| _ = own.ask_kept(&Whole { inis: &inis }, &drawn_with(98), store).unwrap()),
        digest(&|store| _ = own.ask_kept(&Held { ini: AT, states: &states }, &drawn_with(98), store).unwrap()),
        digest(&|store| _ = own.ask_kept(&Clicked { inis: &inis, clicks: &clicks }, &drawn_with(98), store).unwrap()),
        digest(&|store| _ = own.ask_kept(&Pressed { inis: &inis, runs: &runs, guarding: &guarding }, &drawn_with(98), store).unwrap()),
    ];
    assert_eq!((READING, found), (27, [11135295433041461276, 15885920482568787270, 5568106139551049416, 15321176570187708649]), "raise READING, and pin both here");
}

#[test]
fn controls_reopened_from_a_stored_answer_follow_the_same_keys() {
    let store = Kept::default();
    let replay = || {
        let session = open(INI);
        let (answer, controls) = session.interactive(&Whole { inis: &[AT] }, &drawn_with(98), Some(&store)).unwrap();
        let mut sequence = clef::Sequence::start(&[&controls[0]]).unwrap();
        let states = ['H', 'C', 'H', 'C'].map(|k| sequence.press(of_vk(k), &BTreeSet::new()).cloned().unwrap());
        (answer, states)
    };
    let cold = replay();
    assert_eq!(store.writes(), 2);
    assert_eq!(cold, replay());
    assert_eq!(store.writes(), 0);
}

#[test]
fn an_answer_is_named_by_the_framework_and_by_each_ini_s_path_and_whose_it_is() {
    let store = Kept::default();
    let beside = r"Mods\A\beside.ini";
    let ask = |framework, other: Ini| {
        Mod::open(framework, vec![Ini::own(AT, INI), other]).unwrap().ask_kept(&Draws { inis: &[AT] }, &Silent, &store).unwrap();
        store.writes()
    };
    let (wwmi, zzmi) = (&xxmi_frameworks::WWMI, &xxmi_frameworks::ZZMI);
    assert_eq!([ask(wwmi, Ini::own(beside, "")), ask(wwmi, Ini::own(beside, ""))], [2, 0]);
    assert_eq!([ask(zzmi, Ini::own(beside, "")), ask(wwmi, Ini::lent(beside, "")), ask(wwmi, Ini::own(r"Mods\A\other.ini", ""))], [2; 3]);
}
