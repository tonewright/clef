// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::fixture::draws_of;

const INI: &str = "[Constants]
global $map = 0
[ResourceHair]
filename = hair.dds
        [TextureOverrideComponent0]
hash = 11111111
match_first_index = 0
match_index_count = 30
$map = 0
        checktextureoverride = ps-t0
if $map == 1
    ps-t0 = ref ResourceHair
endif
drawindexed = 30, 0, 0
        [TextureOverrideDiffuse]
hash = aaaaaaaa
$map = 1
[TextureOverrideNormal]
hash = bbbbbbbb
$map = 2
";

#[test]
fn a_draw_carries_the_sheet_each_hash_its_check_names_swaps_in() {
    let calls = &draws_of(&[INI])[0].calls;
    let swaps: Vec<_> = calls.iter().flat_map(|call| call.bound.iter().flatten()).flat_map(|way| way.swaps.clone()).collect();
    assert_eq!(swaps, [(0, vec![(0xaaaa_aaaa, String::from("resourcehair"))])]);
}
