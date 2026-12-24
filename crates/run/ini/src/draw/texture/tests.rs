// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use super::*;
use crate::fixture::draws;
use crate::draw::{Compare, Condition, Term};

fn state(pairs: &[(&str, i32)]) -> BTreeMap<String, i32> {
    pairs.iter().map(|(k, v)| ((*k).into(), *v)).collect()
}

/// The wiring every export writes: a file, and the game texture it stands in
/// for. `body` goes inside the override section.
/// The component section every export opens with, which sets `$object_detected`
/// in the draw its texture overrides then run in.
const DETECTOR: &str = "[Constants]\n\
                        global $managed_slot_id = 1\n\
                        global $object_detected = 0\n\n\
                        [TextureOverrideComponent0]\n\
                        hash = cc00cc00\n\
                        $object_detected = 1\n\
                        drawindexed = 3, 0, 0\n\n";

fn wired(n: u32, file: &str, hash: &str, body: &str) -> String {
    format!(
        "[ResourceTexture{n}]\nfilename = {file}\n\n\
         [TextureOverrideTexture{n}]\nhash = {hash}\nmatch_priority = 0\n{body}\n"
    )
}

// ---------------------------------------------------------------------------
// Reading the binding
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// The variants — the reason this exists
// ---------------------------------------------------------------------------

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
    assert!(slots[0].is_switched());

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

#[test]
fn an_unconditional_slot_is_not_switched() {
    let ini = wired(0, "a.dds", "0000aa11", "this = ResourceTexture0");
    let slots = slots(&draws(&ini).textures);

    assert!(!slots[0].is_switched());
    assert!(slots[0].live(&state(&[])).is_some());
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

// ---------------------------------------------------------------------------
// The role an author declared
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// The component an author declared, by where the assignment sits
// ---------------------------------------------------------------------------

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
/// draw*: `Cantarella` gives components 0, 1 and 2 a different light map each,
/// and her component-0 sheet is named `Components-0-1-2-3-4-5`. Reading the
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

// ---------------------------------------------------------------------------
// Grouping and the filename hint
// ---------------------------------------------------------------------------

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

/// A `ps-tN` states a register for the component whose section it sits in, and
/// says nothing about any other. Joining it to the hash binding -- whose
/// components come from the *filename* -- stated `Lucy - Pantyhose`'s five body
/// registers, written inside component 3, for components 0, 2 and 6 as well,
/// and painted her hair and face with her legs.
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

// ---------------------------------------------------------------------------
// The real library
// ---------------------------------------------------------------------------

/// What a real library's texture wiring actually looks like.
///
/// Asserts little and prints a lot: the point is that the shape this module
/// assumes — one hash is one slot, several files against it are variants — is
/// the shape on disk.
///
/// `TIMBRE_LIBRARY=<library> cargo test -p xxmi-ini -- --ignored textures`
#[test]
#[ignore = "walks a real mod library from TIMBRE_LIBRARY"]
fn the_texture_wiring_of_a_real_library() {
    let Ok(root) = std::env::var("TIMBRE_LIBRARY") else {
        panic!("set TIMBRE_LIBRARY to a mods folder");
    };

    let (mut inis, mut bound, mut switched_mods) = (0usize, 0usize, 0usize);
    let mut per_slot: BTreeMap<usize, usize> = BTreeMap::new();
    let mut with_components = 0usize;
    let mut explicit_slots = 0usize;
    let mut examples: Vec<String> = Vec::new();

    crate::draw::tests::walk(std::path::Path::new(&root), &mut |path| {
        if !path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("ini"))
        {
            return;
        }
        let Ok(bytes) = std::fs::read(path) else {
            return;
        };
        let parsed = draws(&String::from_utf8_lossy(&bytes));
        if parsed.textures.is_empty() {
            return;
        }
        inis += 1;
        bound += parsed.textures.len();
        with_components += parsed
            .textures
            .iter()
            .filter(|t| !t.components.is_empty())
            .count();
        explicit_slots += parsed.textures.iter().filter(|t| t.slot.is_some()).count();

        let grouped = slots(&parsed.textures);
        let switched: Vec<&TextureSlot> = grouped.iter().filter(|s| s.is_switched()).collect();
        if !switched.is_empty() {
            switched_mods += 1;
            if examples.len() < 5 {
                let s = switched[0];
                examples.push(format!(
                    "{} — slot {} has {} variants on {:?}",
                    path.display(),
                    s.key,
                    s.variants.len(),
                    s.variants
                        .iter()
                        .flat_map(|v| v.condition.variables())
                        .collect::<std::collections::BTreeSet<_>>()
                ));
            }
        }
        for slot in &grouped {
            *per_slot.entry(slot.variants.len()).or_default() += 1;
        }
    });

    println!("{inis} inis bind {bound} textures");
    println!("  with a component prefix: {with_components}");
    println!("  with a slot the ini states: {explicit_slots}");
    println!("  inis with a switched slot: {switched_mods}");
    println!("  files per slot: {per_slot:?}");
    for e in &examples {
        println!("    {e}");
    }

    assert!(inis > 0, "found no texture bindings under {root}");
    // Every binding names a game texture, or grouping into slots means nothing.
    assert!(bound > 0);
}

/// A trailing comment is optional and usually absent -- 46,226 of 46,244
/// `ps-tN`/`this` values in a real library are bare -- so every form has to
/// read the same. Taking the whole value named a resource no ini declares,
/// and four of `Rover - Black Stockings Alt`'s component-4 textures silently
/// vanished.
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
/// `YangYangEx` writes both hairstyles into one override and picks with
/// `$swapvar_hairstyle`; keeping only the first `this` took the branch nobody
/// had selected, and her hair drew the mod's *other* hairstyle. 161 sections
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

// ---------------------------------------------------------------------------
// Statements, and the variant switch underneath them
// ---------------------------------------------------------------------------

/// `Suisui - Ink Snow Regalia`, reduced to the shape that matters: one game
/// texture, three files, and a chain over two toggles picking between them.
const SWITCHED: &str = r"
[ResourceBangsA]
filename = Textures/BangsA.dds
[ResourceBangsB]
filename = Textures/BangsB.dds
[ResourceBangsC]
filename = Textures/BangsC.dds

[TextureOverrideTexture_59276c52]
hash = 59276c52
if $Hair == 0
if $HairColor == 0
    this = ResourceBangsA
elif $HairColor == 1
    this = ResourceBangsB
endif
elif $Hair == 1
if $HairColor == 1
    this = ResourceBangsC
endif
endif

[TextureOverrideComponent0]
hash = 46159a16
match_first_index = 0
match_index_count = 28833
    Resource\RabbitFX\Diffuse = ref ResourceBangsA
    drawindexed = 28833, 0, 0
";

fn placed(ini: &str, pairs: &[(&str, i32)]) -> Vec<Placement> {
    let found = draws(ini);
    placements(&slots(&found.textures), &found.statements, &state(pairs))
}

/// The whole of what a `[TextureOverrideTexture*]` switch buys: the mod names
/// its base colour once and swaps the file underneath it on a toggle.
#[test]
fn a_role_stated_on_one_variant_reaches_the_others() {
    let first = placed(SWITCHED, &[("hair", 0), ("haircolor", 0)]);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].file, "Textures/BangsA.dds");
    assert_eq!(first[0].role, Some(Role::new("diffuse")));
    assert_eq!(first[0].components, [0]);

    // The role was never stated on B. It belongs to the slot, not to the file
    // that happened to carry it.
    let second = placed(SWITCHED, &[("hair", 0), ("haircolor", 1)]);
    assert_eq!(second.len(), 1);
    assert_eq!(second[0].file, "Textures/BangsB.dds");
    assert_eq!(second[0].role, Some(Role::new("diffuse")));
}

/// A branch of the chain that selects nothing is the mod saying the game's own
/// texture stands, and that is a real state rather than a failure.
#[test]
fn a_switch_that_selects_no_file_places_nothing() {
    assert!(placed(SWITCHED, &[("hair", 1), ("haircolor", 0)]).is_empty());
    let last = placed(SWITCHED, &[("hair", 1), ("haircolor", 1)]);
    assert_eq!(last.len(), 1);
    assert_eq!(last[0].file, "Textures/BangsC.dds");
}

/// The two conditions are not the same one. `Suisui` states `ps-t5` for her
/// hair mask under `if $Hair == 0`; reading that as unconditional bound one
/// variant's mask under every state of the toggle.
#[test]
fn a_statement_written_inside_a_branch_holds_only_there() {
    const IN_BRANCH: &str = r"
[ResourceMask]
filename = Textures/Mask.dds

[TextureOverrideTexture_8a276ed0]
hash = 8a276ed0
if $Hair == 0
    this = ResourceMask
endif

[TextureOverrideComponent0]
hash = 46159a16
match_first_index = 0
match_index_count = 28833
if $Hair == 0
    ps-t5 = ResourceMask
    Resource\RabbitFX\Lightmap = ref ResourceMask
endif
    drawindexed = 28833, 0, 0
";
    // Two statements about one file, so two placements: a register belongs to
    // the component whose section stated it and a role does not, and merging
    // them would state the register for components nobody wrote it in.
    let on = placed(IN_BRANCH, &[("hair", 0)]);
    assert_eq!(on.len(), 2);
    assert!(on
        .iter()
        .all(|p| p.components == [0] && p.file == "Textures/Mask.dds"));
    assert!(on.iter().any(|p| p.register == Some(5) && p.role.is_none()));
    assert!(on
        .iter()
        .any(|p| p.role == Some(Role::new("lightmap")) && p.register.is_none()));

    assert!(placed(IN_BRANCH, &[("hair", 1)]).is_empty());
}

/// A line written once unconditionally and once inside a branch applies
/// unconditionally, which is what the OR of the two says and what 3DMigoto
/// does.
#[test]
fn a_statement_named_in_two_branches_holds_in_both() {
    const TWICE: &str = r"
[ResourceSheet]
filename = Textures/Sheet.dds

[TextureOverrideComponent0]
hash = 46159a16
match_first_index = 0
match_index_count = 12
if $Top == 0
    Resource\RabbitFX\Diffuse = ref ResourceSheet
elif $Top == 1
    Resource\RabbitFX\Diffuse = ref ResourceSheet
endif
    drawindexed = 12, 0, 0
";
    assert_eq!(placed(TWICE, &[("top", 0)]).len(), 1);
    assert_eq!(placed(TWICE, &[("top", 1)]).len(), 1);
    // And a third state the mod never wrote a branch for.
    assert!(placed(TWICE, &[("top", 2)]).is_empty());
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

/// A mod that states the role on every variant states one placement several
/// times over -- `tools/wire.py` writes exactly that -- and they resolve to the
/// same file.
#[test]
fn the_same_placement_stated_twice_is_said_once() {
    let twice = concat!(
        r"    Resource\RabbitFX\Diffuse = ref ResourceBangsA",
        "
",
        r"    Resource\RabbitFX\Diffuse = ref ResourceBangsB",
    );
    let both = SWITCHED.replace(r"    Resource\RabbitFX\Diffuse = ref ResourceBangsA", twice);
    let out = placed(&both, &[("hair", 0), ("haircolor", 0)]);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].file, "Textures/BangsA.dds");
}

/// A slot the mod supplies a file for and says nothing about is one nothing can
/// place: which register it fills is the game's decision, and a guess that
/// binds is a wrong texture rather than an unmodded one.
#[test]
fn a_file_no_statement_reaches_is_not_placed() {
    let bare = wired(0, "a.dds", "abc12345", "this = ResourceTexture0");
    assert!(placed(&bare, &[]).is_empty());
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

/// `every_placement` is `placements` with the state taken out of it, so putting
/// a state back has to give the same answer -- at every state, not at one.
///
/// The rule that reunites them: a slot's variants are alternatives and
/// [`TextureSlot::live`] takes the **first** whose condition holds, so among
/// those live under one statement only the earliest counts.
fn from_every(ini: &str, pairs: &[(&str, i32)]) -> Vec<Placement> {
    let found = draws(ini);
    let at = state(pairs);
    let every = every_placement(&slots(&found.textures), &found.statements);

    let mut out: Vec<Placement> = Vec::new();
    for one in &every {
        if !one.when.holds(&at) {
            continue;
        }
        let beaten = every.iter().any(|other| {
            other.slot == one.slot
                && other.at < one.at
                && other.placement.role == one.placement.role
                && other.placement.register == one.placement.register
                && other.placement.components == one.placement.components
                && other.when.holds(&at)
        });
        if beaten || out.contains(&one.placement) {
            continue;
        }
        out.push(one.placement.clone());
    }
    out
}

/// Over the chain `Suisui` reduces to: two toggles, three files, and a branch
/// that selects nothing at all.
#[test]
fn every_placement_filtered_is_what_was_live_all_along() {
    for hair in [0, 1, 2] {
        for colour in [0, 1, 2] {
            let pairs = [("hair", hair), ("haircolor", colour)];
            assert_eq!(
                from_every(SWITCHED, &pairs),
                placed(SWITCHED, &pairs),
                "Hair={hair} HairColor={colour}"
            );
        }
    }
}

/// And it says nothing the live answer does not: one guard per branch, none of
/// them reachable at two states that disagree about the file.
#[test]
fn a_slots_variants_come_back_in_the_order_they_are_resolved_by() {
    let found = draws(SWITCHED);
    let every = every_placement(&slots(&found.textures), &found.statements);
    assert!(every.len() > 1, "the fixture switches");

    let mut mine: Vec<usize> = every
        .iter()
        .filter(|g| g.slot == every[0].slot)
        .map(|g| g.at)
        .collect();
    let ordered = mine.clone();
    mine.sort_unstable();
    assert_eq!(ordered, mine, "declaration order, which is what `live` reads");
}

const BLACK: &str = "
[KeyColor]
key = VK_UP
type = cycle
$color1 = -1, 0

[Constants]
global persist $color1 = 0

[TextureOverrideComponent3]
hash = 6aefd9b3
match_first_index = 0
match_index_count = 300
if $color1 == 0
    Resource\\RabbitFX\\Diffuse = ref ResourceTexture20
endif
drawindexed = 300, 0, 0

[ResourceTexture20]
filename = Textures/plain.dds

[TextureOverrideTexture20]
hash = 76241d48
if $color1 == 0
    this = ResourceTexture20
endif

[ResourceTexture4]
filename = Textures/black.dds

[TextureOverrideTexture4]
hash = 76241d48
if $color1 == -1
    this = ResourceTexture4
endif
";

fn files(of: &[Placement]) -> Vec<(&str, Option<Role>)> {
    of.iter().map(|p| (p.file.as_str(), p.role)).collect()
}

#[test]
fn a_variant_the_role_statement_is_off_for_still_fills_the_role_through_its_game_texture() {
    assert_eq!(files(&placed(BLACK, &[("color1", 0)])), [("Textures/plain.dds", Some(Role::new("diffuse")))]);
    assert_eq!(files(&placed(BLACK, &[("color1", -1)])), [("Textures/black.dds", Some(Role::new("diffuse")))]);
    for colour in [-1, 0, 5] {
        assert_eq!(from_every(BLACK, &[("color1", colour)]), placed(BLACK, &[("color1", colour)]), "color1={colour}");
    }
}

#[test]
fn two_game_textures_stated_for_one_role_leave_the_state_neither_is_stated_at_unplaced() {
    let rivals = BLACK
        .replace("$color1 = -1, 0\n", "$color1 = -1, 0, 1\n")
        .replace("    Resource\\RabbitFX\\Diffuse = ref ResourceTexture20\nendif", "    Resource\\RabbitFX\\Diffuse = ref ResourceTexture20\nelif $color1 == 1\n    Resource\\RabbitFX\\Diffuse = ref ResourceTexture9\nendif")
        + "\n[ResourceTexture9]\nfilename = Textures/other.dds\n\n[TextureOverrideTexture9]\nhash = 99999999\nthis = ResourceTexture9\n";
    assert!(placed(&rivals, &[("color1", -1)]).is_empty());
    assert_eq!(files(&placed(&rivals, &[("color1", 1)])), [("Textures/other.dds", Some(Role::new("diffuse")))]);
    for colour in [-1, 0, 1] {
        assert_eq!(from_every(&rivals, &[("color1", colour)]), placed(&rivals, &[("color1", colour)]), "color1={colour}");
    }
}

#[test]
fn a_condition_and_its_negation_split_every_state() {
    let c = Condition::from_clauses(vec![
        vec![Term { variable: "a".into(), compare: Compare::Eq, value: 1 }, Term { variable: "b".into(), compare: Compare::Lt, value: 2 }],
        vec![Term { variable: "c".into(), compare: Compare::Ne, value: 0 }],
    ]);
    let not = c.not();
    for a in 0..3 {
        for b in 0..4 {
            for cv in 0..2 {
                let s = state(&[("a", a), ("b", b), ("c", cv)]);
                assert_ne!(c.holds(&s), not.holds(&s), "a={a} b={b} c={cv}");
            }
        }
    }
}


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

#[test]
fn a_statement_in_an_else_places_the_resource_it_names_and_not_the_one_its_if_binds() {
    let ini = r"
[ResourceTexA]
filename = a.dds

[ResourceTexB]
filename = b.dds

[TextureOverrideComponent0]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 3
if $makeup == 1
    Resource\RabbitFX\Diffuse = ref ResourceTexA
else
    Resource\RabbitFX\Diffuse = ref ResourceTexB
endif
drawindexed = 3, 0, 0
";
    let files = |makeup: i32| from_every(ini, &[("makeup", makeup)]).into_iter().map(|p| p.file).collect::<Vec<_>>();
    assert_eq!(files(1), ["a.dds"]);
    assert_eq!(files(0), ["b.dds"]);
    for makeup in [0, 1] {
        assert_eq!(placed(ini, &[("makeup", makeup)]), from_every(ini, &[("makeup", makeup)]), "makeup={makeup}");
    }
}
