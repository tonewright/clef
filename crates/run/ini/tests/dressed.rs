// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_frameworks::{WWMI, ZZMI};
use xxmi_ini::eval::Seen;
use xxmi_ini::{draws, draws_of, drawn as drawn_by, read_together_beside};
use xxmi_syntax::link::Registry;

const FACE: &str = "[Constants]
global persist $hair = 0

[TextureOverrideEvelynFaceIB]
hash = ddf4efa6
match_priority = 0
if $hair == 0
Resource\\ZZMI\\Diffuse = ref ResourceFaceDiffuse
elif $hair == 1
Resource\\ZZMI\\Diffuse = ref ResourceFaceDiffuse21
endif
run = CommandList\\ZZMI\\SetTextures

[ResourceFaceDiffuse]
filename = FaceDiffuse.dds
[ResourceFaceDiffuse21]
filename = FaceDiffuse21.dds
";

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

#[test]
fn a_section_that_only_retextures_an_object_of_the_game_is_a_part_of_the_game_s_own() {
    let found = draws(&ZZMI, FACE);
    assert_eq!(found.components.len(), 1);
    assert_eq!(found.components[0].own.as_deref(), Some("face"));
    assert_eq!(found.components[0].hash.as_deref(), Some("ddf4efa6"));
    assert!(!found.components[0].ranged);
    assert!(found.calls.is_empty());
    assert!(!found.statements.is_empty());
    assert!(found.statements.iter().all(|said| said.components == [found.components[0].id]));
}

#[test]
fn a_part_the_mod_draws_keeps_its_number_and_a_dressed_one_takes_the_next() {
    let found = draws(&ZZMI, BODY);
    let ids: Vec<(u32, Option<&str>)> = found.components.iter().map(|c| (c.id, c.own.as_deref())).collect();
    assert_eq!(ids, [(0, None), (1, Some("hair"))]);
}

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

#[test]
fn two_marked_index_buffers_say_nothing_of_whose_swaps_they_are() {
    let two = MAKEUP.replace("[TextureOverridemakeupDiffuse]", "[TextureOverrideBodyIB]
hash = 11111111

[TextureOverridemakeupDiffuse]");
    assert!(draws(&ZZMI, &two).components.is_empty());
}

#[test]
fn a_section_that_rebinds_a_vertex_buffer_is_no_dressing_of_the_game_s_object() {
    let rebinding = FACE.replace("match_priority = 0", "vb0 = ResourceFacePosition");
    assert!(draws(&ZZMI, &rebinding).components.is_empty());
}

#[test]
fn a_framework_that_does_not_dress_reads_no_such_part() {
    assert!(draws(&WWMI, FACE).components.is_empty());
}

#[test]
fn a_range_another_ini_of_the_mod_draws_is_no_part_of_the_game_s_own() {
    let drawn = "[TextureOverrideBodyA]
hash = 33333333
match_first_index = 0
handling = skip
drawindexed = 12, 0, 0
";
    let dressing = r"[TextureOverrideBodyA]
hash = 33333333
match_first_index = 0
Resource\ZZMI\Diffuse = ref ResourceBody

[ResourceBody]
filename = Body.dds
";
    let alone = read_together_beside(&ZZMI, &[&Registry::default()], &[(r"Mods\A\Textures\t.ini", dressing)], &[], &Seen::default(), &Default::default());
    assert!(alone.draws[0].components.iter().any(|c| c.own.is_some() && c.ranged && c.match_first_index == 0));
    let beside = read_together_beside(&ZZMI, &[&Registry::default()], &[(r"Mods\A\Textures\t.ini", dressing)], &[], &Seen::default(), &drawn_by(&ZZMI, drawn));
    assert!(beside.draws[0].components.iter().all(|c| c.own.is_none()));
    assert!(draws_of(&ZZMI, &[drawn, dressing])[1].components.iter().all(|c| c.own.is_none()));
}
