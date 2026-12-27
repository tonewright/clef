// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::fixture::draws;

fn part(id: u32, takes: &str) -> String {
    format!("[TextureOverrideComponent{id}]\nhash = aa\nmatch_first_index = {}\nhandling = skip\nrun = CommandListTake{takes}\nrun = CommandListRig\ndrawindexed = 3, 0, 0\n", id * 3)
}

const LISTS: &str = "[CommandListTakeA]\nResourceA = copy vs-cb4\n[CommandListTakeB]\nResourceB = copy vs-cb3\nResourceOther = copy vs-cb5\n\
     [CommandListNever]\nResourceD = copy vs-cb4\ncs-cb7 = ref ResourceA\n\
     [CommandListRig]\ncheck = ResourceA\ncs-cb6 = ref ResourceD\ncs-cb8 = ref ResourceD\n\
     if $form == 1\n    cs-cb8 = ref ResourceB\n    cs-t60 = ResourceU\nelse\n    cs-cb8 = ref ResourceA\n    cs-t60 = ResourceN\nendif\ncs-cb10 = ref ResourceB\n\
     if $form == 1\n    cs-cb9 = ref ResourceB\nelse\n    cs-cb9 = ref ResourceA\nendif\n\
     [ResourceA]\n[ResourceB]\n[ResourceD]\n[ResourceOther]\n[ResourceU]\n[ResourceN]\n";

fn captured() -> xxmi_answer::bones::Captured {
    draws(&format!("namespace = Mine\n[Constants]\nglobal persist $form = 0\n{}{}{LISTS}", part(0, "A"), part(1, "B"))).captured
}

#[test]
fn what_a_part_s_list_saves_of_the_game_s_bones_is_kept_by_the_parts_running_it_and_bound_at_a_register_a_bank() {
    let read = captured();
    let parts = |name: &str| read.resources.get(&format!("resource\\mine\\{name}")).map(|by| by.iter().copied().collect::<Vec<_>>());
    assert_eq!((parts("a"), parts("b"), parts("d"), parts("other")), (Some(vec![0]), Some(vec![1]), Some(vec![]), None));
    let banks: Vec<(&str, Vec<&str>)> = read.banks.iter().map(|(at, held)| (at.as_str(), held.iter().map(String::as_str).collect())).collect();
    let (a, b) = ("resource\\mine\\a", "resource\\mine\\b");
    assert_eq!(banks, [("cs-cb10", vec![b]), ("cs-cb8", vec![a, b]), ("cs-cb9", vec![a, b])]);
}

#[test]
fn a_register_bound_with_a_table_is_the_binding_in_effect_in_its_branch_or_one_around_it() {
    let read = captured();
    let with = |at: &str, table: &str| read.bound_with(at, ("cs-t60", &format!("resource\\mine\\{table}"))).into_iter().map(|r| r.trim_start_matches("resource\\mine\\").to_string()).collect::<Vec<_>>();
    assert_eq!([with("cs-cb8", "u"), with("cs-cb8", "n"), with("cs-cb6", "n"), with("cs-cb10", "u"), with("cs-cb9", "u")], [vec!["b"], vec!["a"], vec!["d"], vec!["b"], vec![]]);
}
