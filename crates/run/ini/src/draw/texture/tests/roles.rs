// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_declared_role_is_read_onto_the_binding_that_names_the_same_resource() {
    let ini = format!(
        "{}\nResource\\RabbitFX\\Diffuse = ref ResourceTexture0\n",
        wired(0, "a.dds", "00abc123", "this = ResourceTexture0")
    );
    let textures = draws(&ini).textures;

    assert_eq!(textures.len(), 1);
    assert_eq!(textures[0].role, Some(Role::new("diffuse")));
    assert_eq!(textures[0].hash.as_deref(), Some("00abc123"));
}

#[test]
fn a_resource_bound_only_through_a_library_is_still_a_texture() {
    let ini = "\
[ResourceTexture7]
filename = Textures/Components-3 t=1a2b3c4d.dds

[TextureOverrideComponent3]
hash = 2819cef7
Resource\\RabbitFX\\Diffuse = ref ResourceTexture7
run = Commandlist\\RabbitFX\\SetTextures
drawindexed = 2544, 69171, 0
";
    let textures = draws(ini).textures;

    assert_eq!(textures.len(), 1);
    assert_eq!(textures[0].file, "Textures/Components-3 t=1a2b3c4d.dds");
    assert_eq!(textures[0].hash, None);
    assert_eq!(textures[0].role, Some(Role::new("diffuse")));
    assert_eq!(textures[0].components, [3]);
}

#[test]
fn the_component_sections_own_hash_is_not_taken_as_the_textures() {
    let ini = "\
[ResourceTexture0]
filename = Textures/Components-0 t=aa.dds
[ResourceTexture1]
filename = Textures/Components-0 t=bb.dds

[TextureOverrideComponent0]
hash = 2819cef7
Resource\\RabbitFX\\Diffuse = ref ResourceTexture0
Resource\\RabbitFX\\Lightmap = ref ResourceTexture1
drawindexed = 10, 0, 0
";
    let grouped = slots(&draws(ini).textures);
    assert_eq!(grouped.len(), 2);
    assert!(grouped.iter().all(|s| s.hash.is_none()));
    assert_eq!(
        grouped.iter().filter_map(|s| s.role).collect::<Vec<_>>(),
        [Role::new("diffuse"), Role::new("lightmap")]
    );
}

#[test]
fn a_resource_with_both_a_hash_and_a_role_is_one_slot() {
    let ini = format!(
        "{}\nResource\\RabbitFX\\Normalmap = ref ResourceTexture0\n",
        wired(0, "a.dds", "00abc123", "this = ResourceTexture0")
    );
    let grouped = slots(&draws(&ini).textures);

    assert_eq!(grouped.len(), 1);
    assert_eq!(grouped[0].role, Some(Role::new("normalmap")));
    assert_eq!(grouped[0].hash.as_deref(), Some("00abc123"));
}

#[test]
fn clearing_a_library_resource_declares_nothing() {
    let ini = "\
[ResourceTexture0]
filename = a.dds

[CommandListSetTextures]
Resource\\RabbitFX\\Diffuse = null
ResourceDiffuse = null
";
    assert!(draws(ini).textures.is_empty());
}

#[test]
fn any_namespace_offering_the_same_names_reads_the_same_way() {
    let ini = "\
[ResourceTexture0]
filename = a.dds

[TextureOverrideComponent0]
Resource\\SomeOtherLib\\Lightmap = ref ResourceTexture0
";
    let textures = draws(ini).textures;
    assert_eq!(textures.len(), 1);
    assert_eq!(textures[0].role, Some(Role::new("lightmap")));
}

#[test]
fn a_role_is_read_whatever_its_case() {
    for spelling in ["GlowMap", "glowmap", "GLOWMAP", "Glowmap"] {
        let ini = format!(
            "[ResourceTexture0]\nfilename = a.dds\n\n\
             [TextureOverrideComponent0]\nResource\\RabbitFX\\{spelling} = ref ResourceTexture0\n"
        );
        let textures = draws(&ini).textures;
        assert_eq!(textures.len(), 1, "{spelling}");
        assert_eq!(textures[0].role, Some(Role::new("glow")), "{spelling}");
    }
}

#[test]
fn a_role_bound_inside_a_component_section_claims_that_component() {
    let ini = "\
[ResourceTexture3Diff]
filename = Textures/3Diff.dds

[TextureOverrideComponent3]
hash = 8d8097bc
Resource\\RabbitFX\\Diffuse = ref ResourceTexture3Diff
";
    let textures = draws(ini).textures;

    assert_eq!(textures.len(), 1);
    assert_eq!(textures[0].components, [3]);
}

#[test]
fn a_resource_stated_as_two_roles_is_both() {
    let ini = r"
[ResourceMask]
filename = Textures/mask.dds

[TextureOverrideComponent4]
hash = 8d8097bc
Resource\RabbitFX\GlowMap = ref ResourceMask
Resource\RabbitFX\FXMap = ref ResourceMask
run = CommandList\RabbitFX\Run
";
    let statements = draws(ini).statements;
    let roles: Vec<_> = statements.iter().filter(|s| s.resource == "resourcemask").map(|s| (s.role, s.components.clone())).collect();
    assert_eq!(roles, [(Some(Role::new("glow")), vec![4]), (Some(Role::new("fx")), vec![4])]);
}

#[test]
fn a_resource_bound_in_three_component_sections_claims_all_three() {
    let ini = "\
[ResourceTexture0]
filename = shared.dds

[TextureOverrideComponent5]
Resource\\RabbitFX\\Diffuse = ref ResourceTexture0

[TextureOverrideComponent1]
Resource\\RabbitFX\\Diffuse = ref ResourceTexture0

[TextureOverrideComponent4]
Resource\\RabbitFX\\Diffuse = ref ResourceTexture0
";
    let textures = draws(ini).textures;

    assert_eq!(textures.len(), 1);
    assert_eq!(textures[0].components, [1, 4, 5]);
}

#[test]
fn a_format_filter_that_starts_like_a_component_section_claims_nothing() {
    let ini = "\
[ResourceTexture0]
filename = a.dds

[TextureOverrideComponent3BC7_UNORM]
match_format = BC7_UNORM
Resource\\RabbitFX\\Diffuse = ref ResourceTexture0
";
    let textures = draws(ini).textures;

    assert_eq!(textures.len(), 1);
    assert!(textures[0].components.is_empty());
}

#[test]
fn a_role_bound_at_no_component_depth_claims_nothing() {
    let ini = "\
[ResourceTexture0]
filename = a.dds

[CommandListSetTextures]
Resource\\RabbitFX\\Diffuse = ref ResourceTexture0
";
    let textures = draws(ini).textures;

    assert_eq!(textures.len(), 1);
    assert!(textures[0].components.is_empty());
}

#[test]
fn the_section_outranks_the_filename_prefix_that_disagrees() {
    let ini = "[ResourceTexture0]
filename = Textures/Components-0-2 t=1a2b3c4d.dds

[TextureOverrideComponent6]
Resource\\RabbitFX\\Diffuse = ref ResourceTexture0
";
    let textures = draws(ini).textures;

    assert_eq!(textures.len(), 1);
    assert_eq!(textures[0].components, [6]);

    // And with no section to speak, the prefix is all there is.
    let loose = "[ResourceTexture0]
filename = Textures/Components-0-2 t=1a2b3c4d.dds

[SomeCommandList]
Resource\\RabbitFX\\Diffuse = ref ResourceTexture0
";
    assert_eq!(draws(loose).textures[0].components, [0, 2]);
}

#[test]
fn clearing_a_library_resource_inside_a_component_section_claims_nothing() {
    let ini = "\
[ResourceTexture0]
filename = a.dds

[TextureOverrideComponent2]
Resource\\RabbitFX\\Diffuse = null
";
    assert!(draws(ini).textures.is_empty());
}

#[test]
fn a_role_line_names_its_resource_past_any_option_word_and_a_comment_after_it() {
    let found = draws(
        "
[TextureOverrideComponent3]
Resource\\RabbitFX\\Normalmap = REFERENCE ResourceTexture6 ;17d03603
drawindexed = 100, 0, 0

[ResourceTexture6]
filename = Textures/norm.dds
",
    );
    let said = found
        .statements
        .iter()
        .find(|s| s.role == Some(Role::new("normalmap")))
        .expect("the role was read");
    assert_eq!(said.resource, "resourcetexture6");
}
