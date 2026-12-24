// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use super::*;
use crate::fixture::draws;

fn ini(binds: &str) -> String {
    format!(
        "[Constants]\nglobal persist $color = 0\nglobal persist $siwa = 0\n\
         [KeyColor]\nkey = VK_F1\ntype = cycle\n$color = 0,1\n[KeySiwa]\nkey = VK_F2\ntype = cycle\n$siwa = 0,1\n\
         [ResourceA]\nfilename = a.dds\n[ResourceB]\nfilename = b.dds\n\
         [TextureOverrideTexture0]\nhash = 11111111\nif $color == 0\n    this = ResourceA\nelse\n    this = ResourceB\nendif\n\
         [TextureOverrideComponent0]\nhash = 22222222\nmatch_first_index = 0\nmatch_index_count = 3\nhandling = skip\n{binds}drawindexed = 3, 0, 0\n"
    )
}

fn files(ini: &str, color: i32, siwa: i32) -> (Vec<String>, Vec<String>) {
    let found = draws(ini);
    let grouped = slots(&found.textures);
    let at = BTreeMap::from([(String::from("color"), color), (String::from("siwa"), siwa)]);
    let live = placements(&grouped, &found.statements, &at).into_iter().map(|p| p.file).collect();
    let every = every_placement(&grouped, &found.statements).into_iter().filter(|g| g.when.holds(&at)).map(|g| g.placement.file).collect();
    (live, every)
}

fn both(file: &str) -> (Vec<String>, Vec<String>) {
    (vec![String::from(file)], vec![String::from(file)])
}

#[test]
fn a_statement_binding_its_resource_under_its_own_branch_or_at_a_register_places_that_file_and_a_role_bound_always_follows_the_swap() {
    let set = "run = CommandList\\RabbitFX\\SetTextures\n";
    let role = ini(&format!("if $siwa == 0\n    Resource\\RabbitFX\\Diffuse = ref ResourceA\nelse\n    Resource\\RabbitFX\\Diffuse = ref ResourceB\nendif\n{set}"));
    let register = ini("if $siwa == 0\n    ps-t0 = ResourceA\nelse\n    ps-t0 = ResourceB\nendif\n");
    for ini in [role, register] {
        assert_eq!(files(&ini, 0, 1), both("b.dds"));
        assert_eq!(files(&ini, 1, 0), both("a.dds"));
    }
    let always = ini(&format!("Resource\\RabbitFX\\Diffuse = ref ResourceA\n{set}"));
    assert_eq!(files(&always, 1, 0), both("b.dds"));
    assert_eq!(files(&ini("ps-t0 = ResourceA\n"), 1, 0), both("a.dds"));
}

#[test]
fn a_bind_of_a_variant_the_swap_never_selects_places_that_variant() {
    let ini = "[Constants]\nglobal $texture_id = -1\n\
               [ResourceA]\nfilename = a.dds\n[ResourceB]\nfilename = b.dds\n\
               [TextureOverrideTexture0]\nhash = 11111111\nif $texture_id == 0\n    this = ResourceA\nelif $texture_id == 1\n    this = ResourceB\nendif\n\
               [TextureOverrideComponent0]\nhash = 22222222\nmatch_first_index = 0\nmatch_index_count = 6\nhandling = skip\n\
               $texture_id = 0\nps-t0 = ResourceA\ndrawindexed = 3, 0, 0\n$texture_id = 1\nps-t0 = ResourceB\ndrawindexed = 3, 3, 0\n";
    let found = draws(ini);
    let grouped = slots(&found.textures);
    let mut live: Vec<String> = placements(&grouped, &found.statements, &BTreeMap::new()).into_iter().map(|p| p.file).collect();
    let mut every: Vec<String> = every_placement(&grouped, &found.statements).into_iter().map(|g| g.placement.file).collect();
    live.sort();
    every.sort();
    let both = vec![String::from("a.dds"), String::from("b.dds")];
    assert_eq!((live, every), (both.clone(), both));
}

#[test]
fn a_swap_to_null_binds_the_zero_colour_and_a_section_with_no_hash_binds_nothing() {
    let found = draws("[TextureOverrideIdMap]\nhash = 950acc22\nthis = null\n[CommandListAway]\nthis = null\n");
    let bound: Vec<(&str, Option<&str>)> = found.textures.iter().map(|t| (t.file.as_str(), t.hash.as_deref())).collect();
    assert_eq!(bound, [(UNBOUND, Some("950acc22"))]);
}

#[test]
fn a_sheet_bound_at_a_register_a_librarys_list_left_a_role_at_is_stated_as_that_role_and_elsewhere_as_its_register() {
    let set = "Resource\\RabbitFX\\Diffuse = ref ResourceA\nResource\\RabbitFX\\Normalmap = ref ResourceA\nrun = CommandList\\RabbitFX\\SetTextures\n";
    let ways = "if $color == 0\n    ps-t5 = ResourceA\nendif\nif $siwa == 0\n    ps-t60 = ref ResourceB\n    ps-t62 = ref ResourceB\nelse\n    ps-t3 = ref ResourceB\nendif\n";
    let found = draws(&ini(&format!("{set}{ways}")));
    let mut stated: Vec<_> = found.statements.iter().filter(|s| s.resource == "resourceb").map(|s| (s.role, s.register)).collect();
    stated.sort();
    assert_eq!(stated, [(None, Some(3)), (Some(Role::new("diffuse")), None), (Some(Role::new("normalmap")), None)]);
}

#[test]
fn a_null_in_effect_at_a_draw_is_the_zero_colour_at_its_register_under_its_condition_and_one_after_the_draw_is_nothing() {
    let found = draws(&ini("if $siwa == 1\n    ps-t2 = null\nendif\n"));
    let blank: Vec<Option<u32>> = found.textures.iter().filter(|t| t.file == UNBOUND).map(|t| t.slot).collect();
    assert_eq!(blank, [Some(2)]);
    let at = |siwa: i32| BTreeMap::from([(String::from("siwa"), siwa)]);
    let stated: Vec<&Statement> = found.statements.iter().filter(|s| s.resource == NULL).collect();
    assert!(stated.len() == 1 && stated[0].register == Some(2) && stated[0].condition.holds(&at(1)) && !stated[0].condition.holds(&at(0)), "{stated:?}");
    let after = ini("").replace("drawindexed = 3, 0, 0\n", "drawindexed = 3, 0, 0\nps-t2 = null\n");
    assert!(draws(&after).textures.iter().all(|t| t.file != UNBOUND));
}
