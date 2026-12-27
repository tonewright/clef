// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

#[test]
fn a_swap_named_for_a_part_and_a_role_paints_that_part_in_that_role_and_no_other_is_given_one() {
    let ini = "[TextureOverrideBodyA]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 900\nhandling = skip\ndrawindexed = 3, 0, 0\n\
               [TextureOverrideBodyADiffuse]\nhash = bb\nthis = ResourceBodyADiffuse\n[ResourceBodyADiffuse]\nfilename = Body.dds\n\
               [TextureOverrideTexture9]\nhash = cc\nthis = ResourceTexture9\n[ResourceTexture9]\nfilename = Other.dds\n";
    let found = crate::fixture::draws(ini);
    let named = found.textures.iter().find(|t| t.resource == "resourcebodyadiffuse").unwrap();
    assert_eq!((named.components.clone(), named.role), (vec![0], Some(xxmi_program::Role::new("diffuse"))));
    assert!(found.statements.iter().any(|s| s.resource == "resourcebodyadiffuse" && s.components == vec![0]));
    assert!(found.textures.iter().find(|t| t.resource == "resourcetexture9").unwrap().components.is_empty());
}
