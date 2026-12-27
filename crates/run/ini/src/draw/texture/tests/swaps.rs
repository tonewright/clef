// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_texture_is_joined_to_the_game_texture_it_replaces() {
    let ini = wired(
        0,
        "Textures/Components-0 t=34d0acfd.dds",
        "262dd8c5",
        "this = ResourceTexture0",
    );
    let textures = draws(&ini).textures;

    assert_eq!(textures.len(), 1);
    assert_eq!(textures[0].file, "Textures/Components-0 t=34d0acfd.dds");
    assert_eq!(textures[0].hash.as_deref(), Some("262dd8c5"));
    assert_eq!(textures[0].role, None);
    assert!(textures[0].condition.is_always());
    assert_eq!(textures[0].slot, None);
}

/// The override names its target outright, so the pairing does not depend on
/// `[TextureOverrideFoo]` and `[ResourceFoo]` being spelled alike.
#[test]
fn the_pairing_follows_the_named_target_not_the_section_name() {
    let ini = "\
[ResourceSomethingElse]
filename = Textures/skin.dds

[TextureOverrideTexture0]
hash = 00abc123
this = ResourceSomethingElse
";
    let textures = draws(ini).textures;

    assert_eq!(textures.len(), 1);
    assert_eq!(textures[0].file, "Textures/skin.dds");
}

#[test]
fn a_hash_is_lowercased_so_two_spellings_are_one_slot() {
    let ini = format!(
        "{}{}",
        wired(0, "a.dds", "ABC123", "this = ResourceTexture0"),
        wired(1, "b.dds", "00abc123", "this = ResourceTexture1")
    );
    assert_eq!(slots(&draws(&ini).textures).len(), 1);
}

/// `[TextureOverride*]` redirects buffers too, and one of those is not a
/// texture however much its section name looks like one.
#[test]
fn an_override_that_points_at_a_buffer_is_not_a_texture() {
    let ini = "\
[ResourceBlendBuffer]
type = Buffer
filename = Meshes/Blend.buf

[TextureOverrideBlend]
hash = deadbeef
this = ResourceBlendBuffer
";
    assert!(draws(ini).textures.is_empty());
}

#[test]
fn an_override_with_no_hash_or_no_target_is_dropped() {
    let no_hash = "[ResourceTexture0]\nfilename = a.dds\n\n\
                   [TextureOverrideTexture0]\nthis = ResourceTexture0\n";
    let no_target = "[ResourceTexture0]\nfilename = a.dds\n\n\
                     [TextureOverrideTexture0]\nhash = 00abc123\n";

    assert!(draws(no_hash).textures.is_empty());
    assert!(draws(no_target).textures.is_empty());
}

/// An override may name a resource the ini declares further down, so the join
/// cannot happen as the lines go past.
#[test]
fn an_override_may_name_a_resource_declared_after_it() {
    let ini = "\
[TextureOverrideTexture0]
hash = 00abc123
this = ResourceTexture0

[ResourceTexture0]
filename = late.dds
";
    assert_eq!(draws(ini).textures[0].file, "late.dds");
}

/// Two files, one game texture, a toggle between them. 212 of 512 mods in a
/// real library do this; it is how one body part is drawn several ways.
#[test]
fn two_files_against_one_hash_are_variants_of_one_slot() {
    let ini = format!(
        "[Constants]\nglobal persist $faxing = 0\n\n{}{}",
        wired(
            14,
            "Components-1 t=8b228d89.dds",
            "c6a3d0b6",
            "if $faxing == 0\n    this = ResourceTexture14\nendif"
        ),
        wired(
            15,
            "Components-1 t=8b228d89A.dds",
            "c6a3d0b6",
            "if $faxing == 1\n    this = ResourceTexture15\nendif"
        )
    );

    let slots = slots(&draws(&ini).textures);
    assert_eq!(slots.len(), 1, "one game texture is one slot");
    assert_eq!(slots[0].variants.len(), 2);

    assert_eq!(
        slots[0].live(&state(&[("faxing", 0)])).unwrap().file,
        "Components-1 t=8b228d89.dds"
    );
    assert_eq!(
        slots[0].live(&state(&[("faxing", 1)])).unwrap().file,
        "Components-1 t=8b228d89A.dds"
    );
}

/// A mod drawing bare legs, stockings and fishnets needs a diffuse for each,
/// and switches all four of the slot's maps on the same variable.
#[test]
fn every_map_of_a_component_switches_on_the_same_variable() {
    let mut ini = String::from("[Constants]\nglobal persist $legs = 0\n\n");
    for (i, hash) in ["0000aa11", "0000bb22", "0000cc33", "0000dd44"].iter().enumerate() {
        for (style, value) in [("bare", 0), ("stockings", 1), ("fishnets", 2)] {
            let n = (i * 3 + value as usize) as u32;
            ini.push_str(&wired(
                n,
                &format!("Textures/Components-3 {style}-{hash}.dds"),
                hash,
                &format!("if $legs == {value}\n    this = ResourceTexture{n}\nendif"),
            ));
        }
    }

    let slots = slots(&draws(&ini).textures);
    assert_eq!(slots.len(), 4, "four maps, four slots");

    for (value, style) in [(0, "bare"), (1, "stockings"), (2, "fishnets")] {
        let live: Vec<&str> = slots
            .iter()
            .filter_map(|s| s.live(&state(&[("legs", value)])))
            .map(|b| b.file.as_str())
            .collect();
        assert_eq!(live.len(), 4, "$legs == {value}");
        assert!(
            live.iter().all(|f| f.contains(style)),
            "$legs == {value}: {live:?}"
        );
    }
}

/// A slot every branch declines is a real state — a toggle that hides the part
/// — rather than a failure to read the ini.
#[test]
fn a_slot_no_branch_selects_has_nothing_live() {
    let ini = format!(
        "[Constants]\nglobal persist $legs = 0\n\n{}",
        wired(
            0,
            "a.dds",
            "0000aa11",
            "if $legs == 1\n    this = ResourceTexture0\nendif"
        )
    );
    let slots = slots(&draws(&ini).textures);

    assert!(slots[0].live(&state(&[("legs", 0)])).is_none());
    assert!(slots[0].live(&state(&[("legs", 1)])).is_some());
}

/// The machinery wrapper is dropped the same way it is for a draw call: it has
/// no integer on the right, so it never becomes a condition.
#[test]
fn the_wrapper_an_override_sits_in_does_not_condition_it() {
    let ini = format!(
        "{DETECTOR}{}",
        wired(
            0,
            "a.dds",
            "0000aa11",
            "if $managed_slot_id == $\\modmanageragl\\group_1\\active_slot\n\
             \x20   if $object_detected\n        this = ResourceTexture0\n    endif\nendif",
        )
    );
    assert!(draws(&ini).textures[0].condition.is_always());
}

/// Where a mod names its own textures the section adds nothing, which is the
/// case for most of the library. Pinned so the fallback stays a fallback.
#[test]
fn an_ordinary_hash_bound_texture_is_unchanged_by_any_of_this() {
    let ini = wired(
        0,
        "Textures/Components-1 t=abc12345.dds",
        "abc12345",
        "this = ResourceTexture0",
    );
    let textures = draws(&ini).textures;

    assert_eq!(textures.len(), 1);
    assert_eq!(textures[0].components, [1]);
    assert_eq!(textures[0].role, None);
}

#[test]
fn slots_carry_every_component_their_variants_name() {
    let ini = format!(
        "{}{}",
        wired(
            0,
            "Components-0-2-7 t=aa.dds",
            "a1",
            "this = ResourceTexture0"
        ),
        wired(1, "Components-3 t=bb.dds", "a2", "this = ResourceTexture1")
    );
    let slots = slots(&draws(&ini).textures);

    assert_eq!(slots[0].components, [0, 2, 7]);
    assert_eq!(slots[1].components, [3]);
}

#[test]
fn only_the_files_a_texture_slot_could_hold_are_kept() {
    for good in [
        "a.dds", "a.DDS", "b.png", "c.jpg", "d.jpeg", "e.tga", "f.bmp",
    ] {
        assert!(is_image(good), "{good}");
    }
    for bad in ["Meshes/Position.buf", "a.assets", "mod.ini", "", "dds"] {
        assert!(!is_image(bad), "{bad}");
    }
}

#[test]
fn slots_come_back_in_a_stable_order() {
    let ini = format!(
        "{}{}{}",
        wired(0, "a.dds", "0000cc33", "this = ResourceTexture0"),
        wired(1, "b.dds", "0000aa11", "this = ResourceTexture1"),
        wired(2, "c.dds", "0000bb22", "this = ResourceTexture2")
    );
    let grouped = slots(&draws(&ini).textures);
    let hashes: Vec<&str> = grouped.iter().filter_map(|s| s.hash.as_deref()).collect();
    assert_eq!(hashes, ["0000aa11", "0000bb22", "0000cc33"]);
}

/// Every WWMI export wraps its overrides in `if $object_detected`, and the
/// variable is set by the *component* section at draw time -- so a reader that
/// resolves it from `[Constants]` alone sees 0 and would drop every texture a
/// mod has.
#[test]
fn an_override_gated_on_a_draw_time_variable_is_still_read() {
    let ini = "[Constants]
               global $object_detected = 0

               [TextureOverrideComponent0]
               hash = cc00cc00
               $object_detected = 1
               drawindexed = 3, 0, 0

               [ResourceTexture0]
filename = face.dds

               [TextureOverrideTexture0]
               hash = 0b641668
               match_priority = 0
               if $object_detected
                   this = ResourceTexture0
               endif
";
    let found = draws(ini);
    assert_eq!(found.textures.len(), 1, "the override was dropped");
    let slots = slots(&found.textures);
    // Live either way: whether the object is on screen is the *host's*
    // question, asked per draw, and a reader that answered it from
    // `[Constants]` would drop every texture in the library.
    for value in [0, 1] {
        let live = slots[0].live(&state(&[("$object_detected", value)]));
        assert_eq!(
            live.map(|b| b.file.as_str()),
            Some("face.dds"),
            "at {value}"
        );
    }
}

#[test]
fn a_resource_name_reads_past_a_word_after_it_and_not_a_mark_written_onto_it() {
    for (tail, bound) in [("", true), (" ;n", true), ("   ; the hair", true), (" // the hair", true), (";n", false), ("//the hair", false)] {
        let ini = format!(
            "[TextureOverrideComponent0]\nhash = a1\nmatch_first_index = 0\nmatch_index_count = 12\nps-t2 = ResourceTexture5{tail}\n\
             drawindexed = 12, 0, 0\n[ResourceTexture5]\nfilename = normal.dds\n"
        );
        let found = draws(&ini);
        assert_eq!(found.textures.iter().map(|t| (t.slot, t.file.as_str())).collect::<Vec<_>>(), if bound { vec![(Some(2), "normal.dds")] } else { vec![] }, "for {tail:?}");
    }
}

/// One section that branches between resources, which is not the same as two
/// sections that each name one.
///
/// A mod may write both hairstyles into one override and pick with
/// `$swapvar_hairstyle`; keeping only the first `this` took the branch nobody
/// had selected, and the hair drew the mod's *other* hairstyle. 161 sections
/// over 22 mod folders in a real library are written this way.
#[test]
fn a_section_that_branches_between_resources_keeps_both() {
    let ini = "[Constants]
global persist $swapvar_hairstyle = 0
global $object_detected = 0

[TextureOverrideComponent0]
hash = cc00cc00
$object_detected = 1
drawindexed = 3, 0, 0

[ResourceOriginal]
filename = Textures/original_hair.dds

[ResourceXuanling]
filename = Textures/xuanling_hair.dds

[TextureOverrideHair]
hash = 0bd5d0c3
match_priority = 0
if $object_detected
    if $swapvar_hairstyle == 1
        this = ResourceOriginal
    else
        this = ResourceXuanling
    endif
endif
";
    let found = draws(ini);
    assert_eq!(found.textures.len(), 2, "both branches are read");

    // One slot, two variants: which is live is a question about the variables.
    let slots = slots(&found.textures);
    assert_eq!(slots.len(), 1);

    let picked = |v: i32| {
        slots[0]
            .live(&state(&[("swapvar_hairstyle", v)]))
            .map(|b| b.file.clone())
            .unwrap_or_default()
    };
    assert_eq!(picked(1), "Textures/original_hair.dds");
    assert_eq!(picked(0), "Textures/xuanling_hair.dds");
}

