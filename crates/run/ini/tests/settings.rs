// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_answer::draws::Draws;
use xxmi_blend::Fade;
use xxmi_frameworks::WWMI;
use xxmi_ini::{draws, draws_of};

const PART: &str = "[TextureOverrideComponent0]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 30\n";
const SHEETS: &str = "[ResourceA]\nfilename = a.dds\n[ResourceB]\nfilename = b.dds\n";

fn worn(read: &Draws) -> Vec<Option<String>> {
    let calls = read.calls.iter().chain(&read.layers);
    calls.flat_map(|call| call.bound.iter().flatten()).flat_map(|way| way.registers.iter().map(|(_, held)| held.clone())).collect()
}

#[test]
fn a_part_s_draw_skip_and_buffer_are_read_under_a_phase_as_without_one() {
    let said = |phase: &str| {
        let read = draws(&WWMI, &format!("{PART}{phase}handling = skip\n{phase}ib = ResourceI\n{phase}drawindexed = 30, 0, 0\n[TextureOverrideGone]\nhash = 0a0b0c0e\n{phase}handling = skip\n[ResourceI]\nfilename = i.buf\nformat = DXGI_FORMAT_R32_UINT\n"));
        (read.calls.iter().map(|call| (call.ordinal, call.count, call.source.index.is_some())).collect::<Vec<_>>(), read.kept.clone(), read.removals.len())
    };
    assert_eq!(said(""), (vec![(Some(0), 30, true)], Vec::new(), 1));
    assert_eq!((said("pre "), said("post ")), (said(""), said("")));
}

#[test]
fn a_list_run_by_the_full_name_its_own_ini_gives_it_draws_what_its_short_name_does() {
    let said = |run: &str| worn(&draws(&WWMI, &format!("namespace = zz\n{PART}{run}\n[CommandListDraw]\nps-t0 = ResourceA\ndrawindexed = 30, 0, 0\n{SHEETS}")));
    assert_eq!((said("run = CommandListDraw"), said(r"run = CommandList\zz\Draw")), (vec![Some(String::from("resourcea"))], vec![Some(String::from("resourcea"))]));
}

#[test]
fn a_shader_that_states_a_setting_twice_draws_by_the_first() {
    let read = |body: &str| draws(&WWMI, &format!("{PART}drawindexed = 30, 0, 0\nrun = CustomShaderOver\n[CustomShaderOver]\n{body}\ndrawindexed = 30, 0, 0\n"));
    let fades = |body: &str| read(body).calls.iter().filter_map(|call| call.fade).collect::<Vec<_>>();
    let constant = "blend = ADD BLEND_FACTOR INV_BLEND_FACTOR\n";
    assert_eq!(fades("blend = ADD SRC_ALPHA INV_SRC_ALPHA\nblend = ADD ONE ZERO"), fades("blend = ADD SRC_ALPHA INV_SRC_ALPHA"));
    assert_eq!(fades(&format!("{constant}Blend_Factor[0] = 0.65\nblend_factor[0] = 0.1")), [Fade::Constant(0.65)]);
    let shaders = |body: &str| read(body).calls.iter().chain(&read(body).layers).filter_map(|call| call.shaded.as_ref()?.pixel.clone()).collect::<Vec<_>>();
    assert_eq!(shaders("ps = a.hlsl\nps = b.hlsl"), shaders("ps = a.hlsl"));
}

#[test]
fn sections_of_one_draw_at_one_priority_run_in_the_order_of_their_names_as_spelled() {
    let mesh = format!("namespace = m\n{PART}drawindexed = 30, 0, 0\n");
    let sheet = |namespace: &str, name: &str| format!("namespace = {namespace}\n[TextureOverride{name}]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 30\nps-t0 = ResourceA\n{SHEETS}");
    let worn = |sheet: String| worn(&draws_of(&WWMI, &[&mesh, &sheet])[0]).len();
    assert_eq!([worn(sheet("a", "Z")), worn(sheet("z", "A")), worn(sheet("Z", "A"))], [1, 0, 1]);
}

#[test]
fn a_whole_number_a_global_is_declared_at_is_one_however_it_is_written() {
    let read = draws(&WWMI, "[Constants]\nglobal persist $a = 1.0\nglobal $b = 2\n");
    assert_eq!(read.constants.iter().map(|c| (c.name.as_str(), c.value)).collect::<Vec<_>>(), [("a", 1), ("b", 2)]);
}

#[test]
fn a_draw_at_the_end_of_the_index_range_is_read_beside_another() {
    let read = draws(&WWMI, &format!("{PART}drawindexed = 4294967295, 0, 0\nrun = CustomShaderOver\n[CustomShaderOver]\nps = a.hlsl\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\ndrawindexed = 4294967295, 2, 0\n"));
    assert_eq!(read.calls.len() + read.layers.len(), 2);
}

#[test]
fn a_part_matched_by_a_number_with_text_after_it_is_the_part_that_number_names() {
    let read = draws(&WWMI, &format!("{}drawindexed = 30, 0, 0\n", PART.replace("first_index = 0", "first_index = 7 ; the body")));
    assert_eq!(read.components.iter().map(|c| (c.match_first_index, c.match_index_count)).collect::<Vec<_>>(), [(7, 30)]);
}

#[test]
fn a_skip_of_the_draws_of_some_vertices_is_no_removal_of_the_whole_object() {
    let removed = |narrowed: &str| draws(&WWMI, &format!("[TextureOverrideGone]\nhash = 0a0b0c0e\n{narrowed}handling = skip\n")).removals.len();
    assert_eq!((removed(""), removed("match_vertex_count = 1234\n")), (1, 0));
}

#[test]
fn the_texture_a_slot_shows_is_the_last_override_the_loader_runs_on_it() {
    let shown = |a: &str, b: &str| {
        let text = format!("[Constants]\nglobal persist $x = 0\n[KeyX]\nkey = X\ntype = cycle\n$x = 0,1\n[TextureOverrideA]\nhash = 11111111\n{a}\n[TextureOverrideB]\nhash = 11111111\n{b}\n[TextureOverrideComponent0]\nhash = 0a0b0c0d\nResource\\RabbitFX\\Diffuse = ref ResourceA\n{SHEETS}");
        let read = draws(&WWMI, &text);
        let grouped = xxmi_texture::slots(&read.textures);
        let file = |x: i32| {
            let state = std::collections::BTreeMap::from([(String::from("x"), x)]);
            let live = grouped.iter().find(|slot| slot.hash.is_some()).and_then(|slot| slot.live(&state)).map(|live| live.file.clone());
            let placed = xxmi_texture::placements(&grouped, &read.statements, &state).into_iter().map(|placed| placed.file).next();
            let first = xxmi_texture::every_placement(&grouped, &read.statements).into_iter().find(|one| one.when.holds(&state)).map(|one| one.placement.file);
            assert_eq!((&placed, &first), (&live, &live));
            live.unwrap_or_default()
        };
        [file(0), file(1)]
    };
    let (a, b) = ("this = ResourceA", "this = ResourceB");
    assert_eq!(shown(a, b), ["b.dds", "b.dds"]);
    assert_eq!(shown(&format!("match_priority = 1\n{a}"), b), ["a.dds", "a.dds"]);
    assert_eq!(shown(&format!("{a}\nif $x == 1\nthis = ResourceB\nendif"), "match_priority = -1"), ["a.dds", "b.dds"]);
}
