// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Program, Rendered, Source, Stmt};

const COMPOSITE: &str = "[TextureOverrideComponent0]\nhash = 46159a16\nps-t3 = ResourceBase\nrun = CustomShaderComposite\nps-t3 = ref ResourceComposite\nif $x == 1\n    ps-t4 = ref ResourceComposite\nendif\ndrawindexed = 3, 0, 0\n\
                         [CustomShaderComposite]\nvs = C.hlsl\nps = C.hlsl\no0 = set_viewport no_view_cache ResourceComposite\ndraw = 4, 0\n[ResourceComposite]\n[ResourceBase]\nfilename = Base.dds\n";

fn binds_of(program: &Program, resource: &str) -> Vec<String> {
    fn bound(body: &[Stmt], at: u32, out: &mut Vec<u32>) {
        for stmt in body {
            match stmt {
                Stmt::Bind { to, from: Source::Binding(from), .. } if *from == at => out.push(*to),
                Stmt::If(arms) => arms.iter().for_each(|(_, arm)| bound(arm, at, out)),
                _ => {}
            }
        }
    }
    let Some(at) = program.index.bindings.iter().position(|name| name == resource) else { return Vec::new() };
    let mut to = Vec::new();
    program.sections.iter().for_each(|section| bound(&section.body, at as u32, &mut to));
    let reads = |name: &String| xxmi_syntax::slot(name).is_none_or(|(register, _)| !register.writes());
    let mut named: Vec<String> = to.into_iter().map(|to| program.index.bindings[to as usize].clone()).filter(reads).collect();
    named.sort();
    named
}

fn kept(registers: &[&str]) -> Vec<String> {
    registers.iter().map(|register| register.to_string()).collect()
}

#[test]
fn a_register_bound_to_a_texture_its_own_drawing_pass_draws_into_keeps_what_it_held_and_says_where_the_texture_is_worn() {
    let program = Program::read(COMPOSITE);
    let marks = binds_of(&program, "resourcecomposite");
    assert_eq!((&marks, binds_of(&program, "resourcebase")), (&vec![crate::wearing("ps-t3"), crate::wearing("ps-t4")], kept(&["ps-t3"])));
    assert!(marks[0] != marks[1] && marks.iter().all(|mark| xxmi_syntax::slot(mark).is_none() && !xxmi_syntax::is_resource(mark)));
    assert_eq!(program.index.rendered, [Rendered { shader: String::from("customshadercomposite"), target: String::from("resourcecomposite"), at: kept(&["ps-t3", "ps-t4"]), alone: true, draws: program.index.rendered[0].draws.clone() }]);
    assert_eq!(program.index.rendered("customshadercomposite"), program.index.rendered.first());
    let shown = Program::read(&COMPOSITE.replace("no_view_cache ResourceComposite\n", "bb\n"));
    assert_eq!((binds_of(&shown, "resourcecomposite"), shown.index.rendered.len()), (kept(&["ps-t3", "ps-t4"]), 0));
    let computed = Program::read(&COMPOSITE.replace("vs = C.hlsl\nps = C.hlsl\n", "cs = C.hlsl\n").replace("draw = 4, 0\n", "dispatch = 1, 1, 1\n"));
    assert_eq!((binds_of(&computed, "resourcecomposite"), computed.index.rendered.len()), (kept(&["ps-t3", "ps-t4"]), 0));
    let mixed = Program::read(&COMPOSITE.replace("draw = 4, 0\n", "o1 = bb\ndraw = 4, 0\n"));
    assert_eq!((binds_of(&mixed, "resourcecomposite"), mixed.index.rendered.len()), (kept(&["ps-t3", "ps-t4"]), 0));
    let undrawn = Program::read(&COMPOSITE.replace("draw = 4, 0\n", ""));
    assert_eq!((binds_of(&undrawn, "resourcecomposite"), undrawn.index.rendered.len()), (kept(&["ps-t3", "ps-t4"]), 0));
}

#[test]
fn a_pass_s_own_inputs_and_another_stage_s_keep_the_texture_and_every_shader_drawing_it_is_named() {
    let read = COMPOSITE.replace("[CustomShaderComposite]\n", "[CommandListBake]\ncs-t0 = ResourceComposite\n[CustomShaderShow]\nps-t100 = ResourceComposite\no0 = bb\ndraw = 4, 0\n[CustomShaderComposite]\n");
    assert_eq!(binds_of(&Program::read(&read), "resourcecomposite"), [String::from("cs-t0"), String::from("ps-t100"), crate::wearing("ps-t3"), crate::wearing("ps-t4")]);
    let two = String::from(COMPOSITE) + "[CustomShaderClear]\nvs = C.hlsl\nps = Clear.hlsl\no0 = ResourceComposite\ndraw = 4, 0\n";
    let shaders: Vec<(String, String, bool)> = Program::read(&two).index.rendered.iter().map(|r| (r.shader.clone(), r.target.clone(), r.alone)).collect();
    assert_eq!(shaders, [(String::from("customshaderclear"), String::from("resourcecomposite"), false), (String::from("customshadercomposite"), String::from("resourcecomposite"), false)]);
}

#[test]
fn a_texture_another_section_writes_is_not_the_pass_s_alone() {
    let alone = |ini: &str| Program::read(ini).index.rendered[0].alone;
    let unordered = COMPOSITE.replace("[ResourceComposite]\n", "[CommandListClear]\ncs-u0 = ResourceComposite\n[ResourceComposite]\n");
    let copied = COMPOSITE.replace("[ResourceComposite]\n", "[CommandListCopy]\nResourceComposite = copy ResourceBase\n[ResourceComposite]\n");
    let read_only = COMPOSITE.replace("[ResourceComposite]\n", "[CommandListRead]\nps-t9 = ResourceComposite\n[ResourceComposite]\n");
    assert_eq!([alone(&unordered), alone(&copied), alone(&read_only)], [false, false, true]);
}

#[test]
fn a_texture_named_through_the_ini_s_own_namespace_is_one_name() {
    let spaced = String::from("namespace = Lily\\Master\n") + &COMPOSITE.replace("o0 = set_viewport no_view_cache ResourceComposite\n", "o0 = set_viewport no_view_cache Resource\\Lily\\Master\\Composite\n");
    let program = Program::read(&spaced);
    assert_eq!((binds_of(&program, "resourcecomposite").len(), program.index.rendered.len()), (2, 1));
}
