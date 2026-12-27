// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::fixture::LOADER;
use xxmi_eval::conditions;
use xxmi_program::Program;
use xxmi_facts::Seen;
use xxmi_host::Scene;
use xxmi_kinds::{inputs, kinds};
use xxmi_logic::{Compare, Condition};

use std::collections::BTreeMap;

use crate::conditions::{line_of, run};
use crate::runs::{runs, runs_in};

const FORMS: &str = r"
[Constants]
global $instance_id = 0
global persist $x = 0
global $other_x = 1
global $draw_x = 0
global $edit = 1
global $bank = -1

[KeyX]
key = VK_F1
type = cycle
$x = 0,1

[PoolForm]
pool_size = 3
pool_variable_default_value = -1

[PoolChosen]
pool_size = 3

[PoolRead]
pool_size = 3

[Present]
$bank = -1
$PoolRead[*] = 0

[TextureOverrideBody]
hash = 12345678
match_first_index = 0
match_index_count = 3
$instance_id = @vs-cb2
local $sample = o0->format == 10 && ps-t0->width > ps-t0->height
if $sample
    $PoolForm[$instance_id] = 1
endif
if o0->format == 10
    drawindexed = 3, 0, 0
endif
run = CommandListResolve
if $draw_x
    drawindexed = 6, 3, 0
endif

[CommandListResolve]
if !$PoolRead[$instance_id]
    $PoolChosen[$instance_id] = $PoolForm[$instance_id]
    if $PoolChosen[$instance_id] < 0
        $PoolChosen[$instance_id] = $edit
    endif
    $PoolRead[$instance_id] = 1
endif
local $other = $PoolChosen[$instance_id] != $edit
if $other != $bank
    if $other
        $draw_x = $other_x
    else
        $draw_x = $x
    endif
    $bank = $other
endif
";

fn at(source: &str, line: &str) -> Condition {
    run(&[source])[0].at("TextureOverrideBody", line_of(source, line))
}

#[test]
fn a_pool_slot_her_instance_indexes_is_one_variable_from_its_default_and_any_other_index_leaves_it_unread() {
    assert_eq!(at(FORMS, "drawindexed = 6, 3, 0"), Condition::term("x", Compare::Ne, 0));
    let written = |by: &str| FORMS.replace("$PoolRead[*] = 0", &format!("$PoolRead[*] = 0
$PoolForm[{by}] = 1"));
    for unread in [FORMS.replace("$PoolChosen[$instance_id] != $edit", "$PoolChosen[$edit] != $edit"), written("$edit"), written("0")] {
        assert_ne!(at(&unread, "drawindexed = 6, 3, 0"), Condition::term("x", Compare::Ne, 0), "{unread}");
    }
}

#[test]
fn a_write_under_a_target_s_format_is_not_taken_and_a_draw_under_it_no_fact_answers_is_drawn() {
    assert_eq!(at(FORMS, "drawindexed = 3, 0, 0"), Condition::always());
    let stated = |line: &str| seen_at(FORMS, Seen::default().targeted(0, 3, [(0, 10)]), "TextureOverrideBody", line);
    assert_eq!((stated("drawindexed = 3, 0, 0"), stated("drawindexed = 6, 3, 0")), (Condition::always(), Condition::term("x", Compare::Ne, 0)));
    for unknown in ["vs-cb3 == 10", "ps-t0->width > ps-t0->height", "ps-t0->format == 98"] {
        let unsighted = FORMS.replace("local $sample = o0->format == 10 && ps-t0->width > ps-t0->height", &format!("local $sample = {unknown}"));
        assert_ne!(at(&unsighted, "drawindexed = 6, 3, 0"), Condition::term("x", Compare::Ne, 0), "{unknown}");
    }
}

#[test]
fn a_binding_under_a_sighting_holds_the_one_way_that_writes_it_as_the_draw_under_it_is_drawn_and_two_ways_leave_it_unknown() {
    let source = |arms: &str| format!("[Constants]
global persist $skirt = 0
[KeySkirt]
type = cycle
key = 1
$skirt = 0,1
[TextureOverrideComponent0]
hash = 12345678
match_first_index = 0
match_index_count = 100
vb0 = ResourcePosition
if $skirt == 1 && o0->format == 10
{arms}
endif
drawindexed = 4, 5, 0
[ResourcePosition]
[ResourceMoved]
[ResourceOther]
");
    let held = |arms: &str, skirt: i32| {
        let at = BTreeMap::from([(String::from("skirt"), skirt)]);
        let said = runs(&source(arms), "TextureOverrideComponent0", "drawindexed = 4, 5, 0");
        said.iter().filter(|(when, _)| when.holds(&at)).flat_map(|(_, bound)| bound.iter().filter(|(slot, _)| slot == "vb0").map(|(_, resource)| resource.clone())).collect::<Vec<_>>()
    };
    let one = "    vb0 = ResourceMoved";
    assert_eq!((held(one, 1), held(one, 0)), (vec![String::from("resourcemoved")], vec![String::from("resourceposition")]));
    let two = "    vb0 = ResourceMoved
else
    vb0 = ResourceOther";
    assert_eq!((held(two, 1), held(two, 0)), (vec![String::from("unknown")], vec![String::from("resourceother")]));
}

const JAW: &str = r"
[Constants]
global persist $makeup = 1
[KeyMakeup]
type = cycle
key = 1
$makeup = 0,1
[TextureOverrideFace]
hash = 12345678
match_first_index = 0
match_index_count = 100
local $native = $makeup != 0 && o0->format == 10 && o3->format == 91 && ps-t1->format == 99
if $native
    drawindexed = 10, 0, 0
endif
ps-t1 = ResourceMakeup
if $native
    drawindexed = 90, 10, 0
else
    drawindexed = 100, 0, 0
endif
[ResourceMakeup]
";

fn seen_at(source: &str, seen: Seen, entry: &str, line: &str) -> Condition {
    let program = Program::read(source).seeing(seen);
    let inputs = inputs(&kinds(&LOADER, &[&program]), &Scene::at_rest(&LOADER));
    conditions(&program, &Scene::drawing(&LOADER, &program), &inputs).at(entry, line_of(source, line))
}

fn jaw(seen: Seen) -> (Condition, Condition) {
    let at = |line: &str| seen_at(JAW, seen.clone().with(0, 100, [(1, 99)]), "TextureOverrideFace", line);
    (at("drawindexed = 10, 0, 0"), at("drawindexed = 100, 0, 0"))
}

#[test]
fn a_draw_under_a_target_s_format_its_colour_pipelines_agree_on_is_drawn_as_that_pass_reads_it() {
    let gbuffer = || Seen::default().targeted(0, 100, [(0, 10), (1, 24), (3, 91)]);
    let read = (Condition::term("makeup", Compare::Ne, 0), Condition::term("makeup", Compare::Eq, 0));
    assert_eq!(jaw(gbuffer()), read);
    assert_eq!(jaw(gbuffer().targeted(0, 100, [(0, 10), (3, 91)])), read, "two pipelines that agree");
    assert_eq!(jaw(Seen::default().targeted(0, 100, [(0, 10), (3, 87)])), (Condition::never(), Condition::always()), "another target's format");
}

#[test]
fn a_draw_under_a_target_s_format_no_pipeline_of_its_part_states_alike_is_drawn_in_both_arms() {
    let gbuffer = Seen::default().targeted(0, 100, [(0, 10), (3, 91)]);
    for unread in [Seen::default(), Seen::default().targeted(0, 50, [(0, 10), (3, 91)]), gbuffer.targeted(0, 100, [(0, 10), (3, 87)])] {
        assert_eq!(jaw(unread), (Condition::term("makeup", Compare::Ne, 0), Condition::always()));
    }
}

const FLAGGED: &str = "[Constants]
global $skin = 0
[TextureOverrideComponent3]
hash = 12345678
match_first_index = 0
match_index_count = 100
$skin = 0
if o0->format == 10 && o7 === null && ps-t0->format == 98
    $skin = 1
endif
if $skin == 1
    ps-t0 = ResourceNormal
    ps-t3 = ResourceDiffuse
elif ps-t0->format == 99
    ps-t0 = ResourceDiffuse
endif
drawindexed = 4, 5, 0
[ResourceNormal]
[ResourceDiffuse]
";

fn told() -> Seen {
    colour(98).targeted(0, 100, [(0, 10), (1, 24), (3, 91), (7, 0)])
}

fn colour(first: u32) -> Seen {
    Seen::default().with(0, 100, [(0, first), (1, 77), (2, 61), (3, 99)])
}

fn sheets(source: &str, seen: Seen, section: &str, states: usize) -> Vec<(String, String)> {
    let program = Program::read(source).seeing(seen);
    let inputs = inputs(&kinds(&LOADER, &[&program]), &Scene::at_rest(&LOADER));
    let found = conditions(&program, &Scene::drawing(&LOADER, &program), &inputs);
    let line = if section == "TextureOverrideNext" { "drawindexed = 4, 9, 0" } else { "drawindexed = 4, 5, 0" };
    let ways = runs_in(&found, source, section, line);
    assert_eq!(ways.len(), states, "{ways:?}");
    ways.into_iter().flat_map(|(_, bound)| bound).filter(|(slot, held)| slot.starts_with("ps-t") && held != "game").collect()
}

fn bound(slots: &[(&str, &str)]) -> Vec<(String, String)> {
    slots.iter().map(|(slot, held)| (slot.to_string(), held.to_string())).collect()
}

const DRESSED: [(&str, &str); 2] = [("ps-t0", "resourcenormal"), ("ps-t3", "resourcediffuse")];

#[test]
fn a_variable_the_draw_resets_before_a_test_of_its_targets_is_that_test_s_answer_and_stands_where_the_facts_leave_one_open() {
    let worn = |source: &str, seen: Seen| sheets(source, seen, "TextureOverrideComponent3", 1);
    assert_eq!(worn(FLAGGED, told()), bound(&DRESSED));
    assert_eq!(worn(FLAGGED, colour(99).targeted(0, 100, [(0, 10), (7, 0)])), bound(&[("ps-t0", "resourcediffuse")]), "a draw the test's own registers rule out");
    for (seen, why) in [
        (colour(98).targeted(0, 100, [(0, 11), (7, 0)]), "another target's format"),
        (colour(98).targeted(0, 100, [(0, 10), (7, 87)]), "a target bound where the test asks for none"),
        (colour(98).targeted(0, 100, [(0, 10)]), "a target the facts leave open"),
        (colour(98), "a pass whose targets nothing tells, as the shadow's"),
    ] {
        assert_eq!(worn(FLAGGED, seen), bound(&[]), "{why}");
    }
}

#[test]
fn a_variable_the_draw_never_resets_stands_past_two_tests_of_its_targets() {
    let kept = FLAGGED.replace("$skin = 0\nif", "if");
    let equal = kept.replace("if o0->format == 10 &&", "if o0->format == 10 && ps-t0->width == 2048\n    $skin = 0\nendif\nif o0->format == 10 &&");
    let twice = kept.replace("if $skin == 1", "if o0->format == 10 && ps-t1->format == 77\n    $skin = 1\nendif\nif $skin == 1");
    assert_eq!([&kept, &twice, &equal].map(|source| sheets(source, told(), "TextureOverrideComponent3", 1)), [bound(&[]), bound(&[]), bound(&[])]);
}

#[test]
fn a_reset_variable_takes_a_test_the_facts_answer_beside_one_they_leave_open() {
    let beside = FLAGGED.replace("    $skin = 1\nendif", "    $skin = 1\nelif o0->format == 10 && ps-t0->width == 1\n    $skin = 2\nendif");
    assert_eq!(sheets(&beside, told(), "TextureOverrideComponent3", 1), bound(&DRESSED));
}

#[test]
fn a_target_the_mod_binds_is_told_by_what_it_binds_and_not_by_the_facts() {
    let binds = |line: &str| FLAGGED.replace("$skin = 0\nif", &format!("$skin = 0\n{line}\nif"));
    let taken = colour(98).targeted(0, 100, [(0, 10), (7, 87)]);
    assert_eq!(sheets(&binds("o7 = null"), taken, "TextureOverrideComponent3", 1), bound(&DRESSED));
    assert_eq!(sheets(&binds("o7 = ref ResourceNormal"), told(), "TextureOverrideComponent3", 1), bound(&[]));
}

#[test]
fn a_switch_beside_a_test_of_the_targets_parts_what_a_reset_variable_takes() {
    let switched = FLAGGED
        .replace("global $skin = 0", "global $skin = 0\nglobal persist $dress = 0\n[KeyDress]\nkey = VK_F1\ntype = cycle\n$dress = 0, 1")
        .replace("if o0->format == 10 && o7 === null && ps-t0->format == 98", "if $dress == 1 && o0->format == 10\n    $skin = 2\nelif $dress == 0 && o0->format == 10")
        .replace("elif ps-t0->format == 99", "elif $skin == 2");
    let mut worn = sheets(&switched, told(), "TextureOverrideComponent3", 2);
    worn.sort();
    assert_eq!(worn, bound(&[("ps-t0", "resourcediffuse"), ("ps-t0", "resourcenormal"), ("ps-t3", "resourcediffuse")]));
}

#[test]
fn what_a_test_of_the_targets_gave_a_reset_variable_ends_with_its_draw() {
    let next = "[TextureOverrideNext]\nhash = 12345678\nmatch_first_index = 100\nmatch_index_count = 6\nif $skin == 1\n    ps-t0 = ResourceNormal\nendif\ndrawindexed = 4, 9, 0\n[ResourceNormal]\n";
    let followed = FLAGGED.replace("[ResourceNormal]\n", next);
    assert_eq!(sheets(&followed, told(), "TextureOverrideNext", 1), bound(&[]));
    let written = followed.replacen("drawindexed = 4, 5, 0", "drawindexed = 4, 5, 0\n$skin = 1", 1);
    assert_eq!(sheets(&written, told(), "TextureOverrideNext", 1), bound(&[("ps-t0", "resourcenormal")]), "a line past the test writes the same number");
}
