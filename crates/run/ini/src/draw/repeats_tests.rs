// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::draw::Over;
use crate::fixture::draws;

const MOD: &str = r"
[Constants]
global $first = 0
global $count = 0
global $part = 0
global $from = 0
global $many = 0

[TextureOverrideComponent0]
hash = 0a0b0c0d
match_first_index = 0
match_index_count = 900
handling = skip
$part = 0
run = CommandListDraw

[TextureOverrideComponent1]
hash = 0a0b0c0e
match_first_index = 0
match_index_count = 300
handling = skip
$part = 1
run = CommandListDraw

[CommandListDraw]
if $part == 0
    $from = 0
    $many = 300
    run = CommandListBatch
    $from = 300
    $many = 600
    run = CommandListBatch
elif $part == 1
    $from = 900
    $many = 90
    run = CommandListBatch
endif

[CommandListBatch]
cs-u5 = ResourceNowRW
run = CustomShaderPose
ResourceNow = copy ResourceNowRW
vs-cb4 = ref ResourceNow
$first = $from
$count = $many
drawindexed = $count, $first, 0
run = CustomShaderGlow

[CustomShaderPose]
cs = Pose.hlsl
dispatch = 1, 1, 1

[CustomShaderGlow]
vs = Glow.hlsl
ps = Glow.hlsl
blend = ADD ONE ONE
depth_write_mask = ZERO
drawindexed = $count, $first, 0

[ResourceNowRW]
type = RWBuffer
format = R32G32B32A32_FLOAT
array = 768
[ResourceNow]
";

#[test]
fn each_run_of_a_list_that_poses_and_draws_draws_its_range_through_its_own_pass_and_glows_over_it() {
    let found = draws(MOD);
    let drawn: Vec<_> = found.calls.iter().map(|call| (call.first_index, call.count, call.written_by.as_deref(), call.shaded.is_some())).collect();
    assert_eq!(drawn, [(0, 300, Some("customshaderpose"), false), (300, 600, Some("customshaderpose~2"), false), (900, 90, Some("customshaderpose"), false)]);
    let over: Vec<_> = found.layers.iter().map(|layer| (layer.first_index, layer.count, matches!(layer.layer, Some(Over::Run(..))))).collect();
    assert_eq!(over, [(0, 300, true), (300, 600, true), (900, 90, true)]);
}
