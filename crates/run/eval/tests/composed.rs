// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_eval::{Binding, Conditions, Param};
use xxmi_program::Program;

use crate::conditions::{line_of, run};

const PAGED: &str = r"
[Constants]
global persist $page = 0
global persist $off = 0
global $last = -1

[KeyPage]
type = cycle
key = 1
$page = 0,1,2
[KeyOff]
type = cycle
key = 2
$off = 0,1

[TextureOverrideComponent0]
hash = 12345678
match_first_index = 0
match_index_count = 100
handling = skip
if $off == 0
    if $page == 0
        if $last != 0
            ps-t106 = ResourceA
            x116 = 4
            run = CustomShaderAssemble
            $last = 0
        endif
    elif $page == 1
        if $last != 1
            ps-t106 = ResourceB
            x116 = 5
            run = CustomShaderAssemble
            $last = 1
        endif
    endif
endif
ps-t3 = ref ResourceFull
drawindexed = 100, 0, 0

[CustomShaderAssemble]
vs = Quad.hlsl
ps = Assemble.hlsl
o0 = set_viewport ResourceFull
o1 = ResourceFullN
draw = 4, 0

[ResourceFull]
[ResourceFullN]
[ResourceA]
filename = A.dds
[ResourceB]
filename = B.dds
";

fn drawn(found: &Conditions, program: &Program, away: Option<usize>, (page, off): (i32, i32)) -> Vec<(String, Vec<f64>)> {
    let state = BTreeMap::from([("page", page), (r"\mod\page", page), ("off", off), (r"\mod\off", off)].map(|(name, value)| (name.to_string(), value)));
    let register = found.slot("ps-t106").expect("ps-t106 is bound");
    let runs = found.composed(away, &program.index.composed[0].draws).into_iter().flat_map(|(_, runs)| runs);
    runs.filter(|run| found.condition(&run.when).holds(&state))
        .map(|run| {
            let held = run.bound.iter().find(|(at, _)| *at == register).map_or(String::new(), |(_, held)| if let Binding::Resource(name) = held { name.to_string() } else { format!("{held:?}") });
            (held, run.params.iter().flat_map(|(_, rows)| rows.rows()).filter_map(|(_, param)| if let Param::Number(n) = param { Some(*n) } else { None }).collect())
        })
        .collect()
}

#[test]
fn a_pass_a_guard_runs_only_as_its_page_changes_is_read_as_it_last_drew_at_each_state() {
    let found = run(&[PAGED]).remove(0);
    let program = Program::read(PAGED);
    let at = |state| drawn(&found, &program, None, state);
    let of = |name: &str, lane: f64| vec![(name.to_string(), vec![lane])];
    assert_eq!([at((0, 0)), at((1, 0)), at((2, 0)), at((0, 1))], [of("resourcea", 4.0), of("resourceb", 5.0), Vec::new(), Vec::new()]);
    assert_eq!(found.drawn_from(found.entry("textureoverridecomponent0")).len(), 2, "the part's draw and the pass's");
}

#[test]
fn a_pass_another_line_draws_every_frame_is_read_as_that_one_drew_it_and_one_in_a_list_of_another_ini_where_this_ones_parts_reach_it() {
    let twice = PAGED.replace("ps-t3 = ref ResourceFull\n", "if $page == 1\nps-t106 = ResourceA\nx116 = 9\nrun = CustomShaderAssemble\nendif\nps-t3 = ref ResourceFull\n");
    let found = run(&[&twice]).remove(0);
    let program = Program::read(&twice);
    assert_eq!([drawn(&found, &program, None, (1, 0)), drawn(&found, &program, None, (0, 0))], [vec![(String::from("resourcea"), vec![9.0])], vec![(String::from("resourcea"), vec![4.0])]]);
    let (mine, theirs) = PAGED.split_at(PAGED.find("[CustomShaderAssemble]").unwrap());
    let mine = format!("namespace = Mod\n{mine}[ResourceA]\nfilename = A.dds\n[ResourceB]\nfilename = B.dds\n").replace("run = CustomShaderAssemble", "run = CommandListAssemble");
    let theirs = format!("namespace = Mod\n[CommandListAssemble]\nrun = CustomShaderAssemble\n{}", theirs.split("[ResourceA]").next().unwrap());
    let (programs, found) = crate::away::walked_among(&[("mine.ini", &mine), ("theirs.ini", &theirs)]);
    let at = |state| drawn(&found, &programs[1], Some(1), state).into_iter().map(|(_, lanes)| lanes).collect::<Vec<_>>();
    assert_eq!([at((0, 0)), at((1, 0)), at((2, 0))], [vec![vec![4.0]], vec![vec![5.0]], Vec::new()], "{:?} {:?}", programs[1].index.composed, programs[0].index.bindings);
}

#[test]
fn a_pass_that_tests_what_another_drew_for_null_and_then_only_touches_up_its_texture_is_read_as_it_drew_it_whole() {
    let stained = PAGED.replace("ps-t3 = ref ResourceFull\n", r"ps-t110 = ref ResourceFull
if ps-t110 !== null
    $active = 1
endif
if $active && $stain != $off
    x116 = 7
    run = CustomShaderStain
    $stain = $off
endif
ps-t3 = ref ResourceStained
");
    let stained = stained.replace("global $last = -1", "global $last = -1\nglobal $active = 0\nglobal $stain = -1\nglobal $had = 0")
        + "\n[CustomShaderStain]\nvs = Quad.hlsl\nps = Stain.hlsl\no0 = set_viewport ResourceStained\no1 = ResourceStainedN\ndraw = 4, 0\nif $had == 1\ndraw = 4, 4\nendif\npost $had = 1\n[ResourceStained]\n[ResourceStainedN]\n";
    let found = run(&[&stained]).remove(0);
    let program = Program::read(&stained);
    let stain = program.index.composed.iter().find(|one| one.shader == "customshaderstain").expect("the stain composes");
    let state = |off: i32| BTreeMap::from([("page", 0), (r"\mod\page", 0), ("off", off), (r"\mod\off", off)].map(|(name, value)| (name.to_string(), value)));
    let drew: Vec<usize> = stain.draws.iter().map(|draw| found.composed(None, &[*draw]).iter().flat_map(|(_, runs)| runs).filter(|run| found.condition(&run.when).holds(&state(0))).count()).collect();
    assert_eq!(drew, [1, 0]);
}

#[test]
fn a_draw_composing_in_another_inis_list_is_not_told_as_one_the_run_passed_by() {
    let mine = "namespace = Mine\n[TextureOverrideComponent0]\nhash = 12345678\nmatch_first_index = 0\nrun = CommandList\\Theirs\\Make\nps-t3 = ref Resource\\Theirs\\Full\ndrawindexed = 100, 0, 0\n";
    let theirs = "namespace = Theirs\n[CommandListMake]\nps-t106 = ResourceA\nrun = CustomShaderAssemble\nps-t3 = ref ResourceFull\n[CustomShaderAssemble]\nvs = Quad.hlsl\nps = Assemble.hlsl\no0 = set_viewport ResourceFull\no1 = ResourceFullN\ndraw = 4, 0\n[ResourceFull]\n[ResourceFullN]\n[ResourceA]\nfilename = A.dds\n";
    let (programs, found) = crate::away::walked_among(&[("mine.ini", mine), ("theirs.ini", theirs)]);
    assert_eq!(programs[1].index.composed.len(), 1);
    let told = found.within_beside(found.entry("textureoverridecomponent0"), line_of(mine, "run = CommandList\\Theirs\\Make"), (1, line_of(theirs, "draw = 4, 0")));
    assert!(told.is_none());
}
