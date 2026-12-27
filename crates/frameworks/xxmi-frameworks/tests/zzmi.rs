// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_host::{Host, Scene};
use xxmi_program::Role;
use xxmi_frameworks::ZZMI;

#[test]
fn zzmis_names_are_its_own_and_not_wwmis() {
    let host = Scene::at_rest(&ZZMI);
    for name in [r"\zzmiv1\is_legacy", r"\zzmi\settextures", r"\rabbitfx\h"] {
        assert!(host.framework().owns(name), "{name}");
    }
    for name in [r"\wwmiv1\vg_count", r"\modmanageragl\group_9\active_slot", "mod_enabled"] {
        assert!(!host.framework().owns(name), "{name}");
    }
}

#[test]
fn slotfix_spells_a_mods_roles_and_its_one_list_binds_all_seven() {
    let host = Scene::at_rest(&ZZMI);
    assert_eq!(host.framework().role_of("zzmi", "glowmap"), Some(Role::new("glow")));
    assert_eq!(host.framework().role_of("zzmi", "wenginefx2"), Some(Role::new("wenginefx")));
    assert_eq!(host.framework().role_of("zzmi", "stockingmap"), None);
    let (namespace, roles) = host.framework().sets(r"commandlist\zzmi\settextures").expect("a list that sets sheets");
    assert_eq!((namespace, roles.len()), ("zzmi", 7));
}

#[test]
fn rabbitfx_cuts_in_zzmi_too_but_no_register_is_known_there() {
    let host = Scene::at_rest(&ZZMI);
    assert!(ZZMI.cuts_by(Role::new("fx")));
    assert_eq!(host.framework().sheet(r"commandlist\rabbitfx\run", 17), None);
}
