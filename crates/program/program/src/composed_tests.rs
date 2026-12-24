// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Program, Stmt};

const ASSEMBLED: &str = "[TextureOverrideComponent0]\nhash = 46159a16\nrun = CustomShaderAssemble\nps-t0 = ref ResourceFullN\nps-t3 = ref ResourceFullD\ndrawindexed = 3, 0, 0\n\
                         [CustomShaderAssemble]\nvs = Quad.hlsl\nps = Assemble.hlsl\no1 = ref ResourceFullN\no0 = set_viewport ResourceFullD\ndraw = 4, 0\n[ResourceFullD]\n[ResourceFullN]\n";

type Read = (String, Vec<(u32, String)>, bool);

fn composed(ini: &str) -> Vec<Read> {
    Program::read(ini).index.composed.iter().map(|c| (c.shader.clone(), c.targets.clone(), c.alone)).collect()
}

fn into(targets: &[(u32, &str)]) -> Vec<(u32, String)> {
    targets.iter().map(|&(n, name)| (n, name.to_string())).collect()
}

#[test]
fn a_pass_drawing_a_count_of_vertices_into_textures_of_the_mod_s_own_alone_composes_them_by_target() {
    let both = into(&[(0, "resourcefulld"), (1, "resourcefulln")]);
    let shader = String::from("customshaderassemble");
    assert_eq!(composed(ASSEMBLED), [(shader.clone(), both.clone(), true)]);
    let shared = ASSEMBLED.replace("[ResourceFullN]\n", "[ResourceFullN]\n[CommandListClear]\nResourceFullN = copy ResourceFullD\n");
    assert_eq!(composed(&shared), [(shader, both, false)]);
    let read = |from: &str, to: &str| composed(&ASSEMBLED.replace(from, to)).len();
    assert_eq!(read("draw = 4, 0\n", "drawindexed = 4, 0, 0\n"), 0, "a piece of a mesh is drawn into it");
    assert_eq!(read("o1 = ref ResourceFullN\n", "o1 = ref bb\n"), 0, "it draws on the game's picture too");
    assert_eq!(read("o1 = ref ResourceFullN\n", "od = ref ResourceFullN\n"), 0, "it keeps a depth");
    assert_eq!(read("o1 = ref ResourceFullN\n", "if $x == 1\no0 = ref ResourceFullN\nendif\n"), 0, "one target holds either of two");
}

#[test]
fn a_pass_drawing_one_texture_a_register_holds_is_composed_only_once_it_is_asked_for_with_every_pass_drawing_into_it() {
    let one = ASSEMBLED.replace("o1 = ref ResourceFullN\n", "");
    let program = Program::read(&one);
    assert_eq!((program.index.composed.len(), program.index.rendered.len()), (0, 1));
    let shaders = [String::from("customshaderassemble")];
    let live = program.composing(&shaders).expect("a rendered pass");
    assert_eq!((live.index.composed("customshaderassemble").map(|c| c.targets.clone()), live.index.rendered.len()), (Some(into(&[(0, "resourcefulld")])), 0));
    let held = |program: &Program| {
        let registers = program.sections[0].body.iter().filter_map(|stmt| if let Stmt::Bind { to, .. } = stmt { Some(program.index.bindings[*to as usize].clone()) } else { None });
        registers.collect::<Vec<_>>()
    };
    assert_eq!((held(&program), held(&live)), (vec![String::from("ps-t0"), crate::wearing("ps-t3")], vec![String::from("ps-t0"), String::from("ps-t3")]));
    assert!(live.composing(&shaders).is_none());
    let two = one + "[CustomShaderInk]\nvs = Quad.hlsl\nps = Ink.hlsl\no0 = ResourceFullD\ndraw = 4, 0\n";
    let live = Program::read(&two).composing(&shaders).expect("a rendered pass");
    assert_eq!(live.index.composed.iter().map(|c| (c.shader.as_str(), c.alone)).collect::<Vec<_>>(), [("customshaderassemble", false), ("customshaderink", false)]);
}

#[test]
fn a_pass_is_guarded_where_an_arm_that_runs_it_however_deep_writes_what_the_arm_tests() {
    let guarded = |draw: &str, rest: &str| {
        let ini = ASSEMBLED.replace("o1 = ref ResourceFullN\n", "").replace("run = CustomShaderAssemble\n", draw);
        Program::read(&format!("[Constants]\nglobal $page = 0\nglobal $last = 0\n{ini}{rest}")).guarded()
    };
    let assemble = [String::from("customshaderassemble")];
    assert_eq!(guarded("if $last != $page\nrun = CustomShaderAssemble\n$last = $page\nendif\n", ""), assemble);
    let lists = "[CommandListDraw]\nrun = CustomShaderAssemble\nrun = CommandListKeep\n[CommandListKeep]\n$last = $page\n";
    assert_eq!(guarded("if $last != $page\nrun = CommandListDraw\nendif\n", lists), assemble);
    assert!(guarded("if $page == 1\nrun = CustomShaderAssemble\n$last = $page\nendif\n", "").is_empty(), "the arm moves nothing it tests");
    assert!(guarded("if $last != $page\n$last = $page\nendif\nrun = CustomShaderAssemble\n", "").is_empty(), "it draws beside the arm");
}
