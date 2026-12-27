// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::fixture::LOADER;
use xxmi_eval::{Binding, Conditions, Param};
use xxmi_program::{Program, DEPTH};
use xxmi_host::Scene;
use xxmi_kinds::{inputs, kinds};
use xxmi_syntax::{link::{File, LoadSet, Registry}, Document, Origin};

use crate::conditions::line_of;

const MINE: &str = r"namespace = Mine
[Constants]
global persist $form = 0
[KeyForm]
key = VK_F1
type = cycle
$form = 0,1
[TextureOverrideComponent0]
hash = aa
match_first_index = 0
run = CommandList\Theirs\Draw
[TextureOverrideComponent1]
hash = aa
match_first_index = 100
drawindexed = 3, 0, 0
";

const PASS: &str = "cs = Pass.hlsl\ndispatch = 1, 1, 1\n";

type Way = Vec<(String, String)>;

fn walked(theirs: &str) -> (Vec<Program>, Conditions) {
    walked_among(&[("mine.ini", MINE), ("theirs.ini", theirs)])
}

pub(crate) fn walked_among(inis: &[(&str, &str)]) -> (Vec<Program>, Conditions) {
    walked_beside(&[], inis)
}

fn walked_beside(outside: &[&Registry], inis: &[(&str, &str)]) -> (Vec<Program>, Conditions) {
    let programs = Program::read_beside(outside, inis);
    let inputs = inputs(&kinds(&LOADER, &programs.iter().collect::<Vec<_>>()), &Scene::at_rest(&LOADER));
    let found = xxmi_eval::load_set::read(&LOADER, &programs, &inputs, &Default::default()).found.remove(0);
    (programs, found)
}

fn passes(theirs: &str, entry: &str) -> Vec<(usize, String, Vec<Way>)> {
    let (programs, found) = walked(theirs);
    let way = |way: &Vec<(&str, &str)>| way.iter().map(|(at, held)| (at.to_string(), held.to_string())).collect();
    found.computes_away(found.entry(entry)).into_iter().map(|away| (away.program, programs[away.program].sections[away.section].name.clone(), away.bound.iter().map(way).collect())).collect()
}

fn named(theirs: &str, entry: &str) -> Vec<String> {
    passes(theirs, entry).into_iter().map(|(_, name, _)| name).collect()
}

fn way(at: &str, held: &str) -> Way {
    vec![(at.to_string(), held.to_string())]
}

#[test]
fn a_pass_a_list_in_another_ini_runs_is_listed_for_the_entry_reaching_it_with_what_each_way_bound_at_its_own_stage() {
    let theirs = format!("namespace = Theirs\n[Constants]\nglobal persist $own = 0\n[KeyOwn]\nkey = VK_F2\ntype = cycle\n$own = 0,1\n[CommandListDraw]\nif $own == 1\n    ps-t7 = ResourceA\n    vb0 = ResourceN\nendif\nif $\\Mine\\form == 0\n    cs-t60 = ResourceN\nelse\n    cs-t60 = ResourceA\nendif\nrun = CustomShaderPass\n[CustomShaderPass]\n{PASS}[ResourceN]\n[ResourceA]\n");
    let listed = passes(&theirs, "TextureOverrideComponent0");
    assert_eq!(listed.len(), 1);
    let (program, name, mut ways) = listed.into_iter().next().unwrap();
    ways.sort();
    assert_eq!((program, name.to_lowercase().as_str()), (1, "customshaderpass"));
    assert_eq!(ways, [way("cs-t60", r"resource\theirs\a"), way("cs-t60", r"resource\theirs\n")]);
    assert_eq!(named(&theirs, "TextureOverrideComponent1"), Vec::<String>::new());
}

#[test]
fn a_pass_another_ini_runs_reads_what_was_bound_since_the_pass_run_before_it_on_its_way_across_the_lists_it_calls() {
    let theirs = format!("namespace = Theirs\n[CommandListDraw]\ncs-t1 = ResourceN\nrun = CustomShaderOne\ncs-t2 = ResourceA\nrun = CommandListPlain\nrun = CommandList\\Third\\Plain\nif $\\Mine\\form == 1\n    run = CustomShaderOne\nelse\n    run = CustomShaderTwo\nendif\ncs-t5 = ResourceA\nif $\\Mine\\form == 1\n    cs-t6 = ResourceN\nelse\n    run = CustomShaderThree\nendif\nrun = CustomShaderFour\n[CommandListPlain]\ncs-t3 = ResourceN\n[CustomShaderOne]\n{PASS}[CustomShaderTwo]\n{PASS}[CustomShaderThree]\n{PASS}[CustomShaderFour]\n{PASS}[ResourceN]\n[ResourceA]\n");
    let third = "namespace = Third\n[CommandListPlain]\ncs-t4 = ResourceB\n[ResourceB]\n";
    let (programs, found) = walked_among(&[("mine.ini", MINE), ("theirs.ini", &theirs), ("third.ini", third)]);
    let held = |away: &xxmi_eval::Away<'_>| {
        let ways = away.bound.iter().map(|way| way.iter().map(|&(at, held)| (at.to_string(), held.to_string())).collect());
        (programs[away.program].sections[away.section].name.to_lowercase(), ways.collect::<Vec<Way>>())
    };
    let ways: Vec<(String, Vec<Way>)> = found.computes_away(found.entry("TextureOverrideComponent0")).iter().map(held).collect();
    let two: Way = [("cs-t2", r"resource\theirs\a"), ("cs-t3", r"resource\theirs\n"), ("cs-t4", r"resource\third\b")].map(|(at, held)| (at.to_string(), held.to_string())).to_vec();
    let four: Way = [("cs-t5", r"resource\theirs\a"), ("cs-t6", r"resource\theirs\n")].map(|(at, held)| (at.to_string(), held.to_string())).to_vec();
    let named = |name: &str, ways: Vec<Way>| (name.to_string(), ways);
    let expected = [named("customshaderone", vec![way("cs-t1", r"resource\theirs\n"), two.clone()]), named("customshadertwo", vec![two]), named("customshaderthree", vec![way("cs-t5", r"resource\theirs\a")]), named("customshaderfour", vec![four, way("cs-t5", r"resource\theirs\a")])];
    assert_eq!(ways, expected);
}

#[test]
fn a_pass_lists_in_another_ini_reach_is_listed_to_the_depth_limit_and_no_further() {
    let lists = DEPTH + 2;
    let mut theirs = String::from("namespace = Theirs\n[CommandListDraw]\nrun = CommandListL0\n");
    for list in 0..lists {
        theirs += &format!("[CommandListL{list}]\nrun = CustomShaderP{list}\nrun = CommandListL{}\n[CustomShaderP{list}]\n{PASS}", list + 1);
    }
    assert_eq!(named(&theirs, "TextureOverrideComponent0").len(), DEPTH - 2);
}

#[test]
fn a_pass_another_ini_runs_while_its_constants_load_belongs_to_no_entry() {
    let theirs = format!("namespace = Theirs\n[Constants]\ncs-t1 = ResourceN\nrun = CustomShaderInit\n[CustomShaderInit]\n{PASS}[CommandListDraw]\ndrawindexed = 3, 0, 0\n[ResourceN]\n");
    for entry in ["Constants", "TextureOverrideComponent0", "TextureOverrideComponent1"] {
        assert_eq!(named(&theirs, entry), Vec::<String>::new());
    }
}

const MERGE: &str = "cs-cb8 = ref vs-cb4\ncs-u6 = ResourceMergedRW\nrun = CustomShader\\Loader\\SkeletonMerger\n";

const RANGE: &str = "namespace = Loader\n[Constants]\nglobal $vg_offset = 0\nglobal $vg_count = 0\n";

fn merged(mine: &str, theirs: &str) -> Conditions {
    walked_among(&[("mine.ini", mine), ("theirs.ini", theirs), ("loader.ini", &format!("{RANGE}[CustomShaderSkeletonMerger]\n{PASS}"))]).1
}

fn ranges(found: &Conditions, entry: &str) -> Vec<(Option<f64>, Option<f64>)> {
    found.merges(found.entry(entry)).into_iter().map(|run| (run.offset, run.count)).collect()
}

fn merges(mine: &str, theirs: &str, entry: &str) -> Vec<(Option<f64>, Option<f64>)> {
    ranges(&merged(mine, theirs), entry)
}

#[test]
fn a_merge_a_list_in_another_ini_runs_is_the_entrys_once_whatever_else_its_switches_bind_by_the_frameworks_name_or_as_a_copy_given_a_range() {
    let stock = format!("namespace = Theirs\n[CommandListDraw]\n$\\Loader\\vg_offset = 4\n$\\Loader\\vg_count = 9\nif $\\Mine\\form == 0\n    cs-t1 = ResourceN\nelse\n    cs-t1 = ResourceA\nendif\nrun = CommandListMerge\n[CommandListMerge]\n{MERGE}[ResourceMergedRW]\n[ResourceN]\n[ResourceA]\n");
    assert_eq!(merges(MINE, &stock, "TextureOverrideComponent0"), [(Some(4.0), Some(9.0))]);
    assert_eq!(merges(MINE, &stock, "TextureOverrideComponent1"), []);
    let copy = stock.replace("run = CustomShader\\Loader\\SkeletonMerger", "run = CustomShaderBones") + "[CustomShaderBones]\n" + PASS;
    assert_eq!(merges(MINE, &copy, "TextureOverrideComponent0"), [(Some(4.0), Some(9.0))]);
    assert_eq!(merges(MINE, &copy.replace("$\\Loader\\vg_count = 9\n", ""), "TextureOverrideComponent0"), []);
    assert_eq!(merges(MINE, &copy.replace("cs-cb8 = ref vs-cb4\n", ""), "TextureOverrideComponent0"), []);
    let loader = format!("{RANGE}[CustomShaderSkeletonMerger]\n{PASS}[CommandListOther]\n");
    let outside = Registry::of(&LoadSet::new(vec![File { path: String::from("loader.ini"), document: Document::parse(loader.as_bytes(), Origin::Included), origin: Origin::Included }]));
    let other = stock.replace("run = CommandListMerge\n", "run = CommandListMerge\n$\\Loader\\vg_offset = 7\nrun = CommandList\\Loader\\Other\n");
    let (_, unloaded) = walked_beside(&[&outside], &[("mine.ini", MINE), ("theirs.ini", &other)]);
    assert_eq!(ranges(&unloaded, "TextureOverrideComponent0"), [(Some(4.0), Some(9.0))]);
}

#[test]
fn a_merge_a_second_part_runs_in_its_own_ini_by_the_frameworks_name_or_as_a_copy_given_a_range_is_that_parts_alone() {
    let merging = MERGE.replace("CustomShader\\Loader\\SkeletonMerger", "{run}");
    let mine = |run: &str| format!("namespace = Mine\n[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\ndrawindexed = 3, 0, 0\n[TextureOverrideComponent1]\nhash = aa\nmatch_first_index = 50\ndrawindexed = 3, 0, 0\n[TextureOverrideComponent2]\nhash = aa\nmatch_first_index = 100\n$\\Loader\\vg_offset = 4\n$\\Loader\\vg_count = 9\n{}drawindexed = 3, 0, 0\n[CustomShaderBones]\n{PASS}[ResourceMergedRW]\n", merging.replace("{run}", run));
    for run in ["CustomShader\\Loader\\SkeletonMerger", "CustomShaderBones"] {
        assert_eq!(merges(&mine(run), "namespace = Theirs\n", "TextureOverrideComponent2"), [(Some(4.0), Some(9.0))], "{run}");
        assert_eq!(merges(&mine(run), "namespace = Theirs\n", "TextureOverrideComponent0"), [], "{run}");
    }
    assert_eq!(merges(&mine("CustomShaderBones").replace("$\\Loader\\vg_count = 9\n", ""), "namespace = Theirs\n", "TextureOverrideComponent2"), []);
}

#[test]
fn a_run_another_ini_makes_at_its_present_or_on_a_press_belongs_to_no_entry() {
    let at = |section: &str| format!("namespace = Theirs\n[{section}]\n{MERGE}cs-t1 = ResourceN\nrun = CustomShaderPass\n[CustomShaderPass]\n{PASS}[CommandListDraw]\ndrawindexed = 3, 0, 0\n[ResourceMergedRW]\n[ResourceN]\n");
    let pressed = format!("{MINE}[KeyMerge]\nkey = VK_F2\nrun = CommandList\\Theirs\\Both\n");
    for (mine, theirs) in [(MINE, at("Present")), (pressed.as_str(), at("CommandListBoth"))] {
        for entry in ["TextureOverrideComponent0", "TextureOverrideComponent1"] {
            let found = merged(mine, &theirs);
            assert_eq!((found.merges(found.entry(entry)), found.computes_away(found.entry(entry))), (vec![], vec![]), "{theirs}");
        }
    }
}

const HERE: &str = "namespace = Mine\n[Constants]\nglobal persist $form = 0\n[KeyForm]\nkey = VK_F1\ntype = cycle\n$form = 0,1\n[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\nif $form == 0\n    cs-t1 = ResourceA\nelse\n    cs-t1 = ResourceB\nendif\nrun = CustomShaderPass\ndrawindexed = 3, 0, 0\n[CustomShaderPass]\ncs = Pass.hlsl\ndispatch = 1, 1, 1\n[ResourceA]\n[ResourceB]\n";

#[test]
fn a_pass_of_the_ini_itself_says_what_each_way_to_it_held_and_when() {
    let programs = Program::read_beside(&[], &[("mine.ini", HERE)]);
    let inputs = inputs(&kinds(&LOADER, &programs.iter().collect::<Vec<_>>()), &Scene::at_rest(&LOADER));
    let found = xxmi_eval::load_set::read(&LOADER, &programs, &inputs, &Default::default()).found.remove(0);
    let ran = found.computes(found.entry("textureoverridecomponent0"));
    let [pass] = &ran[..] else { panic!("{ran:?}") };
    assert!(pass.pass.eq_ignore_ascii_case("customshaderpass"));
    let [(first, one), (second, other)] = &pass.ways[..] else { panic!("{:?}", pass.ways) };
    assert_ne!(first, second);
    assert_ne!(one.iter().find(|(at, _)| *at == "cs-t1"), other.iter().find(|(at, _)| *at == "cs-t1"));
}

#[test]
fn a_list_in_another_ini_a_plain_run_calls_runs_its_post_lines_after_the_callers_draw() {
    let mine = "namespace = Mine\n[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\nrun = CommandList\\Theirs\\Set\nif $\\Theirs\\v == 1\n    drawindexed = 3, 0, 0\nendif\n";
    let theirs = "namespace = Theirs\n[Constants]\nglobal $v = 0\n[CommandListSet]\n$v = 1\npost $v = 0\n";
    let programs = Program::read_beside(&[], &[("mine.ini", mine), ("theirs.ini", theirs)]);
    let inputs = inputs(&kinds(&LOADER, &programs.iter().collect::<Vec<_>>()), &Scene::at_rest(&LOADER));
    let found = xxmi_eval::load_set::read(&LOADER, &programs, &inputs, &Default::default()).found.remove(0);
    assert!(found.at("TextureOverrideComponent0", 6).is_always());
}

#[test]
fn a_pass_another_ini_runs_once_a_frame_by_a_flag_its_present_clears_runs_every_frame_and_never_without_it_beside_an_ini_out_of_reach() {
    let theirs = |present: &str| format!("namespace = Theirs\n[Constants]\nglobal $applied = 0\n[Present]\n{present}[CommandListDraw]\nif $applied == 0\n    $applied = 1\n    run = CustomShaderPass\nendif\n[CustomShaderPass]\n{PASS}");
    let whens = |present: &str| {
        let unreached = "namespace = Other\n[Constants]\nglobal $v = 0\n[Present]\n$v = 1\n";
        let (_, found) = walked_among(&[("mine.ini", MINE), ("theirs.ini", &theirs(present)), ("other.ini", unreached)]);
        found.computes_away(found.entry("TextureOverrideComponent0")).into_iter().flat_map(|away| away.when).collect::<Vec<_>>()
    };
    let cleared = whens("$applied = 0\n");
    assert!(!cleared.is_empty() && cleared.iter().all(|when| when.is_always()), "{cleared:?}");
    assert!(whens("").iter().all(|when| when.is_never()));
}

#[test]
fn a_pass_of_the_ini_itself_reads_what_an_earlier_run_left_bound_beside_what_it_binds() {
    let ini = "namespace = Mine
[TextureOverrideComponent0]
hash = aa
match_first_index = 0
cs-t1 = ResourceN
run = CustomShaderOne
cs-t2 = ResourceA
run = CustomShaderTwo
drawindexed = 3, 0, 0
[CustomShaderOne]
cs = One.hlsl
dispatch = 1, 1, 1
[CustomShaderTwo]
cs = Two.hlsl
dispatch = 1, 1, 1
[ResourceN]
[ResourceA]
";
    let (_, found) = walked_among(&[("mine.ini", ini)]);
    let bound: Vec<Vec<(&str, &str)>> = found.computes(found.entry("TextureOverrideComponent0")).into_iter().map(|pass| pass.bound).collect();
    assert_eq!(bound, [vec![("cs-t1", "resourcen")], vec![("cs-t1", "resourcen"), ("cs-t2", "resourcea")]]);
}

#[test]
fn a_pass_s_parameter_a_test_sets_is_rows_by_that_test_whatever_the_others_hold_and_splits_no_way() {
    let ini = "namespace = Mine\n[Constants]\nglobal persist $d = 0\nglobal persist $e = 0\n[KeyD]\nkey = VK_F2\ntype = cycle\n$d = 0,1\n[KeyE]\nkey = VK_F3\ntype = cycle\n$e = 0,1\n[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\nx88 = 2\nif $d == 1\n    y88 = 0.6\nendif\nif $e == 1\n    z88 = 0.7\nendif\nrun = CustomShaderPass\ndrawindexed = 3, 0, 0\n[CustomShaderPass]\ncs = Pass.hlsl\ndispatch = 1, 1, 1\n";
    let (_, found) = walked_among(&[("mine.ini", ini)]);
    let ran = found.computes(found.entry("TextureOverrideComponent0"));
    let [pass] = &ran[..] else { panic!("{}", ran.len()) };
    let [(way, _)] = &pass.ways[..] else { panic!("{}", pass.ways.len()) };
    assert!(found.condition(way).is_always());
    let given = |state: [(&str, i32); 2]| -> Vec<Option<Param<'_>>> {
        let state = state.iter().map(|&(name, value)| (String::from(name), value)).collect();
        pass.params[0].iter().map(|(_, rows)| rows.at(&state).copied()).collect()
    };
    let number = |n: f64| Some(Param::Number(n));
    assert_eq!(pass.params[0].iter().map(|(name, _)| *name).collect::<Vec<_>>(), ["x88", "y88", "z88"]);
    assert_eq!(given([(r"\mine\d", 0), (r"\mine\e", 1)]), [number(2.0), number(0.0), number(0.7)]);
    assert_eq!(given([(r"\mine\d", 1), (r"\mine\e", 0)]), [number(2.0), number(0.6), number(0.0)]);
}

#[test]
fn a_pass_of_the_ini_itself_holds_no_register_another_ini_alone_names() {
    let mine = format!("namespace = Mine\n[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\nrun = CommandList\\Theirs\\Draw\ncs-t1 = ResourceN\nrun = CustomShaderPass\n[CustomShaderPass]\n{PASS}[ResourceN]\n");
    let (_, found) = walked_among(&[("mine.ini", &mine), ("theirs.ini", "namespace = Theirs\n[CommandListDraw]\ncs-t60 = ResourceA\n[ResourceA]\n")]);
    let bound: Vec<Vec<(&str, &str)>> = found.computes(found.entry("TextureOverrideComponent0")).into_iter().map(|pass| pass.bound).collect();
    assert_eq!(bound, [vec![("cs-t1", "resourcen")]]);
}

#[test]
fn an_ini_parameter_is_one_value_whichever_ini_sets_it() {
    let mine = "namespace = Mine\n[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\nx88 = 2\nrun = CommandList\\Theirs\\Draw\nrun = CustomShaderOver\n[CustomShaderOver]\nps = Over.hlsl\ndrawindexed = 3, 0, 0\n";
    let theirs = format!("namespace = Theirs\n[CommandListDraw]\nrun = CustomShaderPass\nx88 = 4\ny88 = 5\nz88 = 0\n[CustomShaderPass]\n{PASS}");
    let (_, found) = walked_among(&[("mine.ini", mine), ("theirs.ini", &theirs)]);
    let entry = found.entry("TextureOverrideComponent0");
    let passed: Vec<_> = found.computes_away(entry).into_iter().map(|pass| pass.params).collect();
    let always = |n: f64| xxmi_logic::Rows::always(Param::Number(n));
    assert_eq!(passed, [vec![vec![("x88", always(2.0)), ("y88", always(5.0)), ("z88", always(0.0))]]]);
    let drawn: Vec<_> = found.runs(entry, 9).into_iter().map(|run| run.params.iter().map(|(name, rows)| (*name, rows.rows()[0].1)).collect::<Vec<_>>()).collect();
    assert_eq!(drawn, [vec![("x88", Param::Number(4.0)), ("y88", Param::Number(5.0))]]);
}

#[test]
fn the_merger_runs_with_the_offset_and_count_its_section_sets_before_it() {
    let ini = "[TextureOverrideComponent0]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 6\n$\\loader\\vg_offset = 4\n$\\loader\\vg_count = 5\nrun = CommandListMerge\ndrawindexed = 3, 0, 0\n[CommandListMerge]\ncs-cb8 = ref vs-cb4\ncs-u6 = ResourceSkeleton\nrun = CustomShader\\loader\\SkeletonMerger\n[ResourceSkeleton]\ntype = RWBuffer\narray = 768\n";
    let merger = "namespace = loader\n[Constants]\nglobal $vg_offset = 0\nglobal $vg_count = 0\n[CustomShaderSkeletonMerger]\ncs = Merge.hlsl\ndispatch = 1, 1, 1\n";
    let (_, found) = walked_among(&[("mine.ini", ini), ("loader.ini", merger)]);
    let merged: Vec<_> = found.merges(found.entry("TextureOverrideComponent0")).iter().map(|run| (run.offset, run.count)).collect();
    assert_eq!(merged, [(Some(4.0), Some(5.0))]);
}

#[test]
fn every_pass_run_after_the_merger_reads_what_it_left_bound_and_is_named_not_taken_for_it() {
    let ini = r"[TextureOverrideComponent0]
hash = 0a0b0c0d
match_first_index = 0
match_index_count = 6
$\loader\vg_offset = 4
$\loader\vg_count = 5
run = CommandListMerge
drawindexed = 3, 0, 0
[CommandListMerge]
cs-cb8 = ref vs-cb4
cs-u6 = ResourceSkeleton
run = CustomShader\loader\SkeletonMerger
vb0 = ResourceOut
run = CustomShaderMine
run = CustomShaderTheirs
[CustomShaderMine]
cs = Mine.hlsl
cs-u5 = ResourceOut
dispatch = 1, 1, 1
[CustomShaderTheirs]
cs = Theirs.hlsl
cs-u5 = ResourceOut
dispatch = 1, 1, 1
[ResourceSkeleton]
type = RWBuffer
array = 768
[ResourceOut]
";
    let merger = "namespace = loader\n[Constants]\nglobal $vg_offset = 0\nglobal $vg_count = 0\n[CustomShaderSkeletonMerger]\ncs = Merge.hlsl\ndispatch = 1, 1, 1\n";
    let (_, found) = walked_among(&[("mine.ini", ini), ("loader.ini", merger)]);
    let entry = found.entry("TextureOverrideComponent0");
    assert_eq!(found.computed_into(entry), ["customshadermine", "customshadertheirs"]);
    let bound: Vec<Vec<(&str, &str)>> = found.computes(entry).into_iter().map(|pass| pass.bound).collect();
    assert_eq!(bound, [[("cs-u5", "resourceout"), ("cs-u6", "resourceskeleton")]; 2]);
}

#[test]
fn a_ranged_run_binding_the_merger_s_registers_that_reads_a_copy_of_what_the_merger_wrote_is_the_mod_s_own_pass() {
    let ini = |reads: &str| format!("namespace = Mine\n[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\n$\\loader\\vg_offset = 0\n$\\loader\\vg_count = 4\nrun = CommandListBuild\ndrawindexed = 3, 0, 0\n[CommandListBuild]\ncs-cb8 = ref vs-cb4\ncs-u6 = ResourceMerged\nrun = CustomShaderMerge\nResourceCopy = copy ResourceMerged\ncs-cb8 = ref vs-cb4\n{reads}cs-u6 = ResourcePose\nrun = CustomShaderPose\n[CustomShaderMerge]\ncs = Merge.hlsl\ndispatch = 1, 1, 1\n[CustomShaderPose]\ncs = Pose.hlsl\ndispatch = 1, 1, 1\n[ResourceMerged]\n[ResourceCopy]\n[ResourcePose]\n[ResourceOther]\n");
    let merged = |reads: &str| {
        let (_, found) = walked_among(&[("mine.ini", &ini(reads)), ("loader.ini", "namespace = loader\n[Constants]\nglobal $vg_offset = 0\nglobal $vg_count = 0\n")]);
        let writes = found.slot("cs-u6").expect("the merger's output");
        let runs = found.merges(found.entry("TextureOverrideComponent0"));
        runs.iter().filter_map(|run| run.bound.iter().find(|(slot, _)| *slot == writes).map(|(_, held)| format!("{held:?}"))).collect::<Vec<_>>()
    };
    assert_eq!(merged("cs-t38 = ResourceCopy\n"), ["Resource(\"resourcemerged\")"]);
    assert_eq!(merged("cs-t38 = ResourceOther\n"), ["Resource(\"resourcemerged\")", "Resource(\"resourcepose\")"]);
}

#[test]
fn what_a_run_nothing_knows_binds_at_a_compute_view_is_written_every_way_the_loader_reaches_it_but_not_what_the_framework_s_pass_binds() {
    let ini = "namespace = Mine\n[Constants]\nglobal persist $form = 0\n[KeyForm]\nkey = VK_F1\ntype = cycle\n$form = 0,1\n[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\ndrawindexed = 3, 0, 0\n[TextureOverrideComponent1]\nhash = aa\nmatch_first_index = 100\nrun = CommandListBuild\nrun = CommandList\\Theirs\\Draw\ndrawindexed = 3, 0, 0\n\
[CommandListBuild]\ncs-u6 = ResourceMerged\nrun = CustomShader\\loader\\SkeletonMerger\nif $form == 0\n    cs-u6 = ResourceA\nelse\n    cs-u6 = ResourceB\nendif\nrun = CustomShaderPass\n[CommandListNobodyRuns]\ncs-u6 = ResourceC\nrun = CustomShaderPass\n[CustomShaderPass]\ncs = Pass.hlsl\ndispatch = 1, 1, 1\n[ResourceMerged]\n[ResourceA]\n[ResourceB]\n[ResourceC]\n";
    let theirs = format!("namespace = Theirs\n[CommandListDraw]\ncs-u5 = ResourceFar\nrun = CustomShaderPass\n[CustomShaderPass]\n{PASS}[ResourceFar]\n");
    let (_, found) = walked_among(&[("mine.ini", ini), ("theirs.ini", &theirs)]);
    assert_eq!(found.written().into_iter().collect::<Vec<_>>(), [r"resource\theirs\far", "resourcea", "resourceb"]);
}

const BONES: &str = "namespace = Mine\n[TextureOverrideBones]\nhash = f02baf77\nfilter_index = 9933.5\n[TextureOverrideComponent1]\nhash = aa\nmatch_first_index = 100\nResourceOtherNow = copy vs-cb4\nResourceOtherBefore = copy vs-cb3\nResourceTwice = copy vs-cb3\ndrawindexed = 3, 100, 0\n[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\ncs-cb8 = ref vs-cb4\nif vs-cb3 == 9933.5\n    cs-cb9 = ref vs-cb3\nelse\n    cs-cb9 = ref cs-cb8\nendif\ncs-cb10 = ref ResourceOtherNow\ncs-cb11 = ref ResourceOtherBefore\ncs-cb12 = ref ResourceOtherKept\ncs-cb13 = ref ResourceTwice\ncs-t3 = null\ncs-u5 = ResourceOut\nrun = CustomShaderPass\ndrawindexed = 3, 0, 0\n[CustomShaderPass]\ncs = Pass.hlsl\ndispatch = 1, 1, 1\n[ResourceOtherNow]\n[ResourceOtherBefore]\n[ResourceOtherKept]\n[ResourceTwice]\n[ResourceOut]\n[Present]\nResourceOtherKept = copy ResourceOtherNow\nResourceTwice = copy ResourceOtherNow\n";

#[test]
fn what_a_pass_holds_that_is_no_resource_is_the_game_s_bones_by_the_part_that_saved_them_or_nothing_one_way_where_the_mark_holds() {
    let programs = Program::read_beside(&[], &[("mine.ini", BONES)]);
    let inputs = inputs(&kinds(&LOADER, &programs.iter().collect::<Vec<_>>()), &Scene::at_rest(&LOADER));
    let found = xxmi_eval::load_set::read(&LOADER, &programs, &inputs, &Default::default()).found.remove(0);
    let ran = found.computes(found.entry("textureoverridecomponent0"));
    let [pass] = &ran[..] else { panic!("{ran:?}") };
    let [others] = &pass.others[..] else { panic!("{:?}", pass.others) };
    let (own, other) = (found.entry("textureoverridecomponent0"), found.entry("textureoverridecomponent1"));
    let mut held: Vec<(&str, Binding)> = others.clone();
    held.sort_by_key(|(at, _)| *at);
    assert_eq!(held, [("cs-cb10", Binding::Saved("vs-cb4", other)), ("cs-cb11", Binding::Saved("vs-cb3", other)), ("cs-cb12", Binding::Kept("vs-cb4", other)), ("cs-cb13", Binding::Saved("vs-cb3", other)), ("cs-cb8", Binding::Saved("vs-cb4", own)), ("cs-cb9", Binding::Saved("vs-cb3", own)), ("cs-t3", Binding::Null)]);
}

const MIXED: &str = "namespace = Mine\n[Constants]\nglobal persist $m = 0\n[KeyM]\nkey = VK_F2\ntype = cycle\n$m = 0,1\n[TextureOverrideComponent1]\nhash = aa\nmatch_first_index = 100\nif $m == 1\n    ResourceMixed = copy vs-cb4\nelse\n    ResourceMixed = ref ResourceOut\nendif\ndrawindexed = 3, 100, 0\n[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\ncs-cb8 = ref ResourceMixedKept\nrun = CustomShaderPass\ndrawindexed = 3, 0, 0\n[CustomShaderPass]\ncs = Pass.hlsl\ndispatch = 1, 1, 1\n[ResourceMixed]\n[ResourceMixedKept]\n[ResourceOut]\n[Present]\nResourceMixedKept = copy ResourceMixed\n";

#[test]
fn what_a_copy_at_present_holds_is_kept_as_the_game_s_bones_one_way_and_the_resource_it_held_the_other() {
    let programs = Program::read_beside(&[], &[("mine.ini", MIXED)]);
    let inputs = inputs(&kinds(&LOADER, &programs.iter().collect::<Vec<_>>()), &Scene::at_rest(&LOADER));
    let found = xxmi_eval::load_set::read(&LOADER, &programs, &inputs, &Default::default()).found.remove(0);
    let ran = found.computes(found.entry("textureoverridecomponent0"));
    let [pass] = &ran[..] else { panic!("{ran:?}") };
    let other = found.entry("textureoverridecomponent1");
    assert_eq!(pass.bound, [("cs-cb8", "resourceout")]);
    assert_eq!(pass.others, [vec![], vec![("cs-cb8", Binding::Kept("vs-cb4", other))]]);
}

#[test]
fn what_a_pass_writes_is_read_a_register_at_a_time_however_many_ways_its_registers_switch_apart() {
    const REGISTERS: usize = 32;
    let (mut keys, mut declared, mut binds) = (String::new(), String::new(), String::new());
    for n in 0..REGISTERS {
        keys += &format!("[KeyA{n}]\nkey = VK_F1\ntype = cycle\n$a{n} = 0,1\n");
        declared += &format!("global persist $a{n} = 0\n");
        binds += &format!("if $a{n} == 0\n    cs-t{n} = ResourceA\nelse\n    cs-t{n} = ResourceB\nendif\n");
    }
    let ini = format!("namespace = Mine\n[Constants]\n{declared}{keys}[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\n{binds}if $a0 == 0\n    cs-u5 = ResourceOut\nelse\n    cs-u5 = ResourceOther\nendif\nrun = CustomShaderPass\nvb0 = ResourceOther\ndrawindexed = 3, 0, 0\n[CustomShaderPass]\n{PASS}[ResourceA]\n[ResourceB]\n[ResourceOut]\n[ResourceOther]\n[ResourceElsewhere]\n");
    let (_, found) = walked_among(&[("mine.ini", &ini)]);
    assert_eq!(found.written().into_iter().collect::<Vec<_>>(), ["resourceother", "resourceout"]);
    let entry = found.entry("TextureOverrideComponent0");
    assert_eq!(found.computed_into(entry), ["customshaderpass"]);
    let (_, apart) = walked_among(&[("mine.ini", &ini.replace("vb0 = ResourceOther", "vb0 = ResourceElsewhere"))]);
    assert!(apart.computed_into(apart.entry("TextureOverrideComponent0")).is_empty());
}

#[test]
fn a_draw_a_run_passes_by_in_another_inis_list_is_never_drawn_there_and_one_an_identity_decides_is_not_told() {
    let theirs = "namespace = Theirs\n[Constants]\nglobal $mode = 0\n[CommandListDraw]\nif $mode == 1\nrun = CommandListSubmit\nendif\n[CommandListSubmit]\ndrawindexed = 3, 0, 0\n";
    let told = |body: &str, run: &str| {
        let mine = format!("namespace = Mine\n[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\n{body}");
        let (_, found) = walked_among(&[("mine.ini", &mine), ("theirs.ini", theirs)]);
        found.within_beside(found.entry("textureoverridecomponent0"), line_of(&mine, run), (1, line_of(theirs, "drawindexed = 3, 0, 0"))).map(|when| (when.is_never(), when.is_always()))
    };
    let run = "run = CommandList\\Theirs\\Draw";
    assert_eq!(told(&format!("$\\Theirs\\mode = 2\n{run}\n"), run), Some((true, false)));
    assert_eq!(told(&format!("$\\Theirs\\mode = 1\n{run}\n"), run), Some((false, true)));
    let probed = format!("run = CommandListProbe\n[CommandListProbe]\nchecktextureoverride = ps-t0\n[TextureOverrideMap]\nhash = bbbbbbbb\nResourceKept = ref ps-t1\n$\\Theirs\\mode = 1\n{run}\n[ResourceKept]\n");
    assert_eq!(told(&probed, "run = CommandListProbe"), None);
}

#[test]
fn a_draw_a_run_comes_back_for_in_its_own_ini_is_not_told_beside() {
    let told = |(mine, run): (&str, &str), theirs: &str, program: usize| {
        let (_, found) = walked_among(&[("mine.ini", mine), ("theirs.ini", theirs)]);
        let of = if program == 0 { mine } else { theirs };
        found.within_beside(found.entry("textureoverridecomponent0"), line_of(mine, run), (program, line_of(of, "drawindexed = 3, 0, 0"))).map(|when| when.is_never())
    };
    let part = "namespace = Mine\n[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\n";
    let own = format!("{part}run = CommandListAll\n[CommandListAll]\nrun = CommandList\\Theirs\\Bind\nrun = CommandList\\Mine\\Submit\n[CommandListSubmit]\ndrawindexed = 3, 0, 0\n");
    assert_eq!(told((&own, "run = CommandListAll"), "namespace = Theirs\n[CommandListBind]\nps-t3 = ResourceA\n[ResourceA]\nfilename = a.dds\n", 0), None);
}

#[test]
fn what_a_section_a_check_may_run_in_another_ini_writes_is_not_known_after_it_nor_what_is_set_by_it() {
    let part = |ini: &str, of: u32, list: &str| format!("[TextureOverrideComponent{of}]\nhash = aaaaaaaa\nmatch_first_index = {of}00\nmatch_index_count = 300\nrun = CommandList{list}\n{ini}");
    let never = |inis: &[(&str, &str)], program: usize| {
        let (_, found) = walked_among(inis);
        found.within_beside(found.entry("textureoverridecomponent0"), line_of(inis[0].1, "run = CommandList\\Theirs\\Draw"), (program, line_of(inis[program].1, "drawindexed = 3, 0, 0"))).is_some_and(|when| when.is_never())
    };
    let mine = |before: &str, after: &str| format!("namespace = Mine\n[TextureOverrideComponent0]\nhash = aaaaaaaa\nmatch_first_index = 0\nmatch_index_count = 300\n{before}run = CommandList\\Theirs\\Draw\n{after}");
    let skin = |body: &str| format!("[TextureOverrideSkin]\nhash = bbbbbbbb\n{body}");

    let third = format!("namespace = Third\n[Constants]\nglobal $mode = 0\n{}", part("[CommandListMode]\nif $mode == 1\ndrawindexed = 3, 0, 0\nelse\ndrawindexed = 6, 3, 0\nendif\n", 2, "Mode"));
    let passes = |check: &str| format!("namespace = Theirs\n[Constants]\nglobal $hit = 0\n{}{}", part(&format!("[CommandListDraw]\n$hit = 0\n{check}$\\Third\\mode = 0\nif $hit == 1\n$\\Third\\mode = 1\nendif\nrun = CommandList\\Third\\Mode\n"), 1, "Draw"), skin("$hit = 1\n"));
    let through = |check: &str| never(&[("mine.ini", &mine("", "")), ("theirs.ini", &passes(check)), ("third.ini", &third)], 2);
    let one = format!("namespace = Theirs\n[Constants]\nglobal $hit = 0\n{}[ResourceZ]\n{}", part("[CommandListDraw]\n$hit = 0\nchecktextureoverride = ps-t0\nif $hit == 1\ndrawindexed = 3, 0, 0\nelse\ndrawindexed = 6, 3, 0\nendif\n", 1, "Draw"), skin("$hit = 1\n"));
    assert_eq!([never(&[("mine.ini", &mine("", "")), ("theirs.ini", &one)], 1), through("checktextureoverride = ps-t0\n")], [false; 2]);

    let moded = format!("namespace = Theirs\n[Constants]\nglobal $mode = 0\nglobal $hit = 0\n{}", part("[CommandListHit]\n$hit = 3\n[CommandListDraw]\nif $mode == 1 || $hit == 3\ndrawindexed = 3, 0, 0\nelse\ndrawindexed = 6, 3, 0\nendif\n", 1, "Draw"));
    let checked = |set: &str, body: &str, present: &str| mine(&format!("$hit = 0\n$\\Theirs\\hit = 0\n$\\Theirs\\mode = 0\nchecktextureoverride = ps-t0\n{set}"), &format!("[Constants]\nglobal $hit = 0\nglobal $seen = 0\n{present}{}", skin(body)));
    let kept = checked("if $hit > 2\n$\\Theirs\\mode = 1\nendif\n", "if $k == 1\n$hit = 3\nendif\n", "global persist $k = 0\n[KeyK]\nkey = 1\ntype = cycle\n$k = 0,1\n[Present]\nif $hit == 3\n$seen = 1\nendif\n");
    let listed = checked("", "run = CommandList\\Theirs\\Hit\n", "");
    assert_eq!([&kept, &listed].map(|mine| never(&[("mine.ini", mine), ("theirs.ini", &moded)], 1)), [false; 2]);

    let flagged = format!("namespace = Theirs\n{}{}[ResourceFlag]\n[ResourceOn]\nfilename = on.dds\n", part("[CommandListDraw]\nResourceFlag = null\nchecktextureoverride = ps-t0\nif ResourceFlag !== null\ndrawindexed = 3, 0, 0\nelse\ndrawindexed = 6, 3, 0\nendif\n", 1, "Draw"), skin("ResourceFlag = ref ResourceOn\n"));
    assert!(!never(&[("mine.ini", &mine("", "")), ("theirs.ini", &flagged)], 1));
}

#[test]
fn a_draw_passed_by_on_a_variable_a_section_of_its_own_ini_sets_is_told_only_where_the_run_set_it_whole_first() {
    let list = "[CommandListDraw]\nif $mode > 2\ndrawindexed = 3, 0, 0\nelse\ndrawindexed = 6, 3, 0\nendif\n";
    let key = "global $mode = 0\nglobal $other = 0\nglobal $worn = 0\nglobal persist $k = 0\n[KeyK]\nkey = VK_F3\ntype = cycle\n$k = 0,1\n";
    let tested = |test: &str, before: &str, sets: &str, beside: &str| {
        let list = list.replace("$mode > 2", test);
        let mine = format!("namespace = Mine\n[TextureOverrideComponent0]\nhash = aaaaaaaa\nmatch_first_index = 0\n{before}run = CommandList\\Theirs\\Draw\n[Constants]\nglobal persist $j = 0\n[KeyJ]\nkey = VK_F4\ntype = cycle\n$j = 0,1\n[CommandListSet]\n$\\Theirs\\mode = 3\n[TextureOverrideWorn]\nhash = cccccccc\n$\\Theirs\\worn = 0\n");
        let theirs = format!("namespace = Theirs\n[Constants]\n{key}[TextureOverrideComponent1]\nhash = aaaaaaaa\nmatch_first_index = 300\n{sets}run = CommandListDraw\n{list}[ResourceFlag]\n[ResourceOther]\n");
        let (_, found) = walked_among(&[("mine.ini", &mine), ("theirs.ini", &theirs), ("other.ini", beside)]);
        found.within_beside(found.entry("textureoverridecomponent0"), line_of(&mine, "run = CommandList\\Theirs\\Draw"), (1, line_of(&theirs, "drawindexed = 3, 0, 0"))).map(|when| when.is_never())
    };
    let told = |before: &str, sets: &str, beside: &str| tested("$mode > 2", before, sets, beside);
    let (mode, passed, open) = ("$\\Theirs\\mode", Some(true), None);
    assert_eq!([told("", "$mode = $k * 3\n", ""), told("", "$other = 3\n", "")], [open, passed]);
    assert_eq!(told(&format!("{mode} = 0\n"), "$mode = 3\n", ""), passed, "set by the run");
    assert_eq!(told(&format!("{mode} = $\\Theirs\\other\n"), "$mode = 3\n$other = 3\n", ""), open, "set from what it does not know");
    assert_eq!(told(&format!("if $j == 1\n{mode} = 0\nendif\n"), "$mode = 3\n", ""), open, "set on one way");
    assert_eq!(told(&format!("{mode} = 0\nif $\\Theirs\\other == 3\n{mode} = 3\nendif\n"), "$mode = 3\n$other = 3\n", ""), open, "set again under what it does not know");
    assert_eq!(told(&format!("{mode} = 0\n{mode} = $\\Theirs\\other\n"), "$mode = 3\n$other = 3\n", ""), open, "set again from what it does not know");
    assert_eq!(told(&format!("{mode} = 0\nif $\\Theirs\\other == 3\nrun = CommandListSet\nendif\n"), "$mode = 3\n$other = 3\n", ""), open, "set again in a list it may run");
    assert_ne!(tested("$worn > 2", "checktextureoverride = ps-t0\n", "$worn = 3\n", ""), passed, "set under an identity");
    let binds = "ResourceFlag = ref ps-t0\nResourceOther = ref ps-t1\n";
    let flag = |before: &str| tested("ResourceFlag !== null", before, binds, "");
    assert_eq!(flag("Resource\\Theirs\\Flag = null\n"), passed, "bound by the run");
    assert_ne!(flag("Resource\\Theirs\\Flag = ref Resource\\Theirs\\Other\n"), passed, "bound from what it does not know");
    assert_eq!(told(&format!("{mode} = 0\nchecktextureoverride = ps-t0\n"), "$mode = $k * 3\n", "[TextureOverrideSkin]\nhash = bbbbbbbb\n$\\Theirs\\mode = 3\nResourceA = ref ps-t1\n[ResourceA]\n"), open, "set by a check in an ini none runs");
}

#[test]
fn a_draw_passed_by_is_not_told_after_a_write_on_another_way_or_under_a_test_of_what_the_run_does_not_know() {
    let told = |mine: &str, sets: &str, list: &str| {
        let mine = format!("namespace = Mine\n[TextureOverrideComponent0]\nhash = aaaaaaaa\nmatch_first_index = 0\n$\\Theirs\\go = 1\n{mine}");
        let theirs = format!("namespace = Theirs\n[Constants]\nglobal $go = 0\nglobal $mode = 0\nglobal $m2 = 0\nglobal persist $k = 0\nglobal persist $s = 0\n[KeyK]\nkey = VK_F3\ntype = cycle\n$k = 0,1\n[KeyS]\nkey = VK_F4\ntype = cycle\n$s = 0,1\n[TextureOverrideComponent1]\nhash = aaaaaaaa\nmatch_first_index = 300\n$go = 1\n{sets}run = CommandListDraw\n[CommandListDraw]\nif $go == 1\n{list}endif\n$go = 0\n");
        let (_, found) = walked_among(&[("mine.ini", &mine), ("theirs.ini", &theirs)]);
        found.within_beside(found.entry("textureoverridecomponent0"), line_of(&mine, mine.lines().find(|line| line.contains("run = ")).unwrap()), (1, line_of(&theirs, "drawindexed = 3, 0, 0"))).map(|when| when.is_never())
    };
    let run = "run = CommandList\\Theirs\\Draw\n";
    let tested = |test: &str| format!("if {test}\ndrawindexed = 3, 0, 0\nelse\ndrawindexed = 6, 3, 0\nendif\n");
    let under = format!("$m2 = 1\nif $mode == 0\n$m2 = 0\nendif\n{}", tested("$m2 == 1"));
    assert_eq!([told(run, "$mode = $k * 3\n", &under), told(run, "", &under)], [None, Some(true)], "written under it");
    let ways = "if $\\Theirs\\s == 1\n$\\Theirs\\mode = 0\nelse\npre run = CommandList\\Theirs\\Draw\nendif\n";
    assert_eq!(told(ways, "$mode = $k * 3\n", &tested("$mode > 2")), None, "written on the other way");
    let past = format!("if $\\Theirs\\mode == 9\nx1 = 1\nendif\n$\\Theirs\\mode = 0\n{run}");
    assert_eq!(told(&past, "$mode = $k * 3\n", &tested("$mode > 2")), Some(true), "written past it");
    assert_eq!(told(run, "x87 = $k * 3\n", &tested("x87 > 2")), None, "an ini parameter");
}

#[test]
fn a_draw_passed_by_is_not_told_after_a_check_the_run_may_have_made_nor_a_bind_it_may_not_have_skipped() {
    let told = |theirs: &str| {
        let mine = "namespace = Mine\n[TextureOverrideComponent0]\nhash = aaaaaaaa\nmatch_first_index = 0\nrun = CommandList\\Theirs\\Draw\n";
        let theirs = format!("namespace = Theirs\n[Constants]\nglobal $hit = 0\nglobal $mode = 0\nglobal persist $k = 0\n[KeyK]\nkey = VK_F3\ntype = cycle\n$k = 0,1\n{theirs}drawindexed = 3, 0, 0\nelse\ndrawindexed = 6, 3, 0\nendif\n[ResourceOn]\nfilename = on.dds\n[ResourceOther]\n[ResourceFlag]\n");
        let (_, found) = walked_among(&[("mine.ini", mine), ("theirs.ini", &theirs)]);
        found.within_beside(found.entry("textureoverridecomponent0"), line_of(mine, "run = CommandList\\Theirs\\Draw"), (1, line_of(&theirs, "drawindexed = 3, 0, 0"))).map(|when| when.is_never())
    };
    let part = "[TextureOverrideComponent1]\nhash = aaaaaaaa\nmatch_first_index = 300\n";
    let checks = |test: &str| told(&format!("[TextureOverrideSkin]\nhash = bbbbbbbb\n$hit = 1\n{part}$mode = $k * 3\nrun = CommandListDraw\n[CommandListDraw]\n$hit = 0\n{test}\nchecktextureoverride = ps-t0\nendif\nif $hit == 1\n"));
    assert_eq!([checks("if $mode > 2"), checks("if 0 == 1")], [None, Some(true)]);
    let binds = |other: &str| told(&format!("[Present]\nResourceOther = null\n{part}{other}run = CommandListDraw\n[CommandListDraw]\nResourceFlag = null\nResourceFlag = ref ResourceOther unless_null\nif ResourceFlag !== null\n"));
    assert_eq!([binds("ResourceOther = ref ResourceOn\n"), binds("")], [None, Some(true)]);
}
