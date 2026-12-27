// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_syntax::link::registered_name;
use xxmi_syntax::Work;

use crate::{Program, Stmt, Writes};

fn written(inis: &[&str]) -> (Vec<Program>, Writes) {
    let programs: Vec<Program> = inis.iter().map(|ini| Program::read(ini)).collect();
    let all: Vec<&Program> = programs.iter().collect();
    let reach = |p: usize, id: usize| {
        let target = all[p].elsewhere.get(&id)?;
        let keys = [registered_name(target.as_bytes(), all[p].namespace().unwrap_or("").as_bytes()), target.as_bytes().to_vec()];
        all.iter().enumerate().filter(|&(q, _)| q != p).find_map(|(q, program)| {
            let space = program.namespace().unwrap_or("").as_bytes();
            program.index.sections.iter().find(|(name, _)| keys.contains(&registered_name(name.as_bytes(), space))).map(|(_, &at)| (q, at))
        })
    };
    let writes = Writes::of(&all, &reach);
    (programs, writes)
}

fn run_of(program: &Program) -> usize {
    *program.elsewhere.keys().next().expect("a run of another ini")
}

const MINE: &str = "namespace = Mine\n[TextureOverrideBody]\nhash = aa\ncs-u5 = ResourceMine\ncs-u6 = ResourceKept\ncs-u7 = ResourceGone\no0 = ResourceTarget\nrun = CommandList\\Theirs\\Draw\n[ResourceMine]\n[ResourceKept]\n[ResourceGone]\n[ResourceTarget]\n";

#[test]
fn a_pass_a_list_of_another_ini_runs_writes_what_its_caller_bound_but_what_every_way_there_binds_anew() {
    let theirs = "namespace = Theirs\n[CommandListDraw]\nif $x == 1\n    cs-u6 = null\nendif\ncs-u7 = null\nrun = CustomShaderPass\n[CustomShaderPass]\ncs = Pass.hlsl\ndispatch = 1, 1, 1\ndraw = 4, 0\n";
    let (programs, writes) = written(&[MINE, theirs]);
    let pass = programs[1].index.sections["customshaderpass"];
    let (runs, run) = (writes.runs(0), run_of(&programs[0]));
    assert_eq!([writes.pass(1, pass, Work::Dispatch), runs.run(run)], [["cs-u5", "cs-u6"]; 2]);
    assert_eq!(writes.pass(1, pass, Work::Draw), ["o0"]);
    assert_eq!(["cs-u6", "cs-u7", "o0"].map(|slot| runs.writes(run, slot)), [true, false, false]);
    let list = programs[1].index.sections["commandlistdraw"];
    assert_eq!(["cs-u5", "cs-u7"].map(|slot| writes.entered(1).reaches(list, slot)), [true, false]);
}

#[test]
fn a_slot_a_list_hands_on_to_a_third_ini_is_written_by_the_pass_there() {
    let theirs = "namespace = Theirs\n[CommandListDraw]\ncs-u6 = null\nrun = CustomShader\\Third\\Pass\n";
    let third = "namespace = Third\n[CustomShaderPass]\ncs = Pass.hlsl\ncs-u7 = null\ndispatch = 1, 1, 1\n";
    let (programs, writes) = written(&[MINE, theirs, third]);
    assert_eq!(writes.pass(2, programs[2].index.sections["customshaderpass"], Work::Dispatch), ["cs-u5"]);
}

#[test]
fn a_pass_reached_from_the_entered_list_only_through_a_list_it_is_run_by_writes_what_the_caller_bound() {
    let mine = MINE.replace("CommandList\\Theirs\\Draw", "CommandList\\Theirs\\Loop");
    let theirs = "namespace = Theirs\n[CommandListDraw]\ncs-u7 = null\nrun = CommandListLoop\nrun = CustomShaderPass\n[CommandListLoop]\nif $x == 1\n    run = CommandListDraw\nendif\n[CustomShaderPass]\ncs = Pass.hlsl\ndispatch = 1, 1, 1\n";
    let (programs, writes) = written(&[&mine, theirs]);
    assert_eq!(writes.pass(1, programs[1].index.sections["customshaderpass"], Work::Dispatch), ["cs-u5", "cs-u6"]);
}

#[test]
fn a_run_of_a_custom_shader_no_ini_of_the_set_holds_writes_its_compute_views_and_of_a_list_nothing() {
    let (programs, writes) = written(&[&MINE.replace("CommandList\\Theirs\\Draw", "CustomShader\\Theirs\\Draw")]);
    assert_eq!(writes.runs(0).run(run_of(&programs[0])), ["cs-u5", "cs-u6", "cs-u7"]);
    let (programs, writes) = written(&[MINE]);
    assert!(writes.runs(0).run(run_of(&programs[0])).is_empty());
}

#[test]
fn a_slot_bound_before_a_run_is_written_where_some_way_to_its_dispatch_leaves_it_and_one_bound_on_the_way_is_reached() {
    let ini = "[TextureOverrideBody]\nhash = aa\ncs-u5 = ResourceA\ncs-u6 = ResourceB\nrun = CustomShaderPass\n[CustomShaderPass]\ncs = Pass.hlsl\nif $x == 1\n    cs-u5 = null\nendif\ncs-u6 = null\ncs-u7 = ResourceA\ndispatch = 1, 1, 1\n[ResourceA]\n[ResourceB]\n";
    let (programs, writes) = written(&[ini]);
    let mut ids = Vec::new();
    programs[0].sections.iter().for_each(|section| Stmt::each(&section.body, &mut |stmt| match stmt {
        Stmt::Run { id, .. } | Stmt::Dispatch { id, .. } => ids.push(*id),
        _ => {}
    }));
    let runs = writes.runs(0);
    assert_eq!([runs.writes(ids[0], "cs-u5"), runs.writes(ids[0], "cs-u6"), runs.writes(ids[1], "cs-u6"), runs.writes(ids[1], "cs-t0")], [true, false, true, false]);
    assert_eq!([runs.writes(ids[0], "cs-u7"), runs.reaches(ids[0], "cs-u7"), runs.reaches(ids[0], "cs-u6")], [false, true, false]);
}

#[test]
fn a_slot_is_followed_once_through_each_list_of_a_ladder_of_two_inis() {
    let (rungs, mut inis) = (14, [String::from("namespace = A\n"), String::from("namespace = B\n")]);
    for rung in 0..rungs {
        let runs: String = (0..3).map(|side| format!("if $x == {side}\ncs-u{} = null\nrun = CommandList\\{}\\L{}\nendif\n", 10 + rung * 3 + side, ["B", "A"][rung % 2], rung + 1)).collect();
        inis[rung % 2] += &format!("[CommandListL{rung}]\n{runs}");
    }
    inis[rungs % 2] += &format!("[CommandListL{rungs}]\nrun = CustomShaderPass\n[CustomShaderPass]\ncs = Pass.hlsl\ndispatch = 1, 1, 1\n");
    let bound: String = (0..60).map(|slot| format!("cs-u{slot} = ResourceMine\n")).collect();
    let mine = format!("namespace = Mine\n[TextureOverrideBody]\nhash = aa\n{bound}run = CommandList\\A\\L0\n[ResourceMine]\n");
    let (programs, writes) = written(&[&mine, &inis[0], &inis[1]]);
    assert_eq!(writes.runs(0).run(run_of(&programs[0])).len(), 60);
}
