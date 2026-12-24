// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::conditions::{line_of, run};

const GLASS: &str = "[Constants]\nglobal $count\nglobal $first\nglobal persist $a = 1\n[TextureOverrideComponent2]\nhash = aaaaaaaa\nif $a == 1\n    $count = 30\n    $first = 300\n    run = CustomShaderGlass\nendif\n$count = 60\n$first = 600\nrun = customshaderglass\n[CustomShaderGlass]\ndrawindexed = $count, $first, 0\ndrawindexed = 9, 0, 0\n";

#[test]
fn a_drawindexed_reading_variables_holds_the_range_each_run_reaching_it_set() {
    let found = run(&[GLASS]).remove(0);
    let entry = found.entry("TextureOverrideComponent2");
    let drawn = line_of(GLASS, "drawindexed = $count, $first, 0");
    let ranges = |text: &str| found.runs_beside(entry, line_of(GLASS, text), found.handed(drawn)).iter().map(|way| way.drew()).collect::<Vec<_>>();
    let (first, second) = (ranges("run = CustomShaderGlass"), ranges("run = customshaderglass"));
    assert_eq!((first, second), (vec![Some((30, 300))], vec![Some((60, 600))]));
}

#[test]
fn a_drawindexed_of_numbers_is_held_by_no_run_that_reaches_it() {
    let found = run(&[GLASS]).remove(0);
    let entry = found.entry("TextureOverrideComponent2");
    assert!(found.runs_beside(entry, line_of(GLASS, "run = customshaderglass"), found.handed(line_of(GLASS, "drawindexed = 9, 0, 0"))).is_empty());
}
