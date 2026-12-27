// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_program::{derived::shader_derived, Program};
use xxmi_framework_table::fixture::LOADER;
use xxmi_eval::conditions;
use xxmi_host::Scene;
use xxmi_kinds::{inputs, kinds};

use crate::conditions::line_of;

const INK: &str = r"
[Constants]
global $aux = 0
global $cloth = 0
global persist $shoe = 0

[KeyShoe]
key = 1
type = cycle
$shoe = 0,1

[ShaderOverrideAux2]
hash = 0fbe7ebba08cd1b0
$aux = 2
post $aux = 0

[TextureOverrideComponent0]
hash = 12345678
match_first_index = 0
match_index_count = 100
run = CommandListBegin
if $cloth == 2
    run = CustomShaderInk
endif

[CommandListBegin]
$cloth = $aux

[CustomShaderInk]
ps = Ink.hlsl
drawindexed = 100, 0, 0
";

fn tested(source: &str) -> Vec<bool> {
    let program = shader_derived(vec![Program::read(source)]).remove(0);
    let inputs = inputs(&kinds(&LOADER, &[&program]), &Scene::at_rest(&LOADER));
    let found = conditions(&program, &Scene::drawing(&LOADER, &program), &inputs);
    let mut ways: Vec<bool> = found.runs(found.entry("textureoverridecomponent0"), line_of(source, "drawindexed = 100, 0, 0")).iter().map(|way| way.tested).collect();
    ways.sort_unstable();
    ways
}

#[test]
fn a_variable_a_shader_override_writes_and_one_assigned_from_it_are_shader_derived_and_one_a_key_lists_or_another_section_writes_is_not() {
    assert_eq!(tested(INK), [true]);
    assert_eq!(tested(&INK.replace("if $cloth == 2", "if $aux == 2")), [true]);
    assert_eq!(tested(&INK.replace("$shoe = 0,1", "$cloth = 0,2")), [false]);
    assert_eq!(tested(&INK.replace("[ShaderOverrideAux2]\nhash = 0fbe7ebba08cd1b0", "[ShaderOverrideAux2]\nhash = 0fbe7ebba08cd1b0\n$shoe = 1\n[TextureOverrideSeen]\nhash = aaaaaaaa")), [false]);
}

#[test]
fn an_arm_is_marked_only_where_its_condition_cannot_hold_at_what_constants_declares_whatever_else_holds() {
    assert_eq!(tested(&INK.replace("if $cloth == 2", "if $shoe == 1 && ($cloth == 2 || $cloth == 10)")), [true]);
    assert_eq!(tested(&INK.replace("if $cloth == 2", "if $shoe == 1 || $cloth == 2")), [false]);
    assert_eq!(tested(&INK.replace("if $cloth == 2", "if $cloth == 0")), [false]);
    assert_eq!(tested(&INK.replace("endif", "else\n    run = CustomShaderInk\nendif")), [false, true]);
    assert_eq!(tested(&INK.replace("global $cloth = 0\n", "")), [false]);
}
