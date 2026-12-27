// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::fixture::LOADER;
use xxmi_eval::Binding;
use xxmi_program::{identity, Program};
use xxmi_host::Scene;
use xxmi_kinds::{inputs, kinds};

use super::{against, checked_slots, disagreements, states};
use crate::Bound;

const PROBE: &str = r"
[Constants]
global $ice = 0
global persist $on = 0

[KeyOn]
key = o
type = cycle
$on = 0,1

[ResourceIce]
filename = ice.dds

[ResourceFirst]

[ResourceSecond]

[TextureOverrideBody]
hash = 11111111
match_first_index = 0
match_index_count = 30
$ice = 0
ResourceFirst = ref ps-t1
ResourceSecond = ref ResourceFirst
checktextureoverride = ps-t0
if $ice == 0
    checktextureoverride = ResourceSecond
endif
if $ice == 1
    ps-t0 = ref ResourceIce
endif
if $on == 1
    ps-t2 = ref ResourceIce
endif
drawindexed = 30, 0, 0

[TextureOverrideIce]
hash = aaaaaaaa
$ice = 1

[TextureOverrideCold]
hash = bbbbbbbb
$ice = 1
";

fn slot(program: &Program, name: &str) -> u32 {
    program.index.bindings.iter().position(|had| had == name).unwrap() as u32
}

#[test]
fn the_agreement_samples_every_identity_of_each_slot_a_check_reads_through_any_copy() {
    let program = Program::read(PROBE);
    assert_eq!(checked_slots(&program), [slot(&program, "ps-t0"), slot(&program, "ps-t1")].into());
    let found = inputs(&kinds(&LOADER, &[&program]), &Scene::at_rest(&LOADER));
    let mut sampled: Vec<i64> = states(&program, &found, &Scene::drawing(&LOADER, &program), 64).iter().filter_map(|state| state.get(&identity("ps-t1")).map(|&at| at as i64)).collect();
    sampled.sort_unstable();
    sampled.dedup();
    assert_eq!(sampled, [0, 1, 2]);
}

#[test]
fn a_slot_another_slot_s_identity_decides_agrees_with_the_concrete_run_at_none_named() {
    assert_eq!(disagreements(&LOADER, PROBE, 64), Vec::<String>::new());
}

#[test]
fn a_resource_only_one_run_binds_is_a_disagreement_either_way() {
    let program = Program::read(PROBE);
    let (at, ice) = (slot(&program, "ps-t0"), slot(&program, "resourceice"));
    let said = |ran: Vec<Vec<(&str, Bound)>>, held: Vec<Vec<(u32, Binding)>>| against(&ran, &held, true, &program.index);
    assert_eq!(said(vec![vec![("ps-t0", Bound::Resource(ice))]], vec![vec![(at, Binding::Game)]]), ["ps-t0 = resourceice concretely, not symbolically"]);
    assert_eq!(said(vec![vec![("ps-t0", Bound::Game)]], vec![vec![(at, Binding::Resource("resourceice"))]]), ["ps-t0 = resourceice symbolically, not concretely"]);
    assert_eq!(said(Vec::new(), vec![vec![(at, Binding::Game)]]), ["concretely 0 ways, symbolically 1"]);
    assert_eq!(said(vec![vec![("ps-t0", Bound::Unknown)]], vec![vec![(at, Binding::Resource("resourceice"))]]), Vec::<String>::new());
}

#[test]
fn a_minus_turns_the_sign_of_zero_and_rounds_to_a_float_in_either_run() {
    let ini = |test: &str| format!("[Constants]\nglobal persist $hat = 0\n[KeyHat]\nkey = H\ntype = cycle\n$hat = 0,1,16777217\n[TextureOverridePart0]\nhash = 11111111\nmatch_first_index = 0\nmatch_index_count = 30\nif {test}\ndrawindexed = 3, 0, 0\nendif\n");
    let drawn = |test: &str, hat: f64| {
        let program = Program::read(&ini(test));
        assert_eq!(disagreements(&LOADER, &ini(test), 24), Vec::<String>::new(), "{test}");
        let line = ini(test).lines().position(|line| line.starts_with("drawindexed")).unwrap();
        !crate::settle_drawn(&program, &Scene::drawing(&LOADER, &program), &std::collections::BTreeMap::from([(String::from("hat"), hat)])).drawn("textureoverridepart0", line).is_empty()
    };
    assert_eq!([drawn("-$hat === 0", 0.0), drawn("-$hat == 0", 0.0), drawn("1 / -$hat < 0", 0.0), drawn("-$hat == -16777216", 16_777_217.0)], [false, true, true, true]);
}
