// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

fn swapped(switches: &[&str]) -> String {
    let mut ini = String::from("[Constants]\n");
    for name in switches {
        ini.push_str(&format!("global persist ${name} = 0\n"));
    }
    ini.push('\n');
    let states: Vec<Vec<i32>> = (0..1usize << switches.len())
        .map(|bits| (0..switches.len()).map(|i| ((bits >> i) & 1) as i32).collect())
        .collect();
    for n in 0..states.len() {
        ini.push_str(&format!("[ResourceSwap{n}]\nfilename = Textures/Components-3 t=dbf9f5a9-{n}.dds\n\n"));
    }
    ini.push_str("[TextureOverride_Texture_dbf9f5a9]\nhash = dbf9f5a9\n");
    for (n, values) in states.iter().enumerate() {
        let test: Vec<String> = switches.iter().zip(values).map(|(name, v)| format!("${name} == {v}")).collect();
        let word = if n == 0 { "if" } else { "elif" };
        ini.push_str(&format!("{word} {}\n    this = ResourceSwap{n}\n", test.join(" && ")));
    }
    ini.push_str("endif\n");
    ini
}

fn every_state(switches: &[&str]) -> Vec<(usize, BTreeMap<String, i32>)> {
    (0..1usize << switches.len())
        .map(|bits| (bits, switches.iter().enumerate().map(|(i, name)| (name.to_string(), ((bits >> i) & 1) as i32)).collect()))
        .collect()
}

#[test]
fn a_hash_swap_under_one_two_or_three_switches_is_one_unreached_slot_with_every_variant() {
    for switches in [&["cloth"][..], &["cloth", "socks"], &["cloth", "socks", "tattoo"]] {
        let found = draws(&swapped(switches));
        let grouped = slots(&found.textures);
        let left = unreached(&grouped, &found.statements, &crate::fixture::WWMI);
        assert_eq!(left.len(), 1, "{switches:?}");
        assert_eq!(left[0].hash.as_deref(), Some("dbf9f5a9"));
        assert_eq!(left[0].components, [3]);
        assert_eq!(left[0].variants.len(), 1 << switches.len());
        for (n, at) in every_state(switches) {
            let live: Vec<&str> = left[0].variants.iter().filter(|v| v.condition.holds(&at)).map(|v| v.file.as_str()).collect();
            assert_eq!(live, [format!("Textures/Components-3 t=dbf9f5a9-{n}.dds")], "{switches:?} at {at:?}");
        }
        assert!(every_placement(&grouped, &found.statements).is_empty());
    }
}

#[test]
fn a_hash_swap_a_statement_names_is_reached() {
    let ini = format!(
        "{}[TextureOverrideComponent3]\nhash = 3d7b9c89\nResource\\RabbitFX\\Diffuse = ref ResourceSwap1\ndrawindexed = 3, 0, 0\n",
        swapped(&["cloth"])
    );
    let found = draws(&ini);
    let grouped = slots(&found.textures);
    assert!(unreached(&grouped, &found.statements, &crate::fixture::WWMI).is_empty());
    assert_eq!(every_placement(&grouped, &found.statements).len(), 2);
}

#[test]
fn a_slot_a_mod_names_by_role_alone_is_not_a_hash_swap() {
    let ini = "[ResourceD]\nfilename = Textures/d.dds\n\n[TextureOverrideComponent3]\nhash = 3d7b9c89\nResource\\RabbitFX\\Diffuse = ref ResourceD\ndrawindexed = 3, 0, 0\n";
    let found = draws(ini);
    assert!(unreached(&slots(&found.textures), &found.statements, &crate::fixture::WWMI).is_empty());
}
