// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::runs::runs;

#[test]
fn a_custom_shader_puts_back_the_targets_and_the_depth_it_bound_as_it_returns() {
    let source = "
[TextureOverrideBody]
hash = 12345678
run = CustomShaderCapture
drawindexed = 3, 0, 0

[CustomShaderCapture]
ps = Capture.hlsl
o0 = ResourceColor
od = ResourceDepth
drawindexed = 6, 0, 0

[ResourceColor]
[ResourceDepth]
";
    let drawn = runs(source, "TextureOverrideBody", "drawindexed = 3, 0, 0");
    assert!(drawn.iter().all(|(_, bound)| bound.iter().all(|(slot, _)| slot != "o0" && slot != "od")), "{drawn:?}");
    let captured = runs(source, "TextureOverrideBody", "drawindexed = 6, 0, 0");
    assert!(captured.iter().all(|(_, bound)| bound.iter().any(|(slot, _)| slot == "od")), "{captured:?}");
}
