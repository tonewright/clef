// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_shaded::{Composed, Input, Param, Refused};

use crate::fixture::{draws, draws_of, WWMI};
use crate::Draws;

const PAGED: &str = r"
[Constants]
global persist $page = 0
global persist $ink = 0
global $last = -1
global $inked = -1
[KeyPage]
key = VK_F1
type = cycle
$page = 0,1
[KeyInk]
key = VK_F2
type = cycle
$ink = 0,1

[TextureOverrideComponent0]
hash = 0a0b0c0d
match_first_index = 0
match_index_count = 900
ib = ResourceIndexBuffer
vb0 = ResourcePositionBuffer
handling = skip
if $page == 0
    if $last != 0
        ps-t106 = ResourceA
        x116 = 4
        run = CustomShaderAssemble
        $last = 0
        $inked = -1
    endif
else
    if $last != 1
        ps-t106 = ResourceB
        x116 = 5
        run = CustomShaderAssemble
        $last = 1
        $inked = -1
    endif
endif
ps-t0 = ref ResourceFullN
ps-t3 = ref ResourceFullD
if $ink == 1
    if $inked != $page
        ps-t110 = ref ResourceFullD
        run = CustomShaderStain
        $inked = $page
    endif
    ps-t3 = ref ResourceStained
endif
drawindexed = 3, 0, 0

[CustomShaderAssemble]
vs = Quad.hlsl
ps = Assemble.hlsl
topology = triangle_strip
o0 = set_viewport ResourceFullD
o1 = ResourceFullN
draw = 4, 0

[CustomShaderStain]
vs = Quad.hlsl
ps = Stain.hlsl
topology = triangle_strip
o0 = set_viewport ResourceStained
draw = 4, 0

[ResourceFullD]
width = 64
height = 32
format = R8G8B8A8_UNORM_SRGB
[ResourceFullN]
width = 64
height = 32
format = R8G8B8A8_UNORM
[ResourceStained]
width = 64
height = 32
format = R8G8B8A8_UNORM_SRGB
[ResourceA]
filename = A.dds
[ResourceB]
filename = B.dds
[ResourceIndexBuffer]
format = DXGI_FORMAT_R32_UINT
filename = Meshes/Index.buf
[ResourcePositionBuffer]
stride = 12
filename = Meshes/Position.buf
";

fn composed(found: &Draws) -> Vec<(&str, Result<&Composed, &Refused>)> {
    found.composed.iter().map(|(section, read)| (section.as_str(), read.as_ref())).collect()
}

fn at<'a>(found: &'a Composed, register: &str, state: &[(&str, i32)]) -> Option<&'a Input> {
    let state: std::collections::BTreeMap<String, i32> = state.iter().map(|&(name, value)| (name.to_string(), value)).collect();
    found.inputs.iter().find(|(name, _)| name == register)?.1.rows().iter().find(|(when, _)| when.holds(&state)).map(|(_, input)| input)
}

#[test]
fn a_pass_drawing_several_textures_behind_a_guard_is_read_by_state_and_so_is_the_one_that_reads_what_it_drew() {
    let found = draws(PAGED);
    let passes = composed(&found);
    let [("CustomShaderAssemble", Ok(assemble)), ("CustomShaderStain", Ok(stain))] = passes[..] else { panic!("two passes: {passes:?} {:?}", found.renders) };
    let into = |one: &Composed| one.into.iter().map(|(n, made)| (*n, made.name.clone(), made.size, made.format)).collect::<Vec<_>>();
    assert_eq!(into(assemble), [(0, String::from("FullD"), [64, 32], 29), (1, String::from("FullN"), [64, 32], 28)]);
    assert_eq!([at(assemble, "ps-t106", &[("page", 0)]), at(assemble, "ps-t106", &[("page", 1)])], [Some(&Input::File(String::from("A.dds"))), Some(&Input::File(String::from("B.dds")))]);
    let lane = |page: i32| assemble.params.iter().find(|(name, _)| name == "x116").and_then(|(_, rows)| rows.rows().iter().find(|(when, _)| when.holds(&[(String::from("page"), page)].into())).map(|(_, held)| held.clone()));
    assert_eq!([lane(0), lane(1)], [Some(Param::Number(4.0)), Some(Param::Number(5.0))]);
    assert_eq!((into(stain), at(stain, "ps-t110", &[("page", 1), ("ink", 1)])), (vec![(0, String::from("Stained"), [64, 32], 29)], Some(&Input::Picture(String::from("FullD")))));
    assert_eq!((assemble.left.len(), stain.left.len(), found.renders.len(), found.components[0].computed.len()), (0, 0, 0, 0), "{:?} {:?}", assemble.left, stain.left);
    let worn: Vec<_> = found.calls[0].bound.iter().flatten().map(|way| way.registers.clone()).collect();
    assert!(worn.iter().any(|at| at.iter().any(|(n, held)| *n == 3 && held.as_deref() == Some("resourcestained"))), "{worn:?}");
}

#[test]
fn a_pass_in_a_list_another_ini_holds_is_read_where_this_ones_parts_run_it() {
    let (mine, theirs) = PAGED.split_at(PAGED.find("[CustomShaderAssemble]").unwrap());
    let (theirs, files) = theirs.split_at(theirs.find("[ResourceA]").unwrap());
    let mine = format!("namespace = Mod\n{mine}{files}").replace("run = CustomShaderAssemble", "run = CommandList\\Paper\\Assemble").replace("ref ResourceFull", "ref Resource\\Paper\\Full").replace("run = CustomShaderStain", "run = CommandList\\Paper\\Stain").replace("ref ResourceStained", "ref Resource\\Paper\\Stained");
    let theirs = format!("namespace = Paper\n[CommandListAssemble]\nrun = CustomShaderAssemble\n[CommandListStain]\nrun = CustomShaderStain\n{theirs}");
    let found = draws_of(&[&mine, &theirs]);
    let passes = composed(&found[0]);
    let [("CustomShaderAssemble", Ok(assemble)), ("CustomShaderStain", _)] = passes[..] else { panic!("two passes: {passes:?}") };
    assert_eq!(at(assemble, "ps-t106", &[(r"\mod\page", 1)]), Some(&Input::File(String::from("B.dds"))), "{assemble:?}");
}

#[test]
fn a_texture_another_ini_of_its_namespace_draws_is_read_by_its_bare_name() {
    let (mine, theirs) = PAGED.split_at(PAGED.find("[CustomShaderAssemble]").unwrap());
    let (theirs, files) = theirs.split_at(theirs.find("[ResourceA]").unwrap());
    let sheen = "[CustomShaderSheen]\nps = Sheen.hlsl\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\nps-t50 = ref ResourceFullD\ndrawindexed = 3, 0, 0\n";
    let mine = format!("namespace = Mod\n{}{sheen}{files}", mine.replace("drawindexed = 3, 0, 0\n", "drawindexed = 3, 0, 0\nrun = CustomShaderSheen\n"));
    let found = draws_of(&[&mine, &format!("namespace = Mod\n{theirs}")]);
    let layers: Vec<_> = found[0].layers.iter().filter_map(|call| call.shaded.as_ref()).collect();
    let [layer] = &layers[..] else { panic!("{layers:?}") };
    assert!(layer.inputs.contains(&(String::from("ps-t50"), Input::Picture(String::from("FullD")))), "{:?}", layer.inputs);
}

#[test]
fn the_register_the_loader_binds_its_parameters_at_is_not_left_to_the_game() {
    let saved = PAGED.replacen("        run = CustomShaderAssemble\n", "        ResourcePrev = ref ps-t120\n        ps-t120 = ref ResourcePrev\n        ps-t121 = ref ps-t121\n        run = CustomShaderAssemble\n", 1);
    let found = draws(&saved);
    let Some((_, Ok(assemble))) = composed(&found).into_iter().find(|(section, _)| *section == "CustomShaderAssemble") else { panic!("{:?}", found.composed) };
    let left: Vec<&str> = assemble.left.iter().map(|(register, _)| register.as_str()).collect();
    assert_eq!(left, ["ps-t121"]);
}

#[test]
fn a_pass_whose_textures_no_description_states_is_refused_by_its_reason() {
    let refused = |ini: &str| composed(&draws(ini)).first().map(|(_, read)| read.err().cloned());
    let shared = PAGED.replace("ps-t0 = ref ResourceFullN\n", "ps-t0 = ref ResourceFullN\nResourceFullN = copy ResourceA\n");
    assert_eq!(refused(&shared), Some(Some(Refused::Shared(String::from("FullD, FullN")))));
    let unsized_ = PAGED.replace("[ResourceFullD]\nwidth = 64\n", "[ResourceFullD]\n");
    assert_eq!(refused(&unsized_), Some(Some(Refused::Size(String::new()))));
    let half = PAGED.replacen("format = R8G8B8A8_UNORM\n", "format = R16_FLOAT\n", 1);
    assert_eq!(refused(&half), Some(Some(Refused::Format(String::from("DXGI_FORMAT_R16_FLOAT")))));
    let gap = PAGED.replace("o1 = ResourceFullN", "o2 = ResourceFullN");
    assert_eq!(refused(&gap), Some(Some(Refused::Gap(1))));
    let filled = |line: &str| refused(&PAGED.replace("o1 = ResourceFullN\n", &format!("o1 = ResourceFullN\n{line}\n")));
    for line in ["ResourceFullD = copy ResourceA", "clear = ResourceFullN 1 1 1 1"] {
        assert_eq!(filled(line), Some(Some(Refused::Writes(line.to_string()))));
    }
    assert_eq!(filled("clear = ResourceFullN 0 0 0 0"), Some(None));
}

#[test]
fn a_texture_whose_section_reads_as_a_files_name_or_the_games_own_is_named_so_it_does_not() {
    for (section, name) in [("ResourceFull.D", "Full-D"), ("Resourceneutral", "-neutral")] {
        let found = draws(&PAGED.replace("ResourceFullD", section));
        let passes = composed(&found);
        let [(_, Ok(assemble)), (_, Ok(stain))] = passes[..] else { panic!("two passes: {passes:?}") };
        assert_eq!((assemble.into[0].1.name.as_str(), at(stain, "ps-t110", &[("ink", 1), ("page", 0)])), (name, Some(&Input::Picture(String::from(name)))));
    }
}

#[test]
fn a_texture_a_list_of_another_ini_binds_under_a_flag_raised_for_the_call_is_stated_where_the_draw_wears_it() {
    let called = "if ps-t0->format == 98\n    $main = 1\nendif\nps-t0 = ref ResourceFullN\nrun = CommandListFinish\n$main = 0\n";
    let mine = PAGED.replace("global $last = -1\n", "global $last = -1\nglobal $main = 0\n").replace("ps-t3 = ref ResourceFullD\n", "").replace("ps-t0 = ref ResourceFullN\n", called);
    let theirs = "namespace = Mod\n[CommandListFinish]\nif $main\n    ps-t3 = ref ResourceFullD\nendif\n";
    let seen = xxmi_facts::Seen::default().with(0, 900, [(0, 98)]);
    let read = crate::read_together_beside(&WWMI, &[(WWMI.names)()], &[(r"Mods\A\mine.ini", &format!("namespace = Mod\n{mine}")), (r"Mods\A\theirs.ini", theirs)], &[], &seen, &Default::default());
    let worn = |ink: i32| -> Vec<&str> {
        let state = [(String::from(r"\mod\ink"), ink)].into();
        read.draws[0].statements.iter().filter(|said| said.register == Some(3) && said.condition.holds(&state)).map(|said| said.resource.as_str()).collect()
    };
    assert_eq!((worn(0), worn(1)), (vec!["resourcefulld"], vec!["resourcestained"]));
}
