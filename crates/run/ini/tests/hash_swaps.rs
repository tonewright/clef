// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_frameworks::WWMI;
use xxmi_ini::draw::texture::{reached, slots, unreached};

const SWAP: &str = r"
[ResourceDress]
filename = dress.dds
[TextureOverrideDress]
hash = 11111111
this = ResourceDress
[TextureOverrideComponent4]
hash = 22222222
match_first_index = 0
match_index_count = 12
";

fn split(statement: &str) -> (usize, usize) {
    let found = xxmi_ini::draws(&WWMI, &format!("{SWAP}{statement}\ndrawindexed = 12, 0, 0\n"));
    let grouped = slots(&found.textures);
    (unreached(&grouped, &found.statements, &WWMI).len(), reached(&grouped, &found.statements, &WWMI).len())
}

#[test]
fn a_sheet_a_statement_names_is_stated_and_a_mask_leaves_its_file_a_swap() {
    assert_eq!(split(r"Resource\RabbitFX\Diffuse = ref ResourceDress"), (0, 1));
    assert_eq!(split("Resource\\RabbitFX\\FXMap = ref ResourceDress\nrun = CommandList\\RabbitFX\\Run"), (1, 0));
    assert_eq!(split("Resource\\RabbitFX\\GlowMap = ref ResourceDress\nrun = CommandList\\RabbitFX\\Run"), (1, 0));
}
