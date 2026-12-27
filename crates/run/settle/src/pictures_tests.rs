// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use super::agreement::disagreements;
use xxmi_framework_table::fixture::LOADER;
use xxmi_program::Program;
use xxmi_host::Scene;

use super::{settle, settle_drawn, Bound};

const BODY: &str = "TextureOverrideComponent0";

const INI: &str = r"
[Constants]
global persist $hat = 0
ResourceKept = ref ResourceA

[KeyHat]
key = VK_F1
type = cycle
$hat = 0,1

[TextureOverrideComponent0]
hash = 46159a16
match_first_index = 0
match_index_count = 300
ps-t0 = ResourceA
run = RestoreInitialTextures
if $hat == 1
    FilterAny = ref FilterHair
endif
ps-t[FilterAny] = ref ResourceB
ps-t[FilterAny] = null
ps-t[FilterAny] = ref ResourceA
ps-t0 = ResourceB
run = SnapshotInitialTextures
drawindexed = 100, 0, 0
FilterAny = null
run = RestoreInitialTextures
drawindexed = 200, 0, 0

[TextureOverrideComponent1]
hash = 46159a16
match_first_index = 300
match_index_count = 50
ps-t[FilterHair] = ref ResourceA
ps-t0 = ResourceB
run = RestoreInitialTextures
drawindexed = 50, 300, 0

[FilterHair]
match_dhash = 8cb4796369a42c84

[FilterAny]

[ResourceKept]

[ResourceA]
filename = a.dds

[ResourceB]
filename = b.dds
";

fn drawn(hat: f64, section: &str, draw: &str) -> Vec<(String, String)> {
    let program = Program::read(INI);
    let line = INI.lines().position(|l| l.trim() == draw).unwrap();
    let settled = settle_drawn(&program, &Scene::drawing(&LOADER, &program), &BTreeMap::from([(String::from("hat"), hat)]));
    let name = |bound: Bound| match bound {
        Bound::Resource(at) => program.index.bindings[at as usize].clone(),
        other => format!("{other:?}"),
    };
    let mut ways: Vec<(String, String)> = settled.drawn(section, line).into_iter().flatten().map(|(slot, b)| (slot.to_string(), name(b))).collect();
    ways.sort();
    ways
}

fn pairs(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs.iter().map(|(slot, held)| (slot.to_string(), held.to_string())).collect()
}

#[test]
fn a_draw_run_concretely_wears_the_latest_bind_through_the_filter_each_picture_bind_stands_for() {
    assert_eq!(drawn(0.0, BODY, "drawindexed = 100, 0, 0"), pairs(&[("ps-t0", "resourceb"), ("ps-t[filterany]", "resourcea")]));
    assert_eq!(drawn(1.0, BODY, "drawindexed = 100, 0, 0"), pairs(&[("ps-t0", "resourceb"), ("ps-t[filterhair]", "resourcea")]));
}

#[test]
fn a_draw_after_a_restore_run_concretely_wears_what_the_snapshot_saved_and_no_picture_bind() {
    assert_eq!(drawn(1.0, BODY, "drawindexed = 200, 0, 0"), pairs(&[("ps-t0", "resourcea")]));
    assert_eq!(drawn(1.0, "TextureOverrideComponent1", "drawindexed = 50, 300, 0"), pairs(&[("ps-t0", "Game")]));
}

#[test]
fn the_symbolic_run_wears_the_picture_binds_a_concrete_run_wears_at_every_state() {
    assert_eq!(disagreements(&LOADER, INI, 64), Vec::<String>::new());
}

#[test]
fn a_run_keeping_no_binds_settles_an_ini_of_picture_binds() {
    let program = Program::read(INI);
    let settled = settle(&program, &Scene::drawing(&LOADER, &program), &BTreeMap::from([(String::from("hat"), 1.0)]));
    assert_eq!(settled.value("hat"), xxmi_logic::expr::Value::Num(1.0));
}
