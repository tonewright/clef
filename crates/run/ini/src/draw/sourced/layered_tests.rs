// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::draw::Input;
use crate::fixture::draws;

const VEILS: &str = "[TextureOverrideComponent4]
hash = aa
match_first_index = 0
match_index_count = 30
handling = skip
drawindexed = 30, 0, 0
ps-t113 = ResourceAlbedo
run = CustomShaderVeil
ps-t113 = ResourceWeave
run = CustomShaderGlints
[CustomShaderVeil]
ps = Veil.hlsl
blend = ADD ONE INV_SRC_ALPHA
depth_write_mask = zero
run = CommandListDraw
[CustomShaderGlints]
ps = Glints.hlsl
blend = ADD ONE ONE
depth_write_mask = zero
run = CommandListDraw
[CommandListDraw]
drawindexed = 30, 0, 0
[ResourceAlbedo]
filename = Albedo.dds
[ResourceWeave]
filename = Weave.dds
";

#[test]
fn two_layers_over_one_draw_in_one_state_each_read_what_was_bound_just_before_its_own_run() {
    let read = draws(VEILS);
    let worn = |file: &str| {
        let shaded = read.layers.iter().chain(&read.calls).filter_map(|c| c.shaded.as_ref()).find(|s| s.pixel.as_deref() == Some(file));
        shaded.map(|s| (s.inputs.iter().find(|(register, _)| register == "ps-t113").map(|(_, input)| input.clone()), s.differs.clone()))
    };
    assert_eq!(worn("Veil.hlsl"), Some((Some(Input::File(String::from("Albedo.dds"))), Vec::new())));
    assert_eq!(worn("Glints.hlsl"), Some((Some(Input::File(String::from("Weave.dds"))), Vec::new())));
}
