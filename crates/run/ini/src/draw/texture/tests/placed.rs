// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

/// A real mod reduced to the shape that matters: one game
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

/// The two conditions are not the same one. A mod states `ps-t5` for a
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

/// Over the chain of `SWITCHED`: two toggles, three files, and a branch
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
