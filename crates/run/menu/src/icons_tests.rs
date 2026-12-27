// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_program::Program;

use crate::icons::all;
use crate::{rows, Icon, Row, Stands};

fn named(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn an_icon_is_a_resource_bound_to_a_texture_slot_once_with_every_test_it_is_bound_under_outside_the_game_s_draws() {
    let program = Program::read(
        "[Present]\nif $count > 0\n    $current = $count\nendif\nif $open == 1\n    if $count == 2 && $hair == 1\n        ps-t100 = resourcemenutop\n        vb0 = ResourceMenuSkirt\n    endif\nendif\n\
         if $lang == 1\n    ps-t100 = ResourceMenuVest\nelse\n    ps-t101 = ResourceMenuVestEn\nendif\nps-t102 = ResourceFrame\n\
         [TextureOverrideBody]\nhash = abcdef01\nif $hair == 1\n    ps-t0 = ResourceMenuTop\nendif\nrun = CommandListSkin\n\
         [CommandListSkin]\nrun = CommandListTan\n[CommandListTan]\nif $hair == 2\n    ps-t1 = ResourceMenuSkirt\nendif\n\
         [ResourceMenuTop]\n[ResourceMenuSkirt]\n[ResourceMenuVest]\n[ResourceMenuVestEn]\n[ResourceFrame]\n",
    );
    let beside = vec![(named(&["count", "current"]), 2.0), (named(&["hair"]), 1.0)];
    let top = Icon { resource: String::from("MenuTop"), slot: String::from("ps-t100"), equal: [vec![(named(&["open"]), 1.0)], beside.clone()].concat(), beside, apart: Vec::new(), reads: named(&["count", "open", "hair"]), stands: Vec::new() };
    let vest = Icon { resource: String::from("MenuVest"), slot: String::from("ps-t100"), equal: vec![(named(&["lang"]), 1.0)], beside: Vec::new(), apart: Vec::new(), reads: named(&["lang"]), stands: Vec::new() };
    let english = Icon { resource: String::from("MenuVestEn"), slot: String::from("ps-t101"), equal: Vec::new(), beside: Vec::new(), apart: vec![(named(&["lang"]), 1.0)], reads: named(&["lang"]), stands: Vec::new() };
    let mut icons = all(&program);
    icons.iter_mut().for_each(|icon| icon.reads.sort_by_key(|name| ["count", "open", "hair", "lang"].iter().position(|had| had == name)));
    assert_eq!(icons, [top, vest, english]);
}

#[test]
fn a_state_a_row_sets_from_one_switch_alone_stands_for_that_switch_where_the_row_is_tested() {
    let program = Program::read(
        "[Present]\n$row = 1\nrun = CommandListRow\n$row = 2\nrun = CommandListRow\n$row = 3\nrun = CommandListRow\n\
         [CommandListRow]\n$state = 0\nif $row == 1\n    $state = $skirt\nelse if $row == 2\n    $state = $shoes\n    if $shoes == 0\n        $state = 4\n    endif\nelse if $row == 3\n    $state = $skirt\n    $state = $set\nelse if $row == 4\n    $state = $skirt\nendif\nif $row == 4\n    $state = $state + 1\nendif\n\
         [CommandListRowEn]\nif $row == 1\n    $state = $skirt\nendif\n\
         if $row == 1\n    ps-t100 = ResourceSkirt0\n    if $state == 1\n        ps-t100 = ResourceSkirt1\n    endif\nelse if $row == 2\n    if $state == 1\n        ps-t100 = ResourceShoes1\n    endif\nelse if $row == 3\n    if $state == 1\n        ps-t100 = ResourceSet1\n    endif\nelse if $row == 4\n    if $state == 1\n        ps-t100 = ResourceShifted1\n    endif\nendif\n\
         [ResourceSkirt0]\n[ResourceSkirt1]\n[ResourceShoes1]\n[ResourceSet1]\n[ResourceShifted1]\n",
    );
    let stands: Vec<(String, Vec<Stands>)> = all(&program).into_iter().map(|icon| (icon.resource, icon.stands)).collect();
    let skirt = vec![Stands { state: String::from("state"), switch: String::from("skirt"), at: 1.0 }];
    assert_eq!(stands, [(String::from("Skirt0"), Vec::new()), (String::from("Skirt1"), skirt), (String::from("Shoes1"), Vec::new()), (String::from("Set1"), Vec::new()), (String::from("Shifted1"), Vec::new())]);
}

#[test]
fn a_list_s_rows_go_by_the_counter_within_each_page() {
    let at = |page: f64, row: f64| Icon {
        resource: String::new(),
        slot: String::from("ps-t100"),
        equal: vec![(named(&["page"]), page), (named(&["row"]), row), (named(&["state"]), 1.0)],
        beside: Vec::new(),
        apart: Vec::new(),
        reads: Vec::new(),
        stands: vec![Stands { state: String::from("state"), switch: format!("s{page}{row}"), at: 1.0 }],
    };
    let order: Vec<String> = rows(&[at(1.0, 1.0), at(2.0, 1.0), at(1.0, 3.0), at(1.0, 2.0), at(1.0, 2.0)]).into_iter().map(|row: Row| row.switch).collect();
    assert_eq!(order, ["s11", "s12", "s13", "s21"]);
}

#[test]
fn rows_some_of_which_stand_on_no_page_have_one_order_however_they_are_found() {
    let at = |equal: &[(&str, f64)]| Icon {
        resource: String::new(),
        slot: String::from("ps-t100"),
        equal: equal.iter().map(|(name, at)| (named(&[*name]), *at)).chain([(named(&["state"]), 1.0)]).collect(),
        beside: Vec::new(),
        apart: Vec::new(),
        reads: Vec::new(),
        stands: vec![Stands { state: String::from("state"), switch: equal.iter().map(|(name, at)| format!("{name}{at}")).collect(), at: 1.0 }],
    };
    let icons: Vec<Icon> = (0..30).map(|n| if n % 3 == 0 { at(&[("row", f64::from(n))]) } else { at(&[("page", f64::from(n * 7 % 5)), ("row", f64::from(n * 11 % 30))]) }).collect();
    let order = |icons: &[Icon]| rows(icons).into_iter().map(|row| row.switch).collect::<Vec<_>>();
    let found = order(&icons);
    assert_eq!((found.len(), &found[..2]), (30, &[String::from("row0"), String::from("row3")][..]));
    for by in 1..30 {
        assert_eq!(order(&[&icons[by..], &icons[..by]].concat()), found);
    }
}
