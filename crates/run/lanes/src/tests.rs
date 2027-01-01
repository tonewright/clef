// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_answer::bones::Lane;
use xxmi_answer::component::{ComponentInfo, Computes, RunBy};
use xxmi_answer::draws::Draws;
use xxmi_answer::moving::Moving;
use xxmi_answer::shaded::Param;
use xxmi_framework_table::fixture::LOADER;
use xxmi_logic::{Condition, Rows};
use xxmi_program::Program;
use xxmi_settle::Replays;

const INI: &str = "[Constants]\nglobal $rest = 0\n[Present]\n$rest = 2\n[TextureOverrideUpper]\nhash = aa\nrun = CustomShaderSoft\ndrawindexed = 3, 0, 0\n[CustomShaderSoft]\ncs = Soft.hlsl\nx1 = time\ny1 = $rest\nz1 = time % 10\ndispatch = 1, 1, 1\n";

#[test]
fn what_a_pass_leaves_unread_is_a_lane_a_number_or_still_unread_and_one_present_runs_is_not_asked() {
    let params: Vec<(String, Rows<Param>)> = ["x1", "y1", "z1"].map(|name| (String::from(name), Rows::always(Param::Unknown))).to_vec();
    let pass = |by| Computes { pass: String::from("CustomShaderSoft"), ways: vec![(Condition::always(), params.clone())], by, ..Computes::default() };
    let component = ComponentInfo { computes: vec![pass(RunBy::Part), pass(RunBy::Present)], ..ComponentInfo::default() };
    let given = Draws { components: vec![component], parts: BTreeMap::from([(String::from("TextureOverrideUpper"), 0)]), ..Draws::default() };
    let program = Program::read(INI);
    let read = super::read(&Replays::of(&LOADER, &[&program]), 0, given);
    let [part, present] = &read.components[0].computes[..] else { panic!("both passes") };
    assert_eq!(part.lanes, [(String::from("x1"), Lane::Moving(Moving::Clock { scale: 1.0, plus: 0.0 }))]);
    assert_eq!(part.ways[0].1, [(String::from("y1"), Rows::always(Param::Number(2.0))), (String::from("z1"), Rows::always(Param::Unknown))]);
    assert_eq!(*present, pass(RunBy::Present));
}
