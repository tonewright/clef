// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::fixture::LOADER;
use xxmi_program::{Program, DEPTH};
use xxmi_host::Scene;
use xxmi_kinds::{inputs, kinds};

use crate::conditions::{line_of, run};

const LISTS: usize = DEPTH + 2;

fn draw(list: usize) -> String {
    format!("drawindexed = {}, 0, 0", list + 1)
}

fn reached(drawn: impl Fn(&str) -> bool) -> Vec<usize> {
    (0..LISTS).filter(|list| drawn(&draw(*list))).collect()
}

#[test]
fn lists_a_mod_runs_from_each_other_in_one_ini_are_followed_to_the_depth_limit_and_no_further() {
    let mut source = String::from("[TextureOverrideComponent0]\nhash = 12345678\nrun = CommandListL0\n");
    for list in 0..LISTS {
        source += &format!("[CommandListL{list}]\n{}\n", draw(list));
        if list + 1 < LISTS {
            source += &format!("run = CommandListL{}\n", list + 1);
        }
    }
    let found = run(&[&source]).remove(0);
    let entry = found.entry("TextureOverrideComponent0");
    let seen = reached(|text| !found.runs(entry, line_of(&source, text)).is_empty());
    assert_eq!(seen, (0..DEPTH).collect::<Vec<_>>());
}

#[test]
fn lists_two_inis_run_from_each_other_are_followed_to_the_depth_limit_and_no_further() {
    let (mut mine, mut theirs) = (String::from("namespace = Mine\n[TextureOverrideComponent0]\nhash = 12345678\nrun = CommandList\\Theirs\\L0\n"), String::from("namespace = Theirs\n"));
    for list in 0..LISTS {
        let (here, there) = if list % 2 == 0 { (&mut theirs, "Mine") } else { (&mut mine, "Theirs") };
        *here += &format!("[CommandListL{list}]\n{}\n", draw(list));
        if list + 1 < LISTS {
            *here += &format!("run = CommandList\\{there}\\L{}\n", list + 1);
        }
    }
    let programs = Program::read_beside(&[], &[("mine.ini", &mine), ("theirs.ini", &theirs)]);
    let inputs = inputs(&kinds(&LOADER, &programs.iter().collect::<Vec<_>>()), &Scene::at_rest(&LOADER));
    let found = xxmi_eval::load_set::read(&LOADER, &programs, &inputs, &Default::default()).found.remove(0);
    let entry = found.entry("TextureOverrideComponent0");
    let top = line_of(&mine, "run = CommandList\\Theirs\\L0");
    let seen = reached(|text| match mine.lines().any(|line| line == text) {
        true => !found.runs(entry, line_of(&mine, text)).is_empty(),
        false => !found.runs_beside(entry, top, Some((1, line_of(&theirs, text)))).is_empty(),
    });
    assert_eq!(seen, (0..DEPTH).collect::<Vec<_>>());
}

#[test]
fn a_list_past_the_depth_limit_ends_what_a_later_pass_is_told_it_bound_as_it_may_run_one() {
    let mut source = String::from("[TextureOverrideComponent0]\nhash = 12345678\ncs-u1 = ResourceA\nrun = CommandListL0\nrun = CustomShaderPass\n[CustomShaderPass]\ncs = Pass.hlsl\ndispatch = 1, 1, 1\n[ResourceA]\n");
    for list in 0..LISTS {
        source += &format!("[CommandListL{list}]\nrun = CommandListL{}\n", list + 1);
    }
    let found = run(&[&source]).remove(0);
    assert_eq!(found.written().into_iter().collect::<Vec<_>>(), Vec::<&str>::new());
    let shallow = source.replace("run = CommandListL0\n", "run = CommandListPlain\n") + "[CommandListPlain]\n";
    assert_eq!(run(&[&shallow]).remove(0).written().into_iter().collect::<Vec<_>>(), ["resourcea"]);
}
