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

/// The whole point. A converted mod states what a texture is *instead of*
/// naming what it replaces, and 236 of 855 library-bound resources in a real
/// library have no override at all — so requiring one loses them.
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

/// The mesh hash on the component section is not the texture's. Reading it as
/// one would file every texture of a component into a single slot.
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

/// Both paths live on one resource is the ordinary case — 80 of 85 converted
/// files in a real library kept their hash overrides — and it must not read as
/// two slots holding one file.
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

/// The library's own ini clears these between draws. Reading a clear as a
/// declaration would file every role against a resource that does not exist.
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

/// Vendor-neutral on purpose: what carries the meaning is the resource name,
/// not whose namespace it sits in. See `draw::declared_role`.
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

/// The bug this section exists for. A conversion renames the files, so the
/// exporter's `Components-N` prefix and its `t=` hash are both gone and the
/// section is the only thing left saying which part the file paints.
///
/// Measured by the unpainted spike over a real library, before and
/// after, against an identical 3,938 components: **895 drew grey and 862 do**,
/// and the components whose own section named them went from 35 to 1. Ten mods
/// that a preview painted nothing at all on now paint.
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

/// `[TextureOverrideComponent3BC7_UNORM]` narrows a *format*, not a part. Its
/// trailing word is what makes it a different section, and reading the 3 out of
/// it would file a mod's whole texture class against one component.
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

/// The section outranks the exporter's prefix, and only where there is one.
///
/// An assignment written inside `[TextureOverrideComponentN]` binds for *that
/// draw*: a mod may give components 0, 1 and 2 a different light map each,
/// its component-0 sheet named `Components-0-1-2-3-4-5`. Reading the
/// name put it on all six and overwrote what 1 through 5 assign for
/// themselves. Measured over a real library: of 158 assignments, 81 name
/// exactly their own component, 31 name it and others, 3 name it not at all --
/// and 43 name no component, which is where the prefix is still the only thing
/// that speaks.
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

/// A clear declares nothing, so it cannot declare a component either — the
/// section it sits in must not become a claim on the resource it names.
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
