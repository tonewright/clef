// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A part tried under each shader its ini tells apart: what one shader's run leaves is that run's alone.

use xxmi_framework_table::fixture::LOADER;
use xxmi_eval::Conditions;
use xxmi_program::Program;
use xxmi_kinds::{inputs, kinds};

use crate::conditions::{line_of, run};
use crate::pass::bound;
use crate::runs::{runs, runs_in, said};

const TAGS: &str = "[ShaderOverrideA]\nhash = 1\nfilter_index = 1000\n[ShaderOverrideB]\nhash = 2\nfilter_index = 1001\n";
const SHEETS: &str = "[ResourceA]\n[ResourceB]\n";
const MORE: &str = "ps-t1 = ResourceA\n    ps-t2 = ResourceB\nelse\n    ps-t1 = ResourceA\nendif\n";

fn both() -> Vec<Vec<(String, String)>> {
    bound(&[("ps-t1", "resourcea"), ("ps-t2", "resourceb")])
}

fn sheets(ways: Vec<(xxmi_logic::Condition, Vec<(String, String)>)>) -> Vec<Vec<(String, String)>> {
    ways.into_iter().map(|(_, bound)| bound.into_iter().filter(|(slot, held)| slot.starts_with("ps-t") && held != "null").collect()).collect()
}

fn worn(ini: &str, entry: &str) -> Vec<Vec<(String, String)>> {
    sheets(runs(ini, entry, "drawindexed = 3, 0, 0"))
}

pub fn beside(mine: &str, theirs: &str) -> Vec<Conditions> {
    let programs = Program::read_beside(&[], &[("mine.ini", mine), ("theirs.ini", theirs)]);
    let inputs = inputs(&kinds(&LOADER, &programs.iter().collect::<Vec<_>>()), &xxmi_host::Scene::at_rest(&LOADER));
    xxmi_eval::load_set::read(&LOADER, &programs, &inputs, &Default::default()).found
}

#[test]
fn a_shader_only_another_s_way_tells_from_it_is_tried_as_well() {
    let ini = format!("{TAGS}[TextureOverrideA]\nhash = 12345678\nif ps > 500\nif ps == 1001\n    {MORE}endif\ndrawindexed = 3, 0, 0\n{SHEETS}");
    assert_eq!(worn(&ini, "TextureOverrideA"), both());
}

#[test]
fn what_an_override_writes_under_a_shader_is_what_those_after_it_read_under_that_shader() {
    let ini = format!("{TAGS}[Constants]\nglobal $x = 0\n[TextureOverrideA]\nhash = 11111111\nmatch_first_index = 0\nmatch_index_count = 3\n$x = 0\nif ps == 1001\n    $x = 1\nendif\n[TextureOverrideB]\nhash = 22222222\nmatch_first_index = 0\nmatch_index_count = 3\nif $x == 1\n    {MORE}drawindexed = 3, 0, 0\n{SHEETS}");
    assert_eq!(worn(&ini, "TextureOverrideB"), both());
}

#[test]
fn what_a_shader_s_way_leaves_for_the_frame_after_it_is_read_there() {
    let ini = format!("{TAGS}[Constants]\nglobal $x = 0\n[TextureOverrideA]\nhash = 11111111\nif ps == 1001 && $x == 1\n    {MORE}if ps == 1001\n    $x = 1\nendif\ndrawindexed = 3, 0, 0\n{SHEETS}");
    assert_eq!(worn(&ini, "TextureOverrideA"), both());
}

#[test]
fn a_list_of_another_ini_is_tried_under_each_shader_where_no_section_names_a_part() {
    let mine = "namespace = Mine\n[TextureOverrideA]\nhash = 12345678\nps-t1 = null\nps-t2 = null\nrun = CommandList\\Theirs\\Draw\ndrawindexed = 3, 0, 0\n";
    let theirs = format!("namespace = Theirs\n{TAGS}[CommandListDraw]\nif ps == 1001\n    {MORE}{SHEETS}");
    let found = beside(mine, &theirs);
    let ways: Vec<Vec<String>> = sheets(runs_in(&found[0], mine, "TextureOverrideA", "drawindexed = 3, 0, 0")).into_iter().map(|way| way.into_iter().map(|(slot, _)| slot).collect()).collect();
    assert_eq!(ways, [["ps-t1", "ps-t2"]]);
}

#[test]
fn a_picture_composed_only_under_a_shader_the_part_is_not_drawn_by_is_no_picture_of_it() {
    let ini = format!("{TAGS}[TextureOverrideB]\nhash = 22222222\nmatch_first_index = 0\nmatch_index_count = 3\nif ps == 1001\n    ps-t106 = ResourceC\n    run = CustomShaderAssemble\n    ps-t106 = null\nelse\n    ps-t1 = ResourceA\n    ps-t2 = ResourceB\nendif\nps-t3 = ref ResourceFull\ndrawindexed = 3, 0, 0\n[CustomShaderAssemble]\nvs = Quad.hlsl\nps = Assemble.hlsl\no0 = set_viewport ResourceFull\no1 = ResourceFullN\ndraw = 4, 0\n[ResourceFull]\n[ResourceFullN]\n[ResourceC]\n{SHEETS}");
    let draw = line_of(&ini, "draw = 4, 0");
    assert!(run(&[&ini])[0].composed(None, &[draw]).iter().all(|(_, ways)| ways.is_empty()));
}

#[test]
fn what_present_leaves_under_a_shader_no_part_is_drawn_by_is_told_to_no_other_ini() {
    let mine = format!("namespace = Mine\n{TAGS}[Constants]\nglobal $x = 0\n[TextureOverrideA]\nhash = 12345678\nps-t3 = ResourceA\ndrawindexed = 3, 0, 0\n[Present]\nif ps == 1001\n    $x = 5\nelse\n    $x = 7\nendif\n{SHEETS}");
    let theirs = "namespace = Theirs\n[TextureOverrideT]\nhash = 12345678\nif $\\Mine\\x == 7\n    ps-t1 = ResourceA\nendif\ndrawindexed = 3, 0, 0\n[ResourceA]\n";
    let found = beside(&mine, theirs);
    assert_eq!(sheets(runs_in(&found[1], theirs, "TextureOverrideT", "drawindexed = 3, 0, 0")).len(), 1);
}

#[test]
fn two_shaders_whose_checked_textures_swap_differently_leave_what_the_swap_holds_unknown() {
    let map = |hash: &str, under: u32, else_: u32| format!("[TextureOverride{hash}]\nhash = {hash}\nif ps == 1001\n    $map = {under}\nelse\n    $map = {else_}\nendif\n");
    let ini = format!("{TAGS}[Constants]\nglobal $map = 0\n[TextureOverridePart]\nhash = 11111111\nmatch_first_index = 0\nmatch_index_count = 3\n$map = 0\nchecktextureoverride = ps-t1\nif $map == 1\n    ps-t1 = ref ResourceA\nelif $map == 2\n    ps-t1 = ref ResourceB\nendif\ndrawindexed = 3, 0, 0\n{SHEETS}{}{}", map("aaaaaaaa", 1, 2), map("bbbbbbbb", 2, 1));
    let found = run(&[&ini]).remove(0);
    let ways = found.runs(found.entry("TextureOverridePart"), line_of(&ini, "drawindexed = 3, 0, 0"));
    let held: Vec<_> = ways.iter().flat_map(|way| &way.swaps).filter_map(|&(_, table)| found.swap(table)).collect();
    let told: Vec<_> = held.iter().map(|swap| swap.named.iter().map(|(hash, held)| (*hash, said(held))).collect::<Vec<_>>()).collect();
    assert_eq!(told, [[(0xaaaa_aaaa, String::from("unknown")), (0xbbbb_bbbb, String::from("unknown"))]]);
}
