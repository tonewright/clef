// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_syntax::Work;

use crate::{Program, Source, Stmt};

fn marks(source: &str) -> Vec<(String, String, String, bool)> {
    let program = Program::read(source);
    let name = |at: u32| program.index.bindings[at as usize].clone();
    let mut out = Vec::new();
    for section in &program.sections {
        let mut runs: Vec<u32> = Vec::new();
        Stmt::each(&section.body, &mut |stmt| match stmt {
            Stmt::Run { id, .. } | Stmt::Dispatch { id, .. } => runs.push(*id as u32),
            Stmt::Bind { to, from: Source::Written { run, at }, .. } => out.push((section.name.clone(), name(*to), name(*at), runs.last() == Some(run))),
            _ => {}
        });
    }
    out.sort();
    out
}

fn one(section: &str, resource: &str) -> (String, String, String, bool) {
    (section.to_string(), resource.to_string(), String::from("cs-u5"), true)
}

const PASS: &str = "
[Present]
cs-t37 = ResourceTable
cs-u5 = ResourcePalette
run = CustomShaderGather

[CustomShaderGather]
cs = Gather.hlsl
dispatch = 1, 1, 1

[ResourceTable]
[ResourcePalette]
";

#[test]
fn a_pass_s_run_marks_what_it_binds_at_an_unordered_register_and_nothing_it_reads() {
    assert_eq!(marks(PASS), [one("customshadergather", "resourcepalette"), one("present", "resourcepalette")]);
    assert!(marks(&PASS.replace("run = CustomShaderGather\n", "run = CommandListOther\n[CommandListOther]\n")).is_empty());
    assert!(marks(&PASS.replace("cs-u5 = ResourcePalette\n", "cs-u5 = ref vs-cb4\n")).is_empty());
}

#[test]
fn a_run_of_a_custom_shader_another_ini_holds_is_a_pass_and_of_its_list_is_not() {
    let framework = PASS.replace("run = CustomShaderGather\n", "run = CustomShader\\WWMIv1\\SkeletonRemapper\n");
    assert_eq!(marks(&framework), [one("present", "resourcepalette")]);
    assert!(marks(&framework.replace("run = CustomShader\\WWMIv1", "run = CommandList\\WWMIv1")).is_empty());
}

#[test]
fn a_register_bound_two_lists_above_a_pass_is_marked_where_the_pass_runs() {
    let deep = PASS.replace("run = CustomShaderGather\n", "run = CommandListOuter\n").replacen("[Present]", "[CommandListInner]\nrun = CustomShaderGather\n[CommandListOuter]\nrun = CommandListInner\n[Present]", 1);
    assert_eq!(marks(&deep), [one("commandlistinner", "resourcepalette"), one("customshadergather", "resourcepalette")]);
}

#[test]
fn a_register_bound_in_an_arm_is_bound_at_a_run_after_it_unless_every_arm_binds_it_again() {
    let arm = PASS.replace("cs-u5 = ResourcePalette\n", "if $x == 1\n    cs-u5 = ResourcePalette\nendif\n");
    assert_eq!(marks(&arm), [one("customshadergather", "resourcepalette"), one("present", "resourcepalette")]);
    let both = PASS.replace("cs-u5 = ResourcePalette\n", "cs-u5 = ResourceTable\nif $x == 1\n    cs-u5 = ResourcePalette\nelse\n    cs-u5 = ResourcePalette\nendif\n");
    assert_eq!(marks(&both), [one("customshadergather", "resourcepalette"), one("present", "resourcepalette")]);
}

#[test]
fn a_register_a_list_s_caller_bound_is_marked_at_the_pass_the_list_runs() {
    let list = PASS.replace("run = CustomShaderGather\n", "run = CommandListGather\n[CommandListGather]\nrun = CustomShaderGather\n");
    assert_eq!(marks(&list), [one("commandlistgather", "resourcepalette"), one("customshadergather", "resourcepalette")]);
    let first = PASS.replace("run = CustomShaderGather\n", "run = CommandListGather\n").replacen("[Present]", "[CommandListGather]\ncs-u6 = ResourceOther\nrun = CustomShaderGather\n[Present]", 1) + "[ResourceOther]\n";
    let other = |section: &str| (section.to_string(), String::from("resourceother"), String::from("cs-u6"), true);
    assert_eq!(marks(&first), [other("commandlistgather"), one("commandlistgather", "resourcepalette"), other("customshadergather"), one("customshadergather", "resourcepalette")]);
}

#[test]
fn a_register_a_pass_s_own_section_binds_is_marked_after_the_run_of_it_too() {
    let own = PASS.replace("cs-u5 = ResourcePalette\nrun", "run").replace("cs = Gather.hlsl\n", "cs = Gather.hlsl\ncs-u5 = ResourcePalette\n");
    assert_eq!(marks(&own), [one("customshadergather", "resourcepalette"), one("present", "resourcepalette")]);
}

type Named = Vec<(String, String)>;
type Read = (String, Work, Named, Named, Vec<(String, Vec<f32>)>);

fn passes(source: &str) -> Vec<Read> {
    let program = Program::read(source);
    let name = |at: u32| program.index.bindings[at as usize].clone();
    let named = |pairs: &[(u32, u32)]| pairs.iter().map(|&(a, b)| (name(a), name(b))).collect();
    let pass = |pass: &crate::Pass| {
        let cleared = pass.cleared.iter().map(|cleared| (name(cleared.binding), cleared.values.clone())).collect();
        (program.sections[pass.section].name.clone(), pass.work, named(&pass.writes), named(&pass.described), cleared)
    };
    program.index.passes.iter().map(pass).collect()
}

fn pairs(pairs: &[(&str, &str)]) -> Named {
    pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

const CAPTURE: &str = "
[TextureOverrideBody]
hash = 1
run = CustomShaderCapture
ps-t118 = ResourceColor
drawindexed = 3, 0, 0

[CustomShaderCapture]
ps = Capture.hlsl
ResourceColor = copy_desc o0
ResourceDepth = copy_desc od
clear = ResourceColor 0 0 0 0
clear = ResourceDepth 1 0
ResourceKeep = ref o0
o1 = null
o0 = ResourceColor
od = ResourceDepth
run = CommandListDraw
o0 = ref ResourceKeep

[CommandListDraw]
if $x == 1
    drawindexed = 6, 0, 0
else
    drawindexed = 3, 0, 0
endif

[ResourceColor]
[ResourceDepth]
[ResourceKeep]
";

#[test]
fn a_custom_shader_writes_the_targets_and_depth_bound_at_the_draws_it_reaches_with_what_shapes_and_clears_them() {
    let cleared = vec![(String::from("resourcecolor"), vec![0.0; 4]), (String::from("resourcedepth"), vec![1.0, 0.0])];
    let capture = (String::from("customshadercapture"), Work::Draw, pairs(&[("o0", "resourcecolor"), ("od", "resourcedepth")]), pairs(&[("resourcecolor", "o0"), ("resourcedepth", "od")]), cleared);
    assert_eq!(passes(CAPTURE), [capture]);
    let caller = CAPTURE.replace("run = CustomShaderCapture\n", "o2 = ResourceKeep\nrun = CustomShaderCapture\n");
    assert_eq!(passes(&caller)[0].2, pairs(&[("o2", "resourcekeep"), ("o0", "resourcecolor"), ("od", "resourcedepth")]));
    assert_eq!([Program::read(CAPTURE).index.drawn_beside("customshadercapture"), Program::read(CAPTURE).index.drawn_beside("commandlistdraw")], [vec!["od"], vec![]]);
}

#[test]
fn a_target_a_draw_pass_clears_is_read_with_its_depth_and_both_clears_and_one_it_does_not_clear_is_none() {
    let target = |source: &str, name: &str| Program::read(source).index.target(name);
    assert_eq!(target(CAPTURE, "resourcecolor"), Some(crate::Target { name: String::from("Color"), depth: true, colour: [0.0; 4], cleared: 1.0 }));
    let flat = CAPTURE.replace("od = ResourceDepth
", "").replace("ResourceColor 0 0 0 0", "ResourceColor 1");
    assert_eq!(target(&flat, "resourcecolor"), Some(crate::Target { name: String::from("Color"), depth: false, colour: [1.0, 0.0, 0.0, 0.0], cleared: 0.0 }));
    assert_eq!(target(&CAPTURE.replace("clear = ResourceColor 0 0 0 0
", ""), "resourcecolor"), None);
    assert_eq!(target(CAPTURE, "resourcekeep"), None);
}

#[test]
fn a_dispatch_writes_its_compute_views_under_an_if_and_a_draw_none_of_them() {
    let arm = PASS.replace("cs-u5 = ResourcePalette\n", "if $x == 1\n    cs-u5 = ResourcePalette\nendif\nps-u1 = ResourceTable\n");
    assert_eq!(passes(&arm), [(String::from("customshadergather"), Work::Dispatch, pairs(&[("cs-u5", "resourcepalette")]), Vec::new(), Vec::new())]);
    let drawn = arm.replace("dispatch = 1, 1, 1", "draw = 4, 0");
    assert_eq!(passes(&drawn)[0].2, pairs(&[("ps-u1", "resourcetable")]));
}

#[test]
fn a_mod_dispatches_what_its_passes_write_and_what_a_run_of_another_ini_writes_of_what_it_bound() {
    let handed = PASS.replace("run = CustomShaderGather\n", "run = CustomShaderGather\ncs-u6 = ResourceTable\ncs-u7 = ResourceOther\nrun = CustomShader\\Theirs\\Pass\n");
    let program = Program::read(&handed);
    let written = [String::from("cs-u6")];
    assert_eq!(program.index.dispatched(&|_| &written), ["resourcepalette", "resourcetable"]);
}

#[test]
fn a_list_two_custom_shaders_run_draws_into_what_each_bound() {
    let shared = "[CustomShaderA]\no0 = ResourceA\nrun = CommandListDraw\n[CustomShaderB]\no0 = ResourceB\nrun = CommandListDraw\n[CommandListDraw]\no1 = ResourceC\ndraw = 4, 0\n[ResourceA]\n[ResourceB]\n[ResourceC]\n";
    let writes: Vec<Named> = passes(shared).into_iter().map(|pass| pass.2).collect();
    assert_eq!(writes, [pairs(&[("o1", "resourcec"), ("o0", "resourcea")]), pairs(&[("o1", "resourcec"), ("o0", "resourceb")])]);
}

#[test]
fn a_custom_shader_that_dispatches_and_draws_is_two_passes() {
    let both = PASS.replace("dispatch = 1, 1, 1\n", "dispatch = 1, 1, 1\no0 = ResourceTable\ndraw = 4, 0\n");
    let works: Vec<(Work, Named)> = passes(&both).into_iter().map(|pass| (pass.1, pass.2)).collect();
    assert_eq!(works, [(Work::Dispatch, pairs(&[("cs-u5", "resourcepalette")])), (Work::Draw, pairs(&[("o0", "resourcetable")]))]);
}

#[test]
fn a_pass_writes_what_its_slots_hold_as_it_works_whoever_bound_them_there() {
    let written = |lines: &str, list: &str| passes(&format!("[CustomShaderA]\ncs = a.hlsl\n{lines}\ndispatch = 1, 1, 1\n[CommandListB]\n{list}\n[ResourceX]\n"))[0].2.clone();
    let bound = pairs(&[("cs-u0", "resourcex")]);
    assert_eq!(written("cs-u0 = ResourceX\npost cs-u0 = null", ""), bound, "a post line runs after the work");
    assert_eq!(written("run = CommandListB", "cs-u0 = ResourceX"), bound, "a list leaves what it binds");
    assert_eq!(written("run = CommandListB", "cs-u0 = ResourceX\npost cs-u0 = null"), bound, "its post lines wait for its caller's");
    assert_eq!(written("pre run = CommandListB", "cs-u0 = ResourceX\npost cs-u0 = null"), [], "where a phase is named they run with it");
    assert_eq!(written("cs-u0 = ResourceX\nrun = CommandListB", "cs-u0 = null"), []);
    let nested = |lines: &str, bind: &str| written(&format!("{lines}\nrun = CommandListB"), &format!("run = CommandListC\n[CommandListC]\n{bind}"));
    assert_eq!([nested("", "cs-u0 = ResourceX"), nested("cs-u0 = ResourceX", "cs-u0 = null")], [bound.clone(), Vec::new()], "a list leaves what the lists it runs bind");
    assert_eq!(written("cs-u1 = ResourceX\ncs-u0 = ref cs-u1\ncs-u1 = null", ""), bound, "a slot takes what another holds");
}

#[test]
fn a_pass_is_not_said_to_write_what_an_earlier_list_left_bound() {
    let left = PASS.replace("run = CustomShaderGather\n", "run = CommandListEarlier\nrun = CustomShaderGather\n[CommandListEarlier]\ncs-u6 = ResourceTable\n");
    assert_eq!(passes(&left)[0].2, pairs(&[("cs-u5", "resourcepalette")]));
}
