// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Program, Stmt};

const KEYED: &str = "[Constants]\nglobal $grow = 0.0\nglobal $active = 0\nglobal $applied = 0\nglobal $seen = 0\n\
[Present]\npost $active = 0\npost x100 = $grow\nif $grow != 0\n    post $active = 1\nendif\npost $applied = 0\n\
[CommandListResolve]\nif $active == 1\n    if $applied == 0\n        run = CommandListApply\n    endif\n    vb0 = ResourceKeyed\nelse\n    vb0 = ResourcePosition\nendif\n\
[CommandListApply]\nrun = CustomShaderKeys\n$applied = 1\n\
[CustomShaderKeys]\ncs = Keys.hlsl\ndispatch = 1, 1, 1\n[ResourcePosition]\n[ResourceKeyed]\n";

fn resolved(ini: &str) -> Vec<&'static str> {
    let program = Program::read(ini);
    let body = &program.sections.iter().find(|section| section.name == "commandlistresolve").expect("the list").body;
    body.iter().map(|stmt| match stmt {
        Stmt::If(_) => "if",
        Stmt::Bind { .. } => "bind",
        Stmt::Run { .. } => "run",
        _ => "other",
    }).collect()
}

#[test]
fn a_gate_set_only_where_a_lane_is_moved_opens_into_its_arm_then_what_it_binds_at_rest() {
    let unelsed = KEYED.replace("    if $applied == 0\n        run = CommandListApply\n    endif\n    vb0 = ResourceKeyed\nelse\n    vb0 = ResourcePosition\n", "    run = CommandListApply\n");
    let laned_under = KEYED.replace("post x100 = $grow\nif $grow != 0\n", "if $grow != 0\n    post x100 = $grow\n");
    let indexed = KEYED.replace("vb0 =", "ib =");
    assert_eq!([resolved(KEYED), resolved(&unelsed), resolved(&laned_under)], [vec!["if", "bind", "bind"], vec!["run"], vec!["if", "bind", "bind"]]);
    assert_eq!(resolved(&indexed), ["if", "bind", "other", "bind", "other"]);
}

#[test]
fn a_gate_set_or_read_otherwise_or_whose_else_leaves_what_its_arm_binds_is_left_as_it_is() {
    let cases = [
        ("past", KEYED.replace("if $grow != 0", "if $grow > 0.5")),
        ("unbound", KEYED.replace("else\n    vb0 = ResourcePosition\n", "vb0 = ResourcePosition\nelse\n")),
        ("unlaned", KEYED.replace("post x100 = $grow\n", "post $seen = $grow\n")),
        ("always", KEYED.replace("post $applied = 0\n", "post $active = 1\n")),
        ("cleared under", KEYED.replace("    post $active = 1\n", "    post $active = 0\n    post $active = 1\n")),
        ("two", KEYED.replace("    post $active = 1\n", "    post $active = 2\n")),
        ("read", KEYED.replace("post $applied = 0\n", "post $seen = $active\n")),
        ("tested", KEYED.replace("post $applied = 0\n", "if $active > 0\n    $applied = 0\nendif\n")),
        ("set elsewhere", KEYED.replace("$applied = 1\n", "$active = 1\n")),
    ];
    for (case, ini) in cases {
        assert_eq!(resolved(&ini), ["if"], "{case}");
    }
}
