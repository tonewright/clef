// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

/// A `ps-tN` states a register for the component whose section it sits in, and
/// says nothing about any other. Joining it to the hash binding -- whose
/// components come from the *filename* -- stated five body registers,
/// written inside component 3, for components 0, 2 and 6 as well, and painted
/// the hair and face with the legs.
#[test]
fn a_slot_states_its_own_component_and_no_other() {
    let ini = format!(
        "{}
[TextureOverrideComponent3]
if $mod_enabled
    ps-t3 = ResourceTexture0
endif
",
        wired(
            0,
            "Components-0-2-3-6 t=0000aa11.dds",
            "0000aa11",
            "this = ResourceTexture0"
        )
    );
    let found = draws(&ini);

    // The hash binding: what it replaces, on every component the name gives,
    // and no register at all.
    let by_hash = found
        .textures
        .iter()
        .find(|t| t.hash.is_some())
        .expect("the override is read");
    assert_eq!(by_hash.slot, None);
    assert_eq!(by_hash.components, vec![0, 2, 3, 6]);

    // The slot binding: one register, one component, the one that stated it.
    let by_slot = found
        .textures
        .iter()
        .find(|t| t.slot.is_some())
        .expect("the slot is read");
    assert_eq!(by_slot.slot, Some(3));
    assert_eq!(by_slot.components, vec![3]);
    assert_eq!(by_slot.hash, None);
}

/// One file bound in two components states two registers, not one.
#[test]
fn a_file_bound_in_two_components_states_both() {
    let ini = "[ResourceTexture0]
filename = a.dds

               [TextureOverrideComponent1]
hash = a1
match_first_index = 0
               match_index_count = 3
    ps-t1 = ResourceTexture0
               drawindexed = 3, 0, 0

               [TextureOverrideComponent4]
hash = a1
match_first_index = 3
               match_index_count = 3
    ps-t2 = ResourceTexture0
               drawindexed = 3, 3, 0
";
    let mut seen: Vec<(Option<u32>, Vec<u32>)> = draws(ini)
        .textures
        .iter()
        .map(|t| (t.slot, t.components.clone()))
        .collect();
    seen.sort();
    assert_eq!(seen, vec![(Some(1), vec![1]), (Some(2), vec![4])]);
}

/// A trailing comment is optional and usually absent -- 46,226 of 46,244
/// `ps-tN`/`this` values in a real library are bare -- so every form has to
/// read the same. Taking the whole value named a resource no ini declares,
/// and the texture silently vanished.
#[test]
fn a_slot_bound_with_a_trailing_comment_still_names_its_resource() {
    let ini = "[TextureOverrideComponent4]
               hash = a38211d3
               match_first_index = 0
               match_index_count = 12
                   ps-t0 = ResourceTexture5 ;n
                   ps-t3 = ResourceTexture8 ;d
                   drawindexed = 12, 0, 0

               [ResourceTexture5]
filename = Textures/normal.dds

               [ResourceTexture8]
filename = Textures/diffuse.dds
";
    let mut seen: Vec<(Option<u32>, String)> = draws(ini)
        .textures
        .iter()
        .map(|t| (t.slot, t.file.clone()))
        .collect();
    seen.sort();
    assert_eq!(
        seen,
        vec![
            (Some(0), "Textures/normal.dds".to_string()),
            (Some(3), "Textures/diffuse.dds".to_string()),
        ]
    );
}

/// RabbitFX's stable-slot wiring writes no `[TextureOverrideTexture*]` at all,
/// so the resource's only file is the one its own section names.
#[test]
fn a_register_stated_on_a_resource_no_override_claims_still_places() {
    const STATED: &str = r"
[ResourceLegs]
filename = Textures/Legs.dds

[TextureOverrideComponent3]
hash = 46159a16
match_first_index = 0
match_index_count = 12
    ps-t2 = ResourceLegs
    drawindexed = 12, 0, 0
";
    let out = placed(STATED, &[]);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].file, "Textures/Legs.dds");
    assert_eq!(out[0].register, Some(2));
    assert_eq!(out[0].components, [3]);
    assert_eq!(out[0].hash, None);
}

const LEGACY: &str = r"
[ResourceFX]
filename = Textures/FX.dds

[ResourceMask]
filename = Textures/Mask.dds

[TextureOverrideComponent3]
hash = 46159a16
match_first_index = 0
match_index_count = 12
if $glow == 1
    ps-t17 = ResourceFX
endif
    ps-t18 = ResourceMask
    run = CommandList\RabbitFX\Run
    drawindexed = 12, 0, 0
";

#[test]
fn a_register_rabbitfx_run_reads_is_the_role_it_reads_it_as() {
    let on = placed(LEGACY, &[("glow", 1)]);
    let roles: Vec<_> = on.iter().map(|p| (p.file.as_str(), p.role, p.register, p.components.clone())).collect();
    assert_eq!(
        roles,
        [
            ("Textures/FX.dds", Some(Role::new("glow")), None, vec![3]),
            ("Textures/Mask.dds", Some(Role::new("cutoutmap")), None, vec![3]),
        ]
    );
    let off = placed(LEGACY, &[("glow", 0)]);
    assert_eq!(off.len(), 1);
    assert_eq!(off[0].role, Some(Role::new("cutoutmap")));
}

#[test]
fn a_register_seventeen_without_rabbitfx_run_stays_a_register() {
    let bare = LEGACY.replace("    run = CommandList\\RabbitFX\\Run\n", "");
    let out = placed(&bare, &[("glow", 1)]);
    let registers: Vec<_> = out.iter().map(|p| (p.role, p.register)).collect();
    assert_eq!(registers, [(None, Some(17)), (None, Some(18))]);
}

type Said = (Option<Role>, Option<u32>, Vec<u32>, bool);

fn said(ini: &str) -> Vec<Said> {
    draws(ini)
        .statements
        .into_iter()
        .map(|s| (s.role, s.register, s.components, s.condition.is_always()))
        .collect()
}

#[test]
fn a_rabbitfx_register_on_another_component_than_a_different_declared_role_keeps_its_sheet() {
    let ini = r"
[ResourceFX]
filename = Textures/FX.dds

[TextureOverrideComponent0]
hash = 11111111
match_first_index = 0
match_index_count = 12
    Resource\RabbitFX\FXMap = ref ResourceFX
    drawindexed = 12, 0, 0

[TextureOverrideComponent3]
hash = 46159a16
match_first_index = 12
match_index_count = 12
    ps-t17 = ResourceFX
    run = CommandList\RabbitFX\Run
    drawindexed = 12, 12, 0
";
    assert_eq!(
        said(ini),
        [(Some(Role::new("fx")), None, vec![0], true), (Some(Role::new("fx")), None, vec![3], true)]
    );
}

#[test]
fn a_rabbitfx_register_leaves_the_reach_and_branch_of_a_role_declared_elsewhere_alone() {
    let ini = r"
[Constants]
global persist $x = 0

[ResourceFX]
filename = Textures/Components-0-2-3 t=aabbccdd.dds

[TextureOverrideGlow]
hash = 22222222
if $x == 1
    Resource\RabbitFX\GlowMap = ref ResourceFX
endif

[TextureOverrideComponent3]
hash = 46159a16
match_first_index = 0
match_index_count = 12
    ps-t17 = ResourceFX
    run = CommandList\RabbitFX\Run
    drawindexed = 12, 0, 0
";
    assert_eq!(
        said(ini),
        [(Some(Role::new("glow")), None, vec![], false), (Some(Role::new("glow")), None, vec![3], true)]
    );
}

#[test]
fn a_role_the_author_declared_outranks_the_rabbitfx_register() {
    let declared = LEGACY.replace(
        "    ps-t18 = ResourceMask\n",
        "    ps-t18 = ResourceMask\n    Resource\\RabbitFX\\FXMap = ref ResourceMask\n",
    );
    let out = placed(&declared, &[("glow", 0)]);
    assert_eq!(out.len(), 1);
    assert_eq!((out[0].role, out[0].register), (Some(Role::new("fx")), None));
}
