// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_frameworks::ZZMI;
use xxmi_ini::draws;
use xxmi_meshes::by_set;

const BODY: &str = "[TextureOverrideEvelynBodyIB]
hash = 11111111
match_first_index = 0
match_index_count = 12
drawindexed = 12, 0, 0

[TextureOverrideEvelynHairIB]
hash = 22222222
Resource\\ZZMI\\Diffuse = ref ResourceHair

[ResourceHair]
filename = Hair.dds
";

const MAKEUP: &str = "[Constants]
global persist $makeup = 0
global $active = 0

[TextureOverrideFaceIB]
hash = 6467d6c6
run = CommandListSkinTexture
$active = 1

[TextureOverridemakeupDiffuse]
hash = 05b25205
if $makeup == 1
	this = ResourceDefault
endif
if $makeup == 0
	this = ResourceHead
endif

[ResourceHead]
filename = HeadDiffuse.dds

[ResourceDefault]
filename = DefaultDiffuse.dds
";

const RANGES: &str = r"[TextureOverrideVelinaBodyA]
hash = 11111111
match_first_index = 0
drawindexed = 12, 0, 0

[TextureOverrideVelinaBodyB]
hash = 11111111
match_first_index = 12
Resource\ZZMI\Diffuse = ref ResourceHair

[TextureOverrideVelinaFaceA]
hash = 2414f4b9
match_first_index = 0
Resource\ZZMI\Diffuse = ref ResourceFace

[TextureOverrideVelinaFaceB]
hash = 2414f4b9
match_first_index = 7182
Resource\ZZMI\Diffuse = ref ResourceFace

[ResourceHair]
filename = Hair.dds
[ResourceFace]
filename = Face.dds
";

#[test]
fn an_index_buffer_marked_beside_texture_swaps_is_the_part_those_swaps_are_for() {
    let sets = by_set(&draws(&ZZMI, MAKEUP));
    let named: Vec<(&str, usize, usize)> = sets.iter().map(|(name, found)| (name.as_str(), found.components.len(), found.textures.len())).collect();
    assert_eq!(named, [("", 0, 0), ("face", 1, 2)]);
    assert_eq!(sets[1].1.textures[0].components, [0]);
}

#[test]
fn an_ini_gives_the_parts_it_dresses_beside_the_sets_it_draws() {
    let sets = by_set(&draws(&ZZMI, BODY));
    let named: Vec<(&str, usize, usize)> = sets.iter().map(|(name, found)| (name.as_str(), found.calls.len(), found.components.len())).collect();
    assert_eq!(named, [("", 1, 1), ("hair", 0, 1)]);
    let hair = &sets[1].1;
    assert_eq!(hair.components[0].id, 0);
    assert_eq!(hair.statements.len(), 1);
    assert_eq!(hair.textures.len(), 1);
    assert!(sets[0].1.statements.is_empty());
}

#[test]
fn ranges_of_an_object_the_mod_draws_nothing_of_are_one_part_of_the_game_s_own_and_a_range_of_its_own_mesh_is_not() {
    let sets = by_set(&draws(&ZZMI, RANGES));
    let named: Vec<(&str, Vec<(u32, u32)>)> =
        sets.iter().map(|(name, found)| (name.as_str(), found.components.iter().map(|c| (c.id, c.match_first_index)).collect())).collect();
    assert_eq!(named, [("", vec![(0, 0)]), ("face", vec![(0, 0), (1, 7182)])]);
}
