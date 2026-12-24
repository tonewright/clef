// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::fixture::draws_of;

const SKIN: &str = "[Constants]\nglobal persist $skin = 0\n[KeySkin]\nkey = VK_F1\ntype = cycle\n$skin = 0,1\n";

fn part(k: u32, runs: &str) -> String {
    format!("[TextureOverrideComponent{k}]\nhash = aa\nmatch_first_index = {first}\nhandling = skip\n{runs}vs-cb4 = ResourceBones\ndrawindexed = 3, {first}, 0\n", first = k * 100)
}

#[test]
fn a_draw_names_the_pass_that_last_wrote_its_palette_and_none_where_a_way_to_it_reads_it_unwritten() {
    let pass = |name: &str| format!("[CustomShader{name}]\ncs = {name}.hlsl\ncs-u6 = ResourceBones\ndispatch = 1, 1, 1\n");
    let ini = format!(
        "{SKIN}{}{}{}{}{}[ResourceBones]\n[ResourceSpare]\n",
        part(0, "if $skin == 1\n    run = CustomShaderA\nelse\n    ResourceBones = copy ResourceSpare\nendif\n"),
        part(1, "run = CustomShaderB\n"),
        part(2, "run = CustomShaderA\n"),
        pass("A"),
        pass("B")
    );
    let calls = &draws_of(&[&ini])[0].calls;
    let by = |k: u32| calls.iter().find(|c| c.component == k).and_then(|c| c.written_by.clone());
    assert_eq!([by(0), by(1), by(2)], [None, Some(String::from("customshaderb")), Some(String::from("customshadera"))]);
}
