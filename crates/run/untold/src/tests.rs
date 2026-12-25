// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use fx_hash::FxMap;
use xxmi_program::{lines_of, reaching, shared_binding, shared_variable, Program, Stmt};

use crate::{Unsure, Untold};

fn unsure_of(one: &str, two: &str) -> Vec<String> {
    let one = format!("namespace = One\n[Constants]\nglobal $own = 0\nglobal $hit = 0\n{one}");
    let two = format!("namespace = Two\n[Constants]\nglobal $mode = 0\nglobal $seen = 0\n{two}");
    let programs = [Program::read(&one), Program::read(&two)];
    let programs: Vec<&Program> = programs.iter().collect();
    let mut places: FxMap<String, usize> = FxMap::default();
    let name = |q: usize, at: usize| match at.checked_sub(programs[q].index.names.len()) {
        Some(at) => shared_binding(programs[q], at),
        None => shared_variable(programs[q], at).map_or_else(|| format!("{q} {at}"), String::from),
    };
    for (q, program) in programs.iter().enumerate() {
        for at in 0..program.index.names.len() + program.index.bindings.len() {
            let next = places.len();
            places.entry(name(q, at)).or_insert(next);
        }
    }
    let unsure = Unsure::of(&programs, &reaching(&programs), 0, &|q, at| places.get(&name(q, at)).copied());
    let mut out: Vec<String> = places.into_iter().filter(|&(_, cell)| unsure.holds(cell)).map(|(name, _)| name).collect();
    out.sort();
    out
}

const SKIN: &str = "[TextureOverrideSkin]\nhash = bbbbbbbb\n";

#[test]
fn a_run_may_not_know_what_an_override_of_another_ini_writes_nor_what_is_set_or_bound_from_it_or_under_a_test_of_it() {
    let of = |skin: &str, list: &str| unsure_of("", &format!("{SKIN}{skin}[CommandListAll]\n{list}[ResourceA]\n[ResourceB]\n"));
    assert_eq!(of("if ps-t0 == 1\n$mode = 1\nendif\n", ""), ["\\two\\mode"]);
    assert_eq!(of("x87 = 3\n", "if x87 > 2\n$seen = 1\nendif\n").len(), 2);
    assert_eq!(of("$mode = 1\n", "$seen = $mode\n"), ["\\two\\mode", "\\two\\seen"]);
    assert_eq!(of("ResourceA = ref ps-t0\n", "ResourceB = ref ResourceA\n"), ["resource\\two\\a", "resource\\two\\b"]);
    assert_eq!(of("ResourceA = ref ps-t0\n", "if ResourceA === ps-t1\n$seen = 1\nendif\n"), ["\\two\\seen", "resource\\two\\a"]);
    assert_eq!(of("ResourceA = ref ps-t0\n", "$mode = @ResourceA\nif $mode == @ps-t1\n$seen = 1\nendif\n"), ["\\two\\mode", "\\two\\seen", "resource\\two\\a"]);
}

#[test]
fn a_run_knows_what_its_own_sections_a_check_runs_write_but_what_the_check_leaves_undecided_or_another_ini_is_told_of() {
    let one = |skin: &str, rest: &str| unsure_of(&format!("{SKIN}{skin}[TextureOverridePart]\nhash = aaaaaaaa\nmatch_first_index = 0\n$hit = 0\nchecktextureoverride = ps-t0\n{rest}"), "[CommandListDraw]\ndrawindexed = 3, 0, 0\n");
    let read = "if $hit == 1\nps-t0 = ref ResourceHair\nendif\ndrawindexed = 3, 0, 0\n[ResourceHair]\nfilename = hair.dds\n";
    assert_eq!(one("$hit = 1\n", read), [""; 0]);
    assert_eq!(one("$hit = 1\n", &format!("{read}[Present]\nif $hit == 1\n$own = 1\nendif\n")).len(), 2);
    let through = "[CommandListAll]\nif $\\Two\\mode == 1\n$hit = 1\nendif\n";
    assert_eq!(one("$hit = 1\n$\\Two\\mode = 1\n", &format!("{read}{through}")), ["\\one\\hit", "\\two\\mode"], "decided by the check, but under what another ini may write");
    assert_eq!(one("$\\Two\\mode = 1\nrun = CommandList\\Two\\Draw\n", ""), [""; 0], "it draws, so no texture is what it is matched by");
}

#[test]
fn a_draw_passed_by_is_told_by_the_places_the_programs_were_moved_to() {
    let mut untold = Untold::default();
    untold.went(5, 0);
    untold.moved(|program| program + 1);
    assert_eq!([untold.passed_by(5, (0, 9)), untold.passed_by(5, (1, 9)), untold.passed_by(6, (0, 9))], [true, false, false]);
}

#[test]
fn a_cell_is_known_after_two_ways_where_it_is_at_the_end_of_each_and_one_begins_from_nothing_the_other_wrote() {
    let theirs = Program::read("namespace = Two\n[Constants]\nglobal $mode = 0\n[TextureOverrideSkin]\nhash = bbbbbbbb\n$mode = 1\n[CommandListAll]\nif $mode == 1\ndrawindexed = 3, 0, 0\nendif\n");
    let programs = [&Program::read("namespace = One\n"), &theirs];
    let reach = reaching(&programs);
    let unsure = Unsure::of(&programs, &reach, 0, &|q, at| (q == 1).then_some(at));
    let Some(Stmt::If(arms)) = theirs.sections[theirs.section("commandlistall").unwrap()].body.first() else { panic!("the list tests") };
    let lines: Vec<Vec<usize>> = programs.iter().map(|program| lines_of(program)).collect();
    let knows = |before: bool, ways: [bool; 2], within: bool| {
        let mut untold = Untold::of(unsure.clone());
        untold.went(0, 0);
        if before {
            untold.wrote(0, (1, None));
        }
        untold.parted();
        let test = |untold: &mut Untold| untold.tested((1, arms[0].0.unwrap()), 0);
        if ways[0] {
            untold.wrote(0, (1, None));
        }
        untold.other_way();
        if within {
            untold.checked();
        }
        if ways[1] {
            untold.wrote(0, (1, None));
        }
        untold.joined();
        test(&mut untold);
        untold.over(&programs, &reach, &lines);
        untold.passed_by(0, (1, 8))
    };
    assert_eq!([knows(false, [true, true], false), knows(false, [true, false], false), knows(false, [false, true], false)], [true, false, false]);
    assert_eq!([knows(true, [false, false], false), knows(true, [false, false], true), knows(true, [false, true], true)], [true, false, true]);
}
