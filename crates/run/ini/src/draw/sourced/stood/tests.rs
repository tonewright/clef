// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use crate::fixture::draws_of;

const INI: &str = "[Constants]\nglobal persist $fx = 0\n[KeyFx]\nkey = VK_F1\ntype = cycle\n$fx = 0,1\n\
    [TextureOverrideComponent6]\nhash = aa\nmatch_first_index = 600\nhandling = skip\nps-t0 = ResourceOwn\n\
    if $fx == 1\n    ResourceNative = ref ps-cb4\n    run = CustomShaderMask\n    ps-cb4 = ref ResourceMasked\n    vs-cb3 = ref ResourceSpare\nendif\n\
    drawindexed = 3, 600, 0\n\
    [CustomShaderMask]\ncs = Mask.hlsl\ncs-cb0 = ref ResourceNative\ncs-u0 = ref ResourceScratch\ndispatch = 4, 1, 1\n\
    ResourceMasked = copy ResourceScratch\n\
    [ResourceScratch]\ntype = RWBuffer\nformat = R32G32B32A32_FLOAT\narray = 256\n[ResourceNative]\n[ResourceMasked]\n[ResourceSpare]\n\
    [ResourceOwn]\nfilename = own.dds\n";

#[test]
fn a_way_binding_at_a_constant_buffer_a_copy_of_what_a_pass_wrote_names_that_pass_under_a_test_partly_of_the_game_s_state_too_and_a_way_binding_the_game_s_none() {
    for ini in [INI.to_string(), INI.replace("if $fx == 1\n", "if $fx == 1 && ps-t8->format == 61\n")] {
        let calls = &draws_of(&[&ini])[0].calls;
        let bound = calls.iter().find(|c| c.component == 6).and_then(|c| c.bound.clone()).expect("its ways followed");
        let stood = |fx: i32| -> Vec<(String, String, Option<String>)> {
            let at = BTreeMap::from([(String::from("fx"), fx)]);
            bound.iter().filter(|b| b.condition.holds(&at)).flat_map(|b| b.stood.clone()).map(|s| (s.at, s.pass, s.rows)).collect()
        };
        assert_eq!((stood(0), stood(1)), (Vec::new(), vec![(String::from("ps-cb4"), String::from("customshadermask"), Some(String::from("resourcescratch")))]), "{ini}");
    }
}

#[test]
fn each_run_of_one_pass_is_a_pass_of_its_own_and_a_draw_names_the_run_it_reads() {
    let twice = INI.replace("drawindexed = 3, 600, 0\n", "drawindexed = 3, 600, 0\nResourceNative = ref ps-cb4\nrun = CustomShaderMask\nps-cb4 = ref ResourceMasked\ndrawindexed = 3, 603, 0\n").replace("if $fx == 1\n", "").replace("ResourceSpare\nendif", "ResourceSpare");
    let draws = &draws_of(&[&twice])[0];
    let read: Vec<Option<usize>> = draws.calls.iter().flat_map(|call| call.bound.iter().flatten()).flat_map(|way| &way.stood).map(|stood| stood.run).collect();
    let runs: Vec<Option<usize>> = draws.components.iter().flat_map(|one| &one.computes).map(|pass| pass.run).collect();
    assert_eq!(read, runs);
    assert!(matches!(read[..], [Some(first), Some(second)] if first != second), "{read:?}");
}
