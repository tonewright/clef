// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_framework_table::{fixture::LOADER, Does, Framework, Library, List};
use xxmi_eval::{conditions, Binding, Conditions};
use xxmi_given::Inputs;
use xxmi_program::{Program, Role};
use xxmi_host::Scene;
use xxmi_kinds::{inputs, kinds};
use xxmi_logic::{Compare, Condition};

use crate::conditions::{line_of, run, run_under};

pub(crate) fn runs(source: &str, entry: &str, text: &str) -> Vec<(Condition, Vec<(String, String)>)> {
    runs_in(&run(&[source]).remove(0), source, entry, text)
}

pub(crate) fn runs_in(found: &Conditions, source: &str, entry: &str, text: &str) -> Vec<(Condition, Vec<(String, String)>)> {
    let row = found.entry(entry);
    let bindings = Program::read(source).index.bindings.clone();
    let mut out: Vec<(Condition, Vec<(String, String)>)> = found
        .runs(row, line_of(source, text))
        .into_iter()
        .map(|run| {
            let mut bound: Vec<(String, String)> = run
                .bound
                .iter()
                .map(|(slot, held)| (bindings.get(*slot as usize).cloned().unwrap_or_default(), said(held)))
                .collect();
            bound.sort();
            (found.condition(&run.when), bound)
        })
        .collect();
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}

pub(crate) fn said(held: &Binding) -> String {
    match held {
        Binding::Game => String::from("game"),
        Binding::Null => String::from("null"),
        Binding::Resource(name) => (*name).to_string(),
        Binding::Saved(name, _) => format!("game {name}"),
        Binding::Kept(name, _) => format!("game {name} before"),
        Binding::Merged { before: false } => String::from("merged"),
        Binding::Merged { before: true } => String::from("merged before"),
        Binding::Unknown => String::from("unknown"),
    }
}

fn resource(name: &str) -> String {
    name.to_string()
}

const REBOUND: &str = r"
[Constants]
global persist $skirt = 0

[KeySkirt]
type = cycle
key = 1
$skirt = 0,1

[TextureOverrideComponent0]
hash = 12345678
match_first_index = 0
match_index_count = 100
run = CommandListShared
if $skirt == 0
    drawindexed = 5, 0, 0
else
    vb0 = ResourceMiniPosition
    ib = ResourceMiniIndex
    drawindexed = 3, 0, 0
    vb0 = ResourcePosition
    ib = ResourceIndex
endif
drawindexed = 4, 5, 0

[CommandListShared]
ib = ResourceIndex
vb0 = ResourcePosition

[ResourceIndex]
[ResourcePosition]
[ResourceMiniIndex]
[ResourceMiniPosition]
";

#[test]
fn a_draw_sees_what_the_list_it_ran_bound() {
    assert_eq!(
        runs(REBOUND, "TextureOverrideComponent0", "drawindexed = 5, 0, 0"),
        [(Condition::term("skirt", Compare::Eq, 0), vec![("ib".to_string(), resource("resourceindex")), ("vb0".to_string(), resource("resourceposition"))])]
    );
}

#[test]
fn a_draw_between_a_rebind_and_its_restore_sees_the_rebind() {
    assert_eq!(
        runs(REBOUND, "TextureOverrideComponent0", "drawindexed = 3, 0, 0"),
        [(Condition::term("skirt", Compare::Ne, 0), vec![("ib".to_string(), resource("resourceminiindex")), ("vb0".to_string(), resource("resourceminiposition"))])]
    );
}

#[test]
fn a_draw_after_both_arms_restore_sees_one_binding() {
    assert_eq!(
        runs(REBOUND, "TextureOverrideComponent0", "drawindexed = 4, 5, 0"),
        [(Condition::always(), vec![("ib".to_string(), resource("resourceindex")), ("vb0".to_string(), resource("resourceposition"))])]
    );
}

#[test]
fn a_slot_bound_in_one_arm_only_is_two_runs() {
    let source = r"
[Constants]
global persist $skirt = 0

[KeySkirt]
type = cycle
key = 1
$skirt = 0,1

[TextureOverrideComponent0]
hash = 12345678
ib = ResourceIndex
if $skirt == 1
    ib = ResourceMiniIndex
endif
drawindexed = 4, 5, 0

[ResourceIndex]
[ResourceMiniIndex]
";
    assert_eq!(
        runs(source, "TextureOverrideComponent0", "drawindexed = 4, 5, 0"),
        [
            (Condition::term("skirt", Compare::Ne, 1), vec![("ib".to_string(), resource("resourceindex"))]),
            (Condition::term("skirt", Compare::Eq, 1), vec![("ib".to_string(), resource("resourceminiindex"))]),
        ]
    );
}

#[test]
fn a_draw_a_list_reaches_twice_the_same_way_is_one_run() {
    let source = "[TextureOverrideComponent0]
hash = 12345678
run = CommandListDraw
run = CommandListDraw

[CommandListDraw]
ib = ResourceIndex
drawindexed = 4, 5, 0

[ResourceIndex]
";
    assert_eq!(runs(source, "TextureOverrideComponent0", "drawindexed = 4, 5, 0"), [(Condition::always(), vec![("ib".to_string(), resource("resourceindex"))])]);
}

#[test]
fn the_ways_to_a_draw_binding_more_of_the_mod_s_resources_come_first() {
    let source = "[Constants]
global persist $skirt = 0

[KeySkirt]
type = cycle
key = 1
$skirt = 0,1

[TextureOverrideComponent0]
hash = 12345678
if $skirt == 1
    ib = ResourceMiniIndex
endif
drawindexed = 4, 5, 0

[ResourceMiniIndex]
";
    let found = run(&[source]).remove(0);
    let ways = found.runs(found.entry("TextureOverrideComponent0"), line_of(source, "drawindexed = 4, 5, 0"));
    let resources: Vec<bool> = ways.iter().map(|way| way.bound.iter().any(|(_, held)| matches!(held, Binding::Resource(_)))).collect();
    assert_eq!(resources, [true, false]);
}

#[test]
fn a_slot_put_back_from_what_was_saved_or_given_the_loader_s_parameters_where_it_binds_them_holds_the_game_s_again() {
    let source = r"
[TextureOverrideComponent0]
hash = 12345678
ResourceBypassVB0 = ref vb0
vb0 = ResourcePosition
drawindexed = 4, 5, 0
vb0 = ref ResourceBypassVB0
drawindexed = 6, 7, 0
vb0 = null
drawindexed = 8, 9, 0
vs-t120 = ref IniParams
ps-t51 = ref IniParams
drawindexed = 10, 11, 0

[ResourcePosition]
[ResourceBypassVB0]
";
    let bound = |text| runs(source, "TextureOverrideComponent0", text).remove(0).1;
    assert_eq!(bound("drawindexed = 4, 5, 0"), [("vb0".to_string(), resource("resourceposition"))]);
    assert_eq!(bound("drawindexed = 6, 7, 0"), [("vb0".to_string(), said(&Binding::Game))]);
    assert_eq!(bound("drawindexed = 8, 9, 0"), [("vb0".to_string(), said(&Binding::Null))]);
    let params = bound("drawindexed = 10, 11, 0");
    assert!(params.contains(&("vs-t120".to_string(), said(&Binding::Game))) && params.contains(&("ps-t51".to_string(), String::from("game iniparams"))), "{params:?}");
}

#[test]
fn a_slot_put_back_in_one_arm_only_is_one_run() {
    let source = r"
[Constants]
global persist $skirt = 0

[KeySkirt]
type = cycle
key = 1
$skirt = 0,1

[TextureOverrideComponent0]
hash = 12345678
ResourceBypassVB0 = ref vb0
if $skirt == 1
    vb0 = ref ResourceBypassVB0
endif
drawindexed = 4, 5, 0

[ResourceBypassVB0]
";
    assert_eq!(runs(source, "TextureOverrideComponent0", "drawindexed = 4, 5, 0").len(), 1);
}

#[test]
fn a_slot_bound_back_elsewhere_names_the_one_override_that_saved_it() {
    let source = "[TextureOverrideComponent3]
hash = 12345678
match_first_index = 0
ResourceFirst = ref ps-t5

[TextureOverrideComponent4]
hash = 12345678
match_first_index = 10
ResourceSecond = ref ps-t5

[TextureOverrideComponent5]
hash = 12345678
match_first_index = 30
ps-t98 = ref ResourceFirst
ps-t99 = ref ResourceSecond
drawindexed = 60, 30, 0

[ResourceFirst]
[ResourceSecond]
";
    let saved = |source: &str| {
        let found = run(&[source]).remove(0);
        let bindings = Program::read(source).index.bindings.clone();
        let way = found.runs(found.entry("TextureOverrideComponent5"), line_of(source, "drawindexed = 60, 30, 0")).remove(0);
        let held: Vec<(String, Option<usize>)> = way
            .bound
            .iter()
            .filter_map(|(slot, held)| match held {
                Binding::Saved(_, row) => Some((bindings[*slot as usize].clone(), *row)),
                _ => None,
            })
            .collect();
        let savers = (found.entry("TextureOverrideComponent3"), found.entry("TextureOverrideComponent4"));
        (held, savers)
    };
    let (held, (first, second)) = saved(source);
    assert!(first.is_some() && first != second);
    assert_eq!(held, [(String::from("ps-t98"), first), (String::from("ps-t99"), second)]);
    let twice = source.replace("ps-t98 = ref ResourceFirst", "ResourceSecond = ref ps-t5\nps-t98 = ref ResourceFirst");
    assert_eq!(saved(&twice).0, [(String::from("ps-t98"), first), (String::from("ps-t99"), None)]);
}

#[test]
fn a_slot_is_one_binding_however_the_loader_lets_it_be_written() {
    let source = "
[TextureOverrideComponent0]
hash = 12345678
VB[0] = ResourcePosition
drawindexed = 4, 5, 0
vb 0 = null
drawindexed = 6, 7, 0

[ResourcePosition]
";
    let bound = |text| runs(source, "TextureOverrideComponent0", text).remove(0).1;
    assert_eq!(bound("drawindexed = 4, 5, 0"), [("vb0".to_string(), resource("resourceposition"))]);
    assert_eq!(bound("drawindexed = 6, 7, 0"), [("vb0".to_string(), said(&Binding::Null))]);
}

#[test]
fn every_override_starts_from_the_game_s_bindings() {
    let source = r"
[TextureOverrideComponent0]
hash = 12345678
ib = ResourceIndex
drawindexed = 4, 5, 0

[TextureOverrideComponent1]
hash = 12345678
drawindexed = 6, 7, 0

[ResourceIndex]
";
    assert_eq!(runs(source, "TextureOverrideComponent0", "drawindexed = 4, 5, 0")[0].1, [("ib".to_string(), resource("resourceindex"))]);
    assert_eq!(runs(source, "TextureOverrideComponent1", "drawindexed = 6, 7, 0")[0].1, []);
}

#[test]
fn a_copy_of_a_description_binds_nothing() {
    let source = r"
[TextureOverrideComponent0]
hash = 12345678
ResourceBuffer = copy_desc ResourceIndex
ib = ResourceBuffer
drawindexed = 4, 5, 0

[ResourceIndex]
[ResourceBuffer]
";
    assert_eq!(runs(source, "TextureOverrideComponent0", "drawindexed = 4, 5, 0")[0].1, [("ib".to_string(), resource("resourcebuffer"))]);
}

#[test]
fn a_copy_unless_null_from_nothing_leaves_the_slot_alone() {
    let source = r"
[TextureOverrideComponent0]
hash = 12345678
ib = ResourceIndex
ResourceEmpty = null
ib = unless_null ref ResourceEmpty
drawindexed = 4, 5, 0

[ResourceIndex]
[ResourceEmpty]
";
    assert_eq!(runs(source, "TextureOverrideComponent0", "drawindexed = 4, 5, 0")[0].1, [("ib".to_string(), resource("resourceindex"))]);
}

#[test]
fn a_command_list_nothing_runs_starts_from_the_game_s_bindings() {
    let source = r"
[TextureOverrideComponent0]
hash = 12345678
ib = ResourceIndex
drawindexed = 4, 5, 0

[CommandListAlone]
drawindexed = 6, 7, 0

[ResourceIndex]
";
    let found = run(&[source]).remove(0);
    let alone = found.runs(Some(1), line_of(source, "drawindexed = 6, 7, 0"));
    assert!(alone.iter().all(|run| run.bound.is_empty()), "{alone:?}");
}

const DIFFUSE: [Role; 1] = [Role::new("diffuse")];

const SHEETED: Framework = Framework {
    libraries: &[Library {
        namespace: "sheets",
        slot: None,
        spellings: &[("diffuse", DIFFUSE[0])],
        lists: &[List { name: "settextures", sets: &DIFFUSE, at: &[], reads: &[], numbers: &[], does: Does::Binds }],
    }],
    ..LOADER
};

#[test]
fn a_role_a_librarys_list_sets_is_what_its_section_bound_for_it_at_the_last_run_before_the_draw_and_nothing_before_one() {
    let source = r"
[TextureOverrideComponent0]
hash = 12345678
drawindexed = 1, 0, 0
Resource\Sheets\Diffuse = ref ResourceBody
run = CommandList\Sheets\SetTextures
drawindexed = 2, 0, 0
Resource\Sheets\Diffuse = ref ResourceJacket
drawindexed = 3, 0, 0
run = CommandList\Sheets\SetTextures
drawindexed = 4, 0, 0

[TextureOverrideComponent1]
hash = 12345679
run = CommandList\Sheets\SetTextures
drawindexed = 5, 0, 0

[ResourceBody]
[ResourceJacket]
";
    let found = run_under(&SHEETED, &[source]).remove(0);
    let role = |draw: &str| {
        let section = if draw.starts_with("drawindexed = 5") { "TextureOverrideComponent1" } else { "TextureOverrideComponent0" };
        let at = runs_in(&found, source, section, draw);
        at[0].1.iter().find(|(slot, _)| slot == r"sheets\diffuse").map(|(_, held)| held.clone())
    };
    assert_eq!(role("drawindexed = 1, 0, 0"), None);
    assert_eq!(role("drawindexed = 2, 0, 0").as_deref(), Some("resourcebody"));
    assert_eq!(role("drawindexed = 3, 0, 0").as_deref(), Some("resourcebody"));
    assert_eq!(role("drawindexed = 4, 0, 0").as_deref(), Some("resourcejacket"));
    assert_eq!(role("drawindexed = 5, 0, 0"), None);
}

const UNDECIDED: &str = r"
[TextureOverrideComponent0]
hash = 12345678
match_first_index = 0
match_index_count = 100
if ps-t1 == 7.5
    ps-t0 = ref ResourceA
else
    ps-t0 = ref ResourceB
endif
vb0 = ResourcePosition
if ps-t1 == 7.5
    vb0 = ResourceMiniPosition
else
    vb0 = ResourceOtherPosition
endif
drawindexed = 4, 5, 0

[ResourceA]
[ResourceB]
[ResourcePosition]
[ResourceMiniPosition]
[ResourceOtherPosition]
";

#[test]
fn a_texture_register_two_ways_bind_differently_under_a_test_nothing_decides_is_unknown() {
    let said = runs(UNDECIDED, "TextureOverrideComponent0", "drawindexed = 4, 5, 0");
    let register = said[0].1.iter().find(|(slot, _)| slot == "ps-t0").map(|(_, held)| held.as_str());
    assert_eq!(register, Some("unknown"));
}

#[test]
fn any_other_slot_two_ways_bind_differently_under_such_a_test_keeps_the_first_way() {
    let said = runs(UNDECIDED, "TextureOverrideComponent0", "drawindexed = 4, 5, 0");
    let slot = said[0].1.iter().find(|(slot, _)| slot == "vb0").map(|(_, held)| held.as_str());
    assert_eq!(slot, Some("resourceminiposition"));
}

pub(crate) fn partly(test: &str, arms: &str) -> String {
    format!(
        "[Constants]\nglobal persist $skirt = 0\n[KeySkirt]\ntype = cycle\nkey = 1\n$skirt = 0,1\n[TextureOverrideComponent0]\nhash = 12345678\nmatch_first_index = 0\nmatch_index_count = 100\n\
         vb0 = ResourcePosition\nps-t0 = ResourceFace\nif {test}\n{arms}\nendif\ndrawindexed = 4, 5, 0\n[ResourcePosition]\n[ResourceMoved]\n[ResourceFace]\n[ResourceSheet]\n"
    )
}

const WRITTEN_ON_MATCH: &str = "    vb0 = ResourceMoved\n    ps-t0 = ResourceSheet";

pub(crate) fn held(said: &[(Condition, Vec<(String, String)>)], skirt: i32, slot: &str) -> Vec<String> {
    let at = BTreeMap::from([(String::from("skirt"), skirt)]);
    said.iter().filter(|(when, _)| when.holds(&at)).flat_map(|(_, bound)| bound.iter().filter(|(had, _)| had == slot).map(|(_, resource)| resource.clone())).collect()
}

fn taking_written(source: &str) -> Vec<(Condition, Vec<(String, String)>)> {
    let program = Program::read(source);
    let given = inputs(&kinds(&LOADER, &[&program]), &Scene::at_rest(&LOADER));
    let found = conditions(&program, &Scene::drawing(&LOADER, &program), &Inputs { takes_written: true, ..given });
    runs_in(&found, source, "TextureOverrideComponent0", "drawindexed = 4, 5, 0")
}

#[test]
fn a_binding_a_test_partly_of_game_state_decides_holds_the_way_that_writes_it_and_the_other_where_a_switch_settles_the_test() {
    let written_on_miss = "    ps-t2 = ResourceSheet\nelse\n    vb0 = ResourceMoved";
    for (test, arms, at_game, at_switch) in [("$skirt == 1 && ps-t1 == 7.5", WRITTEN_ON_MATCH, 1, 0), ("$skirt == 1 || ps-t1 == 7.5", written_on_miss, 0, 1)] {
        let said = taking_written(&partly(test, arms));
        assert_eq!(held(&said, at_game, "vb0"), ["resourcemoved"], "{test}: {said:?}");
        assert_eq!(held(&said, at_switch, "vb0"), ["resourceposition"], "{test}: {said:?}");
    }
}

#[test]
fn a_texture_register_under_such_a_test_stays_unknown_where_a_read_takes_what_was_written() {
    let said = taking_written(&partly("$skirt == 1 && ps-t1 == 7.5", WRITTEN_ON_MATCH));
    assert_eq!((held(&said, 1, "ps-t0"), held(&said, 0, "ps-t0")), (vec![String::from("unknown")], vec![String::from("resourceface")]));
}

#[test]
fn a_binding_under_a_test_partly_of_game_state_is_unknown_where_game_state_decides_unless_a_read_asks_for_what_was_written() {
    let source = partly("$skirt == 1 && ps-t1 == 7.5", WRITTEN_ON_MATCH);
    let said = runs(&source, "TextureOverrideComponent0", "drawindexed = 4, 5, 0");
    assert_eq!((held(&said, 1, "vb0"), held(&said, 0, "vb0")), (vec![String::from("unknown")], vec![String::from("resourceposition")]));
}

#[test]
fn a_plain_run_of_a_list_no_ini_holds_sees_what_was_bound_before_it() {
    let source = "[TextureOverrideComponent0]\nhash = 12345678\nvb0 = ResourceA\nrun = CommandList\\Theirs\\Merge\nvb0 = ResourceB\ndrawindexed = 3, 0, 0\n[ResourceA]\n[ResourceB]\n";
    assert_eq!(runs(source, "TextureOverrideComponent0", r"run = CommandList\Theirs\Merge"),[(Condition::always(), vec![("vb0".to_string(), resource("resourcea"))])]);
}

#[test]
fn a_draw_of_a_part_before_its_first_run_line_is_reached_by_no_run_line() {
    let source = "
[Constants]
global $n = 0
[TextureOverridePart]
hash = 11111111
match_first_index = 0
match_index_count = 3
drawindexed = $n, 0, 0
run = CommandListMore
$n = 3
[CommandListMore]
drawindexed = $n, 3, 0
";
    let read = run(&[source]).remove(0);
    let reached = |draw: &str| read.reached_by(read.entry("textureoverridepart"), line_of(source, "run = CommandListMore"), line_of(source, draw)).expect("a draw told apart");
    assert_eq!([reached("drawindexed = $n, 0, 0").is_never(), reached("drawindexed = $n, 3, 0").is_always()], [true, true]);
}
