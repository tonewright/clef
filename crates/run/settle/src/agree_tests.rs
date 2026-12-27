// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use super::agreement::disagreements;
use xxmi_framework_table::fixture::LOADER;
use xxmi_program::Program;
use xxmi_host::Scene;

use super::{settle_drawn, Bound};

const INI: &str = r"
[Constants]
global persist $hat = 0

[KeyHat]
key = VK_F1
type = cycle
$hat = 0,1,2

[TextureOverrideComponent0]
hash = 46159a16
match_first_index = 0
match_index_count = 300
ps-t0 = ResourceA
if $hat == 1
    ps-t0 = ResourceB
endif
if $hat != 2
    drawindexed = 100, 0, 0
endif

[ResourceA]
filename = a.dds

[ResourceB]
filename = b.dds
";

fn bound_at_draw(ini: &str, hat: f64) -> Option<Vec<String>> {
    let program = Program::read(ini);
    let line = ini.lines().position(|l| l.trim() == "drawindexed = 100, 0, 0").unwrap();
    let settled = settle_drawn(&program, &Scene::drawing(&LOADER, &program), &BTreeMap::from([(String::from("hat"), hat)]));
    let ways = settled.drawn("TextureOverrideComponent0", line);
    let name = |bound: Bound| match bound {
        Bound::Resource(at) => program.index.bindings[at as usize].clone(),
        other => format!("{other:?}"),
    };
    (!ways.is_empty()).then(|| ways.into_iter().flatten().filter(|(slot, _)| *slot == "ps-t0").map(|(_, b)| name(b)).collect())
}

#[test]
fn a_draw_run_concretely_holds_what_each_slot_was_bound_to_since_its_section_was_entered() {
    assert_eq!(bound_at_draw(INI, 0.0).unwrap(), ["resourcea"]);
    assert_eq!(bound_at_draw(INI, 1.0).unwrap(), ["resourceb"]);
    assert!(bound_at_draw(INI, 2.0).is_none());
}

#[test]
fn a_slot_written_with_a_whole_number_in_brackets_is_that_slot() {
    let bracketed = INI.replace("    ps-t0 = ResourceB", "    ps-t[0] = ResourceB");
    assert_eq!(bound_at_draw(&bracketed, 1.0).unwrap(), ["resourceb"]);
}

#[test]
fn the_symbolic_run_draws_what_a_concrete_run_draws_at_every_state() {
    assert_eq!(disagreements(&LOADER, INI, 64), Vec::<String>::new());
}

#[test]
fn a_draw_guarded_by_the_loaders_presence_flag_in_an_ini_that_never_sets_it_is_drawn_where_its_part_is() {
    let ini = "namespace = elsewhere\n[Constants]\nglobal $object_detected = 0\n\n[TextureOverrideComponent0]\nhash = 46159a16\nmatch_first_index = 0\nmatch_index_count = 300\nif $object_detected\n    drawindexed = 100, 0, 0\nendif\n";
    let program = Program::read(ini);
    let settled = settle_drawn(&program, &Scene::drawing(&LOADER, &program), &BTreeMap::new());
    let line = ini.lines().position(|l| l.trim() == "drawindexed = 100, 0, 0").unwrap();
    assert_eq!(settled.draws().into_iter().filter(|(_, at, _)| *at == line).map(|(_, _, certain)| certain).collect::<Vec<_>>(), [true]);
}
