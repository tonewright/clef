// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use clef::{Ini, Mod, Silent, Whole};

const INI: &str = "namespace = Some\\Mod\n[Constants]\nglobal persist $Hat = 1\nglobal $coat = 3\n[KeySwapHat]\nkey = ctrl H\nback = shift H\ntype = cycle\nwrap = false\n$Hat = 0,1,2\n\
    run = CommandListSay\n[CommandListSay]\n$coat = 0\n[ResourceOut]\n[CustomShaderFill]\ncs = fill.hlsl\ncs-u0 = ResourceOut\ndispatch = 1, 1, 1\n[Present]\nrun = CustomShaderFill\n\
    [TextureOverrideComponent0]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 900\nif ps-t3 == 7 && ps-cb2 == 8\n    drawindexed = 900, 0, 0\nendif\n";

#[test]
fn a_fingerprint_distance_query_is_reported_even_without_a_filter_binding() {
    let ini = "[TextureOverrideA]\nhash = 12345678\nif ps-t7->FingerprintDistance(FilterA) == 0\ndrawindexed = 3, 0, 0\nendif\n[FilterA]\n";
    let own = Mod::open(&xxmi_frameworks::WWMI, vec![Ini::own("mod.ini", ini)]).unwrap();
    let stated = own.ask(&Whole { inis: &["mod.ini"] }, &Silent).unwrap().said.stated.remove(0);
    assert_eq!(stated.fingerprint_queries, ["ps-t7->fingerprintdistance(filtera)"]);
}

#[test]
fn what_an_ini_states_is_told_beside_what_it_does() {
    let own = Mod::open(&xxmi_frameworks::WWMI, vec![Ini::own(r"Mods\A\mod.ini", INI)]).unwrap();
    let stated = own.ask(&Whole { inis: &[r"Mods\A\mod.ini"] }, &Silent).unwrap().said.stated.remove(0);
    assert_eq!((stated.namespace.as_deref(), stated.declared("hat"), stated.declared("coat")), (Some("some\\mod"), Some(1.0), Some(3.0)));
    assert_eq!((stated.textures_read, stated.buffers_read, stated.computes), (vec![3], vec![2], true));
    let [key] = &stated.keys[..] else { panic!("one key") };
    assert_eq!((key.section.as_str(), key.name.as_str(), key.word.as_str()), ("keyswaphat", "KeySwapHat", "Hat"));
    assert_eq!((&key.keys[..], &key.back[..], key.wrap), (&[String::from("ctrl H")][..], &[String::from("shift H")][..], false));
    assert_eq!((key.lists[0].1.as_slice(), key.positions, key.runs_a_list), (&[0.0, 1.0, 2.0][..], 3, true));
    assert_eq!(key.runs.iter().flatten().collect::<Vec<_>>(), ["CommandListSay"]);
}
