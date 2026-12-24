// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Program, Stmt};

const INI: &str = "[Constants]
global $ui = 0

[TextureOverrideBody]
hash = 12345678
if $ui == 1
    ResourceTmp = ref ps-t2
    ps-t2 = ref ps-t3
    ps-t3 = ref ResourceTmp
else
    ps-t2 = ResourceA
endif
drawindexed = 1, 0, 0

[ResourceTmp]
[ResourceA]
";

#[test]
fn a_branch_that_only_moves_the_sheets_bound_between_pixel_registers_binds_no_register() {
    let program = Program::read(INI);
    let body = &program.sections.iter().find(|section| section.name == "textureoverridebody").expect("the override").body;
    let Some(Stmt::If(arms)) = body.iter().find(|stmt| matches!(stmt, Stmt::If(_))) else { panic!("{body:?}") };
    let registers = |arm: &[Stmt]| {
        let bound = arm.iter().filter_map(|stmt| match stmt {
            Stmt::Bind { to, .. } => Some(program.index.bindings[*to as usize].as_str()),
            _ => None,
        });
        bound.filter(|name| name.starts_with("ps-t")).count()
    };
    assert_eq!((registers(&arms[0].1), registers(&arms[1].1)), (0, 1));
}
