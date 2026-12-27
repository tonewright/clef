// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use super::agreement::disagreements;
use xxmi_framework_table::fixture::LOADER;
use xxmi_program::{identity, Program};
use xxmi_host::Scene;

use super::{settle_drawn, Bound};

const PROBED: &str = r"
[Constants]
global $map = 0

[ResourceHair]
filename = hair.dds

[ResourceSaved]

[TextureOverrideHair]
hash = 11111111
match_first_index = 0
match_index_count = 30
$map = 0
ResourceSaved = ref ps-t0
checktextureoverride = ResourceSaved
if $map == 1
    ps-t0 = ref ResourceHair
endif
drawindexed = 30, 0, 0

[TextureOverrideDiffuse]
hash = aaaaaaaa
$map = 1
this = ResourceHair

[TextureOverrideNormal]
hash = bbbbbbbb
$map = 2
";

fn bound(identity_of_t0: Option<f64>) -> Vec<String> {
    let program = Program::read(PROBED);
    let line = PROBED.lines().position(|l| l.trim() == "drawindexed = 30, 0, 0").unwrap();
    let pinned: BTreeMap<String, f64> = identity_of_t0.map(|at| (identity("ps-t0"), at)).into_iter().collect();
    let settled = settle_drawn(&program, &Scene::drawing(&LOADER, &program), &pinned);
    let name = |bound: Bound| match bound {
        Bound::Resource(at) => program.index.bindings[at as usize].clone(),
        other => format!("{other:?}"),
    };
    settled.drawn("TextureOverrideHair", line).into_iter().flatten().filter(|(slot, _)| *slot == "ps-t0").map(|(_, b)| name(b)).collect()
}

#[test]
fn a_concrete_run_checks_at_the_identity_pinned_and_at_none_names_nothing() {
    assert_eq!(bound(Some(1.0)), ["resourcehair"]);
    assert_eq!(bound(Some(2.0)), Vec::<String>::new());
    assert_eq!(bound(None), Vec::<String>::new());
}

#[test]
fn the_symbolic_run_draws_what_a_concrete_run_draws_at_every_identity() {
    assert_eq!(disagreements(&LOADER, PROBED, 64), Vec::<String>::new());
}

fn bound_in(source: &str, (entry, draw, slot): (&str, &str, &str), pinned: &[(&str, f64)]) -> Vec<String> {
    let program = Program::read(source);
    let line = source.lines().position(|l| l.trim() == draw).unwrap();
    let pinned: BTreeMap<String, f64> = pinned.iter().map(|&(at, value)| (identity(at), value)).collect();
    let settled = settle_drawn(&program, &Scene::drawing(&LOADER, &program), &pinned);
    let name = |bound: Bound| match bound {
        Bound::Resource(at) => program.index.bindings[at as usize].clone(),
        other => format!("{other:?}"),
    };
    settled.drawn(entry, line).into_iter().flatten().filter(|(at, _)| *at == slot).map(|(_, b)| name(b)).collect()
}

const HAIR: (&str, &str, &str) = ("TextureOverrideHair", "drawindexed = 30, 0, 0", "ps-t0");

#[test]
fn a_concrete_check_runs_no_computed_value_no_bind_of_a_slot_and_no_check_of_its_own() {
    let computed = PROBED.replace("global $map = 0\n", "global $map = 0\nglobal $calc = 0\n").replace("$map = 0\nResourceSaved", "$map = 0\n$calc = 0\nResourceSaved").replace("if $map == 1\n    ps-t0", "if $map == 1 && $calc == 2\n    ps-t0").replace("hash = aaaaaaaa\n$map = 1\n", "hash = aaaaaaaa\n$map = 1\n$calc = $map + 1\n");
    assert_eq!(bound_in(&computed, HAIR, &[("ps-t0", 1.0)]), Vec::<String>::new());
    let bound = PROBED.replace("hash = aaaaaaaa\n$map = 1\n", "hash = aaaaaaaa\n$map = 1\nps-t4 = ref ResourceHair\n");
    assert_eq!(bound_in(&bound, ("TextureOverrideHair", "drawindexed = 30, 0, 0", "ps-t4"), &[("ps-t0", 1.0)]), Vec::<String>::new());
    let nested = PROBED.replace("hash = bbbbbbbb\n$map = 2\n", "hash = bbbbbbbb\n$map = 2\ncheckTextureOverride = ps-t1\n");
    assert_eq!(bound_in(&nested, HAIR, &[("ps-t0", 2.0), ("ps-t1", 1.0)]), Vec::<String>::new());
    let program = Program::read(PROBED);
    let settled = settle_drawn(&program, &Scene::drawing(&LOADER, &program), &[(identity("ps-t0"), 1.0)].into());
    assert!(!settled.ran("TextureOverrideHair", PROBED.lines().position(|l| l.trim() == "$map = 1").unwrap()));
}

fn deep(n: usize, last: &str) -> String {
    (1..n).map(|k| format!("\n[CommandListDeep{k}]\nrun = CommandListDeep{}\n", k + 1)).collect::<String>() + &format!("\n[CommandListDeep{n}]\n{last}\n")
}

#[test]
fn a_concrete_check_and_what_its_sections_run_stop_at_the_loader_s_depth() {
    let reached = |n| {
        let called = PROBED.replace("hash = aaaaaaaa\n$map = 1\n", "hash = aaaaaaaa\nrun = CommandListDeep1\n") + &deep(n, "$map = 1");
        let probed = PROBED.replace("checktextureoverride = ResourceSaved\n", "run = CommandListDeep1\n") + &deep(n, "checktextureoverride = ResourceSaved");
        [&called, &probed].map(|source| !bound_in(source, HAIR, &[("ps-t0", 1.0)]).is_empty())
    };
    assert_eq!([reached(15), reached(16)], [[true, true], [false, false]]);
}

#[test]
fn both_runs_swap_in_a_sheet_a_flag_the_draw_raises_gates_at_every_identity() {
    let raised = PROBED.replace("$map = 0\nResourceSaved", "$map = 5\nResourceSaved").replace("if $map == 1\n    ps-t0 = ref ResourceHair\nendif\ndrawindexed = 30, 0, 0", "drawindexed = 30, 0, 0\n$map = 0").replace("checktextureoverride = ResourceSaved", "checktextureoverride = ps-t0").replace("$map = 1\nthis = ResourceHair", "if $map == 5\n    this = ResourceHair\nendif").replace("$map = 2\n", "");
    assert_eq!([Some(1.0), None].map(|pinned| bound_in(&raised, HAIR, &pinned.map(|at| ("ps-t0", at)).into_iter().collect::<Vec<_>>())), [vec![String::from("resourcehair")], vec![]]);
    assert_eq!(disagreements(&LOADER, &raised, 64), Vec::<String>::new());
}

#[test]
fn both_runs_check_a_register_again_where_the_first_check_left_the_games_texture() {
    let twice = "[Constants]\nglobal $drawing = 0\nglobal $tail = 0\n[ResourceHair]\nfilename = hair.dds\n[ResourceTail]\nfilename = tail.dds\n[TextureOverrideHair]\nhash = 11111111\nmatch_first_index = 0\nmatch_index_count = 30\n$drawing = 1\nchecktextureoverride = ps-t0\ndrawindexed = 30, 0, 0\n$tail = 1\nchecktextureoverride = ps-t0\ndrawindexed = 30, 30, 0\n$tail = 0\n$drawing = 0\n[TextureOverrideDiffuse]\nhash = aaaaaaaa\nif $drawing\n    this = ResourceHair\nendif\n[TextureOverrideTail]\nhash = bbbbbbbb\nif $tail\n    this = ResourceTail\nendif\n";
    let second = ("textureoverridehair", "drawindexed = 30, 30, 0", "ps-t0");
    assert_eq!([1.0, 2.0].map(|at| bound_in(twice, second, &[("ps-t0", at)])), [["resourcehair"], ["resourcetail"]]);
    assert_eq!(disagreements(&LOADER, twice, 64), Vec::<String>::new());
}
