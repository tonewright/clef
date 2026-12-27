// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_persistent_global_is_told_apart_from_a_plain_one() {
    let ini = "\
[Constants]
global $mod_id = -1000
global $merge_status_id_0 = 0
global persist $hair = 2
global persis $skirt = 0
";
    let constants = draws(ini).constants;
    let by_name: BTreeMap<&str, &Constant> =
        constants.iter().map(|c| (c.name.as_str(), c)).collect();

    assert!(!by_name["mod_id"].persistent);
    assert!(!by_name["merge_status_id_0"].persistent);
    assert!(by_name["hair"].persistent);
    assert!(by_name["skirt"].persistent);
}

#[test]
fn a_declaration_with_no_value_starts_where_the_loader_starts_it() {
    let constants = draws("[Constants]\nglobal persist $ActiveCharacter\n").constants;

    assert_eq!(constants.len(), 1);
    assert_eq!(constants[0].name, "activecharacter");
    assert_eq!(constants[0].value, 0);
    assert!(constants[0].persistent);
}

#[test]
fn a_declaration_whose_value_is_not_an_integer_is_still_refused() {
    let constants = draws("[Constants]\nglobal persist $slot = $\\mm\\active\n").constants;

    assert!(constants.is_empty());
}

#[test]
fn a_declared_default_is_kept_so_a_state_can_be_seeded_from_it() {
    let ini = "[Constants]\nglobal persist $hair = 2\nglobal persist $shoes = 0\n";
    let constants = draws(ini).constants;

    assert_eq!(constants[0].value, 2);
    assert_eq!(constants[1].value, 0);
}

#[test]
fn a_constant_that_is_not_a_number_is_not_a_constant() {
    let ini = "[Constants]\nglobal $slot = $\\mm\\active\nglobal persist $hair = 1\n";
    let constants = draws(ini).constants;

    assert_eq!(constants.len(), 1);
    assert_eq!(constants[0].name, "hair");
}

#[test]
fn a_namespaced_file_declares_its_variables_into_the_namespace() {
    let draws = draws(
        "namespace = by_RedCoat\n\
         \n\
         [Constants]\n\
         global persist $shoulder = 0\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $shoulder == 1\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(
        draws.calls[0].condition,
        Condition::term(r"\by_redcoat\shoulder", Compare::Eq, 1)
    );
    assert_eq!(draws.constants[0].name, "\\by_redcoat\\shoulder");
}

#[test]
fn a_namespace_qualifies_only_the_names_its_own_file_declares() {
    let draws = draws(
        "namespace = mine\n\
         \n\
         [Constants]\n\
         global persist $ours = 0\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $\\theirs\\swapvar == 1\n\
         drawindexed = 3, 0, 0\n\
         endif\n\
         if $elsewhere == 1\n\
         drawindexed = 3, 3, 0\n\
         endif\n\
         if $ours == 1\n\
         drawindexed = 3, 6, 0\n\
         endif\n",
    );

    let said: Vec<&Condition> = draws.calls.iter().map(|c| &c.condition).collect();
    assert_eq!(
        said,
        [
            &Condition::term(r"\theirs\swapvar", Compare::Eq, 1),
            &Condition::term("elsewhere", Compare::Eq, 1),
            &Condition::term(r"\mine\ours", Compare::Eq, 1)
        ]
    );
}

#[test]
fn a_file_with_no_namespace_keeps_every_bare_name() {
    let draws = draws(
        "[Constants]\n\
         global persist $hair = 0\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $hair == 1\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(draws.calls[0].condition, Condition::term("hair", Compare::Eq, 1));
    assert_eq!(draws.constants[0].name, "hair");
}
