// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeSet;

use crate::fixture::{draws_of, WWMI};
use crate::Draws;

const CLAIM: &str = "hash = aa\nmatch_first_index = 0\nmatch_index_count = 30\n";

fn mesh() -> String {
    format!("[TextureOverrideComponent3]\n{CLAIM}match_priority = -20\nhandling = skip\ndrawindexed = 30, 0, 0\n[TextureOverrideComponent3.Body]\n{CLAIM}match_priority = -10\ndrawindexed = 12, 30, 0\n")
}

fn sheets() -> String {
    format!(
        "[TextureOverrideComponent3]\n{CLAIM}match_priority = -25\nrun = CommandListThree\n\
         [TextureOverrideBody]\n{CLAIM}match_priority = -15\nResource\\RabbitFX\\Diffuse = ref ResourceBody\nps-t17 = ResourceGlow\nrun = CommandList\\RabbitFX\\Run\n\
         [TextureOverrideLate]\n{CLAIM}match_priority = 5\nResource\\RabbitFX\\NormalMap = ref ResourceLate\n\
         [CommandListThree]\nResource\\RabbitFX\\Diffuse = ref ResourceThree\n\
         [ResourceThree]\nfilename = Three.dds\n[ResourceBody]\nfilename = Body.dds\n[ResourceGlow]\nfilename = Glow.dds\n[ResourceLate]\nfilename = Late.dds\n"
    )
}

fn wears(read: &Draws, first: u32) -> BTreeSet<(&'static str, String)> {
    let call = read.calls.iter().find(|c| c.first_index == first).expect("the draw");
    let file = |resource: &str| read.textures.iter().find(|t| t.resource == resource).map(|t| t.file.clone()).unwrap_or_default();
    call.bound.iter().flatten().flat_map(|way| way.roles.iter()).filter_map(|(role, held)| Some((role.word(), file(held.as_deref()?)))).collect()
}

#[test]
fn a_draw_wears_what_the_last_section_before_its_own_binds_in_an_ini_that_draws_no_mesh() {
    let read = draws_of(&[&mesh(), &sheets()]);
    assert_eq!(wears(&read[0], 0), BTreeSet::from([("diffuse", String::from("Three.dds"))]));
    assert_eq!(wears(&read[0], 30), BTreeSet::from([("diffuse", String::from("Body.dds")), ("glow", String::from("Glow.dds"))]));
    let drawing = format!("{}[TextureOverrideOther]\nhash = bb\ndrawindexed = 3, 0, 0\n", sheets());
    assert!(wears(&draws_of(&[&mesh(), &drawing])[0], 0).is_empty());
}

#[test]
fn a_draw_keeps_what_its_own_ini_binds_beside_what_an_earlier_section_binds() {
    let own = mesh().replace("drawindexed = 12, 30, 0", "ps-t0 = ResourceOwn\ndrawindexed = 12, 30, 0\n[ResourceOwn]\nfilename = Own.dds");
    let read = draws_of(&[&own, &sheets()]);
    let call = read[0].calls.iter().find(|c| c.first_index == 30).expect("the draw");
    let registers: Vec<&(u32, Option<String>)> = call.bound.iter().flatten().flat_map(|way| &way.registers).collect();
    assert_eq!(registers, [&(0, Some(String::from("resourceown")))]);
    assert_eq!(wears(&read[0], 30), BTreeSet::from([("diffuse", String::from("Body.dds")), ("glow", String::from("Glow.dds"))]));
}

#[test]
fn a_bind_an_earlier_section_makes_under_a_condition_is_worn_and_stated_under_it_alone() {
    let sheets = format!("[Constants]\nglobal persist $x = 0\n[KeyX]\nkey = VK_F1\ntype = cycle\n$x = 0,1\n{}", sheets().replace("Resource\\RabbitFX\\Diffuse = ref ResourceBody\n", "if $x == 1\n    Resource\\RabbitFX\\Diffuse = ref ResourceBody\nendif\n"));
    let read = draws_of(&[&mesh(), &sheets]);
    let call = read[0].calls.iter().find(|c| c.first_index == 30).expect("the draw");
    let worn: Vec<bool> = call.bound.iter().flatten().filter(|way| way.roles.iter().any(|(role, _)| role.word() == "diffuse")).map(|way| way.condition.is_always()).collect();
    let stated: Vec<bool> = read[0].statements.iter().filter(|s| s.binds && s.resource.ends_with("resourcebody")).map(|s| s.condition.is_always()).collect();
    assert!(!worn.is_empty() && !stated.is_empty() && worn.iter().chain(&stated).all(|always| !always), "{worn:?} {stated:?}");
}

#[test]
fn a_sheet_of_an_ini_in_another_folder_is_named_from_the_drawing_ini_s_folder() {
    let (mesh, sheets) = (mesh(), sheets());
    let read = crate::read_together_beside(&WWMI, &[(WWMI.names)()], &[(r"Mods\A\Meshes\LOD0\mesh.ini", &mesh)], &[(r"Mods\A\Textures\tex.ini", &sheets)], &Default::default(), &Default::default());
    assert_eq!(wears(&read.draws[0], 0), BTreeSet::from([("diffuse", String::from("../../Textures/Three.dds"))]));
    let sheets = sheets.replace("= Three.dds", "= ..\\Shared\\Three.dds");
    let read = crate::read_together_beside(&WWMI, &[(WWMI.names)()], &[(r"Mods\A\Meshes\LOD0\mesh.ini", &mesh)], &[(r"Mods\A\Textures\tex.ini", &sheets)], &Default::default(), &Default::default());
    assert_eq!(wears(&read.draws[0], 0), BTreeSet::from([("diffuse", String::from("../../Shared/Three.dds"))]));
}

#[test]
fn a_section_wears_what_the_last_of_many_lists_it_runs_binds() {
    let lists: String = (0..20).map(|n| format!("[CommandListPart{n}]\n$a = {n}\n")).collect();
    let runs: String = (0..20).map(|n| format!("run = CommandListPart{n}\n")).collect();
    let bind = "Resource\\RabbitFX\\Diffuse = ref ResourceBody\n";
    let sheets = format!("{}{lists}[CommandListLast]\n{bind}", sheets().replace(bind, &format!("{runs}run = CommandListLast\n")));
    assert!(wears(&draws_of(&[&mesh(), &sheets])[0], 30).contains(&("diffuse", String::from("Body.dds"))));
}

#[test]
fn a_section_wears_what_a_list_nested_as_deep_as_the_loader_runs_binds_and_not_one_deeper() {
    let bind = "Resource\\RabbitFX\\Diffuse = ref ResourceBody\n";
    let nested = |depth: usize| {
        let lists: String = (1..depth).map(|n| format!("[CommandListPart{n}]\nrun = CommandListPart{}\n", n + 1)).collect();
        format!("{}{lists}[CommandListPart{depth}]\n{bind}", sheets().replace(bind, "run = CommandListPart1\n"))
    };
    let worn = |depth: usize| wears(&draws_of(&[&mesh(), &nested(depth)])[0], 30).contains(&("diffuse", String::from("Body.dds")));
    assert_eq!([worn(xxmi_program::DEPTH), worn(xxmi_program::DEPTH + 1)], [true, false]);
}
