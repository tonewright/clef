// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_draw_under_a_flag_is_conditioned_on_what_the_flag_was_assigned() {
    let draws = draws(
        "[Constants]\n\
         global persist $swapvar_hair = 0\n\
         global $draw_component_1 = 1\n\
         \n\
         [Present]\n\
         run = CommandListProcessToggles\n\
         \n\
         [CommandListProcessToggles]\n\
         $draw_component_1 = ($swapvar_hair == 0)\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $draw_component_1\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(draws.calls.len(), 1);
    assert_eq!(draws.calls[0].condition, Condition::term("swapvar_hair", Compare::Eq, 0));
}

#[test]
fn a_flag_whose_name_prefixes_another_is_not_mistaken_for_it() {
    let draws = draws(
        "[Constants]\n\
         global persist $hair = 0\n\
         \n\
         [Present]\n\
         run = CommandListProcessToggles\n\
         \n\
         [CommandListProcessToggles]\n\
         $draw_component_1 = ($hair == 0)\n\
         $draw_component_1_002 = ($hair == 1)\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $draw_component_1_002\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(draws.calls[0].condition, Condition::term("hair", Compare::Eq, 1));
}

#[test]
fn a_flag_compared_against_a_number_is_the_switch_it_is_computed_from() {
    let draws = draws(
        "[Constants]\n\
         global persist $hair = 0\n\
         \n\
         [Present]\n\
         run = CommandListProcessToggles\n\
         \n\
         [CommandListProcessToggles]\n\
         $flag = ($hair == 0)\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $flag == 1\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(draws.calls[0].condition, Condition::term("hair", Compare::Eq, 0));
}

#[test]
fn a_flag_assigned_twice_in_one_section_takes_the_last() {
    let draws = draws(
        "[Constants]\n\
         global persist $hair = 0\n\
         \n\
         [Present]\n\
         run = CommandListProcessToggles\n\
         \n\
         [CommandListProcessToggles]\n\
         $flag = ($hair == 0)\n\
         $flag = ($hair == 1)\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $flag\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(draws.calls[0].condition, Condition::term("hair", Compare::Eq, 1));
}

#[test]
fn a_flag_assigned_in_two_sections_holds_what_the_one_run_last_left() {
    let draws = draws(
        "[Constants]\n\
         global persist $hair = 0\n\
         \n\
         [Present]\n\
         run = CommandListInitDrawVar\n\
         run = CommandListProcessToggles\n\
         \n\
         [CommandListInitDrawVar]\n\
         $flag = ($hair == 0)\n\
         \n\
         [CommandListProcessToggles]\n\
         $flag = ($hair == 1)\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $flag\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(draws.calls[0].condition, Condition::term("hair", Compare::Eq, 1));
}

#[test]
fn a_flag_set_by_a_command_list_run_conditionally_carries_that_condition() {
    let draws = draws(
        "[Constants]\n\
         global persist $hair = 0\n\
         global persist $mode = 0\n\
         \n\
         [CommandListSetFlags]\n\
         $flag = ($hair == 1)\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $mode == 1\n\
         run = CommandListSetFlags\n\
         endif\n\
         if $flag\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(draws.calls[0].condition, Condition::term("hair", Compare::Eq, 1).and(&Condition::term("mode", Compare::Eq, 1)));
}

#[test]
fn a_flag_set_by_a_command_list_run_unconditionally_is_kept() {
    let draws = draws(
        "[Constants]\n\
         global persist $hair = 0\n\
         \n\
         [Present]\n\
         run = CommandListSetFlags\n\
         \n\
         [CommandListSetFlags]\n\
         $flag = ($hair == 1)\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $flag\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(draws.calls[0].condition, Condition::term("hair", Compare::Eq, 1));
}

#[test]
fn a_flag_assigned_inside_a_branch_carries_the_branch() {
    let draws = draws(
        "[Constants]\n\
         global persist $hair = 0\n\
         global persist $mode = 0\n\
         \n\
         [Present]\n\
         run = CommandListProcessToggles\n\
         \n\
         [CommandListProcessToggles]\n\
         if $mode == 1\n\
         $flag = ($hair == 0)\n\
         endif\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $flag\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(draws.calls[0].condition, Condition::term("hair", Compare::Eq, 0).and(&Condition::term("mode", Compare::Eq, 1)));
}

#[test]
fn a_flag_assigned_under_a_bookkeeping_guard_is_expanded() {
    let draws = draws(
        "[Constants]\n\
         global persist $swapvar_horns = 0\n\
         global $managed_slot_id = 1\n\
         \n\
         [Present]\n\
         run = CommandListProcessToggles\n\
         \n\
         [CommandListProcessToggles]\n\
         if $managed_slot_id == $\\modmanageragl\\group_23\\active_slot\n\
         $draw_component_3_052 = ($swapvar_horns == 0)\n\
         endif\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $draw_component_3_052\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(draws.calls[0].condition, Condition::term("swapvar_horns", Compare::Eq, 0));
}

#[test]
fn a_flag_only_an_arm_that_never_runs_sets_leaves_its_draw_never_drawn() {
    for arm in ["else if $mode == 1", "elif $mode == 1"] {
        let draws = draws(&format!(
            "[Constants]\n\
             global persist $hair = 0\n\
             global persist $mode = 0\n\
             global $managed_slot_id = 1\n\
             \n\
             [Present]\n\
             run = CommandListProcessToggles\n\
             \n\
             [CommandListProcessToggles]\n\
             if $managed_slot_id == 1\n\
             {arm}\n\
             $flag = ($hair == 0)\n\
             endif\n\
             \n\
             [TextureOverrideComponent1]\n\
             if $flag\n\
             drawindexed = 3, 0, 0\n\
             endif\n"
        ));

        assert!(draws.calls[0].condition.is_never(), "{arm}");
    }
}

#[test]
fn a_flag_named_outside_ascii_is_refused_as_the_loader_refuses_it() {
    let draws = draws(
        "[Constants]\n\
         global persist $hair = 0\n\
         \n\
         [Present]\n\
         run = CommandListProcessToggles\n\
         \n\
         [CommandListProcessToggles]\n\
         $draw_component_3_003_散件 = ($hair == 2)\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $draw_component_3_003_散件\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(draws.calls[0].condition, Condition::always());
}
