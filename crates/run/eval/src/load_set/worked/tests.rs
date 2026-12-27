// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_logic::Diagram;

use super::Worked;
use crate::conditions::Given;
use xxmi_framework_table::fixture::LOADER;
use xxmi_program::{reaching, Program};
use xxmi_logic::symbolic::Leaf;
use xxmi_host::{Host, Scene};
use xxmi_given::Inputs;

fn lists(on: u32) -> String {
    format!("namespace = lib\n[Constants]\nglobal $on = {on}\n[CommandListDraw]\ndrawindexed = 3, 0, 0\n")
}

fn kept(worked: &Worked) -> usize {
    worked.runs()
}

#[test]
fn a_program_reaching_the_same_programs_under_the_same_inputs_and_givens_is_worked_out_once_across_load_sets() {
    let plain = "namespace = user\n[TextureOverrideA]\nhash = aa\nrun = CommandList\\lib\\Draw\n";
    let shaded = "namespace = user\n[TextureOverrideA]\nhash = aa\nrun = CustomShaderBody\n[CustomShaderBody]\nps = Body.hlsl\nrun = CommandList\\lib\\Draw\n";
    let other = "namespace = other\n[Constants]\nglobal $x = 0\n";
    let lists = lists(0);
    for user in [plain, shaded] {
        let worked = Worked::keeping();
        let set = |inis: &[(&str, &str)]| {
            let programs = Program::read_beside(&[], inis);
            crate::load_set::read(&LOADER, &programs, &Inputs::default(), &worked);
            kept(&worked)
        };
        let had = set(&[("user.ini", user), ("lists.ini", &lists)]);
        assert_eq!(set(&[("other.ini", other), ("user.ini", user), ("lists.ini", &lists)]), had + 1);
    }
}

#[test]
fn a_program_is_worked_out_again_where_a_program_it_reaches_an_input_it_names_or_what_it_is_given_differs() {
    let user = |value: u32| format!("namespace = user\n[TextureOverrideA]\nhash = aa\nif $\\lib\\on == {value}\n    run = CommandList\\lib\\Draw\nendif\n");
    let worked = Worked::keeping();
    let work = |(user, lists): (&str, &str), inputs: &Inputs, given: &Given| {
        let programs = Program::read_beside(&[], &[("user.ini", user), ("lists.ini", lists)]);
        let all: Vec<&Program> = programs.iter().collect();
        let scenes: Vec<Scene> = all.iter().map(|program| Scene::drawing(&LOADER, program)).collect();
        let hosts: Vec<&dyn Host> = scenes.iter().map(|scene| scene as &dyn Host).collect();
        worked.conditions(&LOADER, (&all, &hosts, &reaching(&all)), (&worked.known(&all), 0), inputs, given);
        kept(&worked)
    };
    let moved = |name: &str| {
        let mut inputs = Inputs::default();
        inputs.values.insert(name.to_string(), vec![0.0, 1.0]);
        inputs
    };
    let given = Given { variables: [(String::from(r"\lib\on"), Diagram::leaf(Leaf::Num(1.0)))].into_iter().collect(), ..Given::default() };
    let (none, one, two, on) = (Given::default(), user(1), user(2), lists(1));
    let set = (one.as_str(), &lists(0)[..]);
    let kept = [
        work(set, &Inputs::default(), &none),
        work(set, &moved(r"\other\x"), &none),
        work((&two, set.1), &Inputs::default(), &none),
        work((set.0, &on), &Inputs::default(), &none),
        work(set, &moved(r"\lib\on"), &none),
        work(set, &Inputs::default(), &given),
    ];
    assert_eq!(kept, [1, 1, 2, 3, 4, 5]);
}

const WRITTEN: &str = "namespace = a\n[TextureOverrideA]\nhash = aa\nvb0 = ResourceStill\nif $x == 1 && ps-t1 == 7.5\n    vb0 = ResourceMoved\nendif\ndrawindexed = 3, 0, 0\n[Constants]\nglobal persist $x = 0\n[ResourceStill]\n[ResourceMoved]\n";
const PLAIN: &str = "namespace = b\n[TextureOverrideB]\nhash = bb\nvb0 = ResourceB\ndrawindexed = 3, 0, 0\n[ResourceB]\n";

#[test]
fn a_second_read_works_out_only_the_programs_that_met_what_it_decides() {
    let programs = Program::read_beside(&[], &[("a.ini", WRITTEN), ("b.ini", PLAIN)]);
    let mut inputs = Inputs::default();
    inputs.values.insert(String::from(r"\a\x"), vec![0.0, 1.0]);
    let worked = Worked::keeping();
    let read = crate::load_set::read(&LOADER, &programs, &inputs, &worked);
    let had = kept(&worked);
    read.taking_written().unwrap();
    assert_eq!(kept(&worked), had + 1);
}

#[test]
fn a_mod_read_again_where_the_game_binds_otherwise_is_worked_out_again_only_where_a_run_asked_what_differs() {
    let part = |body: &str| format!("[ShaderOverrideGlow]\nhash = 3df800c350681ec9\nfilter_index = 3000\n[TextureOverrideA]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 100\nps-t3 = ResourceA\n{body}\ndrawindexed = 100, 0, 0\n[ResourceA]\n[ResourceB]\n");
    let worked_out = |body: &str| {
        let worked = Worked::keeping();
        let read = |slots: &[(u32, u32)]| {
            let programs = [Program::read(&part(body)).seeing(xxmi_facts::Seen::default().with(0, 100, slots.iter().copied()))];
            let found = |worked: &Worked| {
                let found = crate::load_set::read(&LOADER, &programs, &Inputs::default(), worked).found.remove(0);
                let entry = programs[0].index.entries[programs[0].section("textureoverridea").unwrap()];
                let line = part(body).lines().position(|line| line.starts_with("drawindexed")).unwrap();
                format!("{:?}", found.runs(entry, line).iter().map(|run| (run.when.clone(), run.bound.clone())).collect::<Vec<_>>())
            };
            assert_eq!(found(&worked), found(&Worked::default()), "{body}");
            kept(&worked)
        };
        [read(&[(3, 98), (9, 98)]), read(&[(3, 98), (9, 98), (12, 71)]), read(&[(3, 98), (9, 71)]), read(&[(3, 98)])]
    };
    assert_eq!(worked_out("ps-t9 = ResourceB"), [1, 1, 1, 1]);
    assert_eq!(worked_out("if ps-t9->format == 98\nps-t9 = ResourceB\nendif"), [1, 1, 2, 3]);
    assert_eq!(worked_out("if ps == 3000\nps-t9 = ResourceB\nendif"), [1, 1, 1, 2]);
}

#[test]
fn a_guarded_pass_another_program_holds_is_told_by_its_place_in_the_load_set_the_read_was_taken_from() {
    let user = "namespace = user\n[TextureOverrideA]\nhash = aa\nrun = CommandList\\lib\\Tint\ndrawindexed = 3, 0, 0\n";
    let lib = "namespace = lib\n[Constants]\nglobal $x = 0\nglobal $last = -1\n[CommandListTint]\nif $last != $x\nrun = CustomShaderTint\n$last = $x\nendif\nps-t3 = ref ResourceTinted\n[CustomShaderTint]\nvs = Tint.hlsl\nps = Tint.hlsl\no0 = ResourceTinted\ndraw = 3, 0\n[ResourceTinted]\n";
    let other = "namespace = other\n[Constants]\nglobal $y = 0\n";
    let programs = Program::read_beside(&[], &[("other.ini", other), ("user.ini", user), ("lib.ini", lib)]);
    let mut inputs = Inputs::default();
    inputs.values.insert(String::from(r"\lib\x"), vec![0.0, 1.0]);
    let guarded = |worked: &Worked| crate::load_set::read(&LOADER, &programs, &inputs, worked).found[1].guarded().to_vec();
    assert_eq!((guarded(&Worked::keeping()), guarded(&Worked::default())), (vec![(Some(2), String::from("customshadertint"))], vec![(Some(2), String::from("customshadertint"))]));
}
