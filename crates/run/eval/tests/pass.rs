// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::{fixture::LOADER, Framework};
use xxmi_eval::conditions;
use xxmi_program::Program;
use xxmi_facts::Seen;
use xxmi_host::Scene;
use xxmi_kinds::{inputs, kinds};

use crate::conditions::{line_of, run};
use crate::runs::{runs, runs_in};

const FILTERED: &str = r"
[ShaderOverrideBackface]
hash = 3df800c350681ec9
filter_index = 1000

[ShaderOverrideFace]
hash = 28102185eb4bab31
filter_index = 1001

[TextureOverrideComponent0]
hash = 12345678
match_first_index = 0
match_index_count = 100
run = CommandListBase
run = CommandListPiece

[TextureOverrideComponent1]
hash = 12345678
match_first_index = 100
match_index_count = 50
if ps == 1001
    ps-t1 = ResourceFace
endif
drawindexed = 50, 100, 0

[CommandListBase]
if ps != 1000
    ps-t3 = ResourceBase
else
    ps-t0 = ResourceBase
endif
drawindexed = 10, 0, 0

[CommandListPiece]
if ps != 1000
    ps-t3 = ResourceDiffuse
    ps-t0 = ResourceNormal
else
    ps-t0 = ResourceDiffuse
endif
drawindexed = 20, 10, 0

[ResourceBase]
[ResourceDiffuse]
[ResourceNormal]
[ResourceFace]
";

fn sheets(source: &str, entry: &str, draw: &str) -> Vec<Vec<(String, String)>> {
    runs(source, entry, draw).into_iter().map(|(_, bound)| bound.into_iter().filter(|(slot, _)| slot.starts_with("ps-t")).collect()).collect()
}

pub(crate) fn bound(pairs: &[(&str, &str)]) -> Vec<Vec<(String, String)>> {
    vec![pairs.iter().map(|(slot, held)| ((*slot).to_string(), (*held).to_string())).collect()]
}

#[test]
fn a_shader_filter_test_or_a_variable_its_section_sets_for_the_draw_takes_the_way_that_binds_more_of_the_part_s_sheets() {
    let worn = bound(&[("ps-t0", "resourcenormal"), ("ps-t3", "resourcediffuse")]);
    assert_eq!(sheets(FILTERED, "TextureOverrideComponent0", "drawindexed = 20, 10, 0"), worn);
    let set = FILTERED.replacen("filter_index = 1000\n", "filter_index = 1000\n$back = 1\npost $back = 0\n", 1);
    let carried = format!("[Constants]\nglobal $back = 0\n{}", set.replace("[CommandListPiece]\nif ps != 1000", "[CommandListPiece]\nif $back == 0"));
    assert_eq!(sheets(&carried, "TextureOverrideComponent0", "drawindexed = 20, 10, 0"), worn);
}

#[test]
fn every_draw_of_a_part_takes_the_filter_its_part_draws_under() {
    let worn = sheets(FILTERED, "TextureOverrideComponent0", "drawindexed = 10, 0, 0");
    assert_eq!(worn, bound(&[("ps-t3", "resourcebase")]));
}

#[test]
fn a_filter_only_one_part_binds_more_under_holds_in_that_part() {
    let worn = sheets(FILTERED, "TextureOverrideComponent1", "drawindexed = 50, 100, 0");
    assert_eq!(worn, bound(&[("ps-t1", "resourceface")]));
}

#[test]
fn ways_binding_as_many_sheets_differently_leave_the_filter_unknown() {
    let even = "[ShaderOverrideBackface]
hash = 3df800c350681ec9
filter_index = 1000
[TextureOverrideComponent0]
hash = 12345678
match_first_index = 0
match_index_count = 100
if ps == 1000
    ps-t0 = ResourceDiffuse
else
    ps-t0 = ResourceNormal
endif
drawindexed = 20, 10, 0
[ResourceDiffuse]
[ResourceNormal]
";
    let worn = sheets(even, "TextureOverrideComponent0", "drawindexed = 20, 10, 0");
    assert_eq!(worn, bound(&[("ps-t0", "unknown")]));
}

#[test]
fn a_vertex_shader_filter_that_copies_one_sheet_over_another_is_not_the_part_s_pass() {
    let outlined = "[ShaderOverrideOutline]
hash = 3df800c350681ec9
filter_index = 2000
[TextureOverrideComponent0]
hash = 12345678
match_first_index = 0
match_index_count = 100
ps-t0 = ResourceNormal
ps-t3 = ResourceDiffuse
run = CommandListOutline
drawindexed = 20, 10, 0
[CommandListOutline]
if vs == 2000
    ps-t0 = ref ps-t3
endif
[ResourceDiffuse]
[ResourceNormal]
";
    let worn = bound(&[("ps-t0", "resourcenormal"), ("ps-t3", "resourcediffuse")]);
    assert_eq!(sheets(outlined, "TextureOverrideComponent0", "drawindexed = 20, 10, 0"), worn);
    let by_pixel = outlined.replace("if vs == 2000", "if ps == 2000");
    assert_eq!(sheets(&by_pixel, "TextureOverrideComponent0", "drawindexed = 20, 10, 0"), worn);
    let each_build = outlined.replace("if vs == 2000\n    ps-t0 = ref ps-t3\nendif", "if ps == 2000\n    ps-t5 = ResourceNormal\nelse\n    ps-t5 = ResourceNormal\n    ps-t6 = ResourceNormal\nendif");
    let both = bound(&[("ps-t0", "resourcenormal"), ("ps-t3", "resourcediffuse"), ("ps-t5", "resourcenormal"), ("ps-t6", "resourcenormal")]);
    assert_eq!(sheets(&each_build, "TextureOverrideComponent0", "drawindexed = 20, 10, 0"), both);
}

#[test]
fn a_filter_binding_every_sheet_the_base_binds_and_an_input_more_the_game_binds_is_the_base_pass_s_variant() {
    let glowing = "[ShaderOverrideGlow]
hash = 3df800c350681ec9
filter_index = 3000
[TextureOverrideComponent0]
hash = 12345678
match_first_index = 0
match_index_count = 100
ps-t0 = ResourceNormal
ps-t3 = ResourceDiffuse
if ps == 3000
    ps-t9 = ResourceGlow
endif
drawindexed = 100, 0, 0
[ResourceDiffuse]
[ResourceNormal]
[ResourceGlow]
";
    let game = [(0, 98), (3, 98), (9, 98)];
    let full = bound(&[("ps-t0", "resourcenormal"), ("ps-t3", "resourcediffuse"), ("ps-t9", "resourceglow")]);
    assert_eq!(seen_sheets(glowing, &game), bound(&[("ps-t0", "resourcenormal"), ("ps-t3", "resourcediffuse")]));
    assert_eq!(seen_sheets(glowing, &game[..2]), full, "the mod's own register");
    let own = glowing.replace("ps-t0 = ResourceNormal\nps-t3 = ResourceDiffuse\nif ps == 3000\n", "ps-t3 = ResourceDiffuse\nif ps == 3000\n    ps-t0 = ResourceNormal\n");
    assert_eq!(seen_sheets(&own, &game), full);
}

#[test]
fn a_filter_that_only_adds_a_sheet_to_the_base_s_wears_it_and_runs_what_the_base_runs() {
    let masked = "[Constants]
global $main = 0
[ShaderOverrideMasked]
hash = 3df800c350681ec9
filter_index = 1000
[ShaderOverrideOutline]
hash = 28102185eb4bab31
filter_index = 1001
[TextureOverrideComponent0]
hash = 12345678
match_first_index = 0
match_index_count = 100
ps-t8 = ResourceGlow
if ps == 1000
    ps-t7 = ResourceWhite
endif
if ps == 0
    $main = 1
endif
drawindexed = 100, 0, 0
if $main == 1
    ps-t9 = ResourceGlow
    drawindexed = 100, 0, 0
endif
[ResourceGlow]
[ResourceWhite]
";
    let game = [(7, 99), (8, 77), (9, 98)];
    let worn = bound(&[("ps-t7", "resourcewhite"), ("ps-t8", "resourceglow")]).remove(0);
    assert_eq!(seen_sheets(masked, &game).first(), Some(&worn));
    let found = run(&[masked]).remove(0);
    assert!(!found.at("TextureOverrideComponent0", line_of(masked, "ps-t9 = ResourceGlow")).is_never());
    for other in ["if ps == 1001
    ps-t8 = ResourceWhite
endif", "if ps == 1001
    ps-t8 = null
endif", "if ps == 1001
    drawindexed = 5, 30, 0
endif", "if ps == 0
    ps-t7 = null
endif"] {
        let apart = masked.replacen("drawindexed = 100, 0, 0
if $main", &format!("{other}
drawindexed = 100, 0, 0
if $main"), 1);
        assert_eq!(seen_sheets(&apart, &game).first(), Some(&worn), "{other}");
        assert!(run(&[&apart]).remove(0).at("TextureOverrideComponent0", line_of(&apart, "ps-t9 = ResourceGlow")).is_never(), "{other}");
    }
}

#[test]
fn a_draw_only_one_filter_reaches_counts_for_none() {
    let outline = FILTERED.replace("drawindexed = 20, 10, 0\n", "drawindexed = 20, 10, 0\nif ps == 1000\n    ps-t0 = ResourceDiffuse\n    ps-t1 = ResourceBase\n    ps-t2 = ResourceNormal\n    drawindexed = 5, 30, 0\nendif\n");
    let worn = sheets(&outline, "TextureOverrideComponent0", "drawindexed = 20, 10, 0");
    assert_eq!(worn, bound(&[("ps-t0", "resourcenormal"), ("ps-t3", "resourcediffuse")]));
}

#[test]
fn values_that_draw_alike_but_run_differently_leave_the_filter_unknown() {
    let source = "[Constants]\nglobal $edge = 0\n[ShaderOverrideBackface]\nhash = 3df800c350681ec9\nfilter_index = 1000\n[TextureOverrideComponent0]\nhash = 12345678\nmatch_first_index = 0\nmatch_index_count = 100\nif ps == 1000\n    $edge = 1\nendif\ndrawindexed = 20, 10, 0\n[TextureOverrideRim]\nhash = 87654321\nif $edge == 1\n    drawindexed = 5, 0, 0\nendif\n";
    let found = run(&[source]).remove(0);
    assert!(found.at("TextureOverrideComponent0", line_of(source, "$edge = 1")).is_always());
    let kept = r"$\loader\edge = 1";
    let source = &source.replace("$edge = 1", kept);
    assert!(run(&[source]).remove(0).at("TextureOverrideComponent0", line_of(source, kept)).is_always());
}

#[test]
fn values_of_the_mod_s_own_that_bind_alike_but_run_differently_leave_the_filter_unknown() {
    let source = "[Constants]\nglobal $edge = 0\n[ShaderOverrideBackface]\nhash = 3df800c350681ec9\nfilter_index = 1000\n[ShaderOverrideOutline]\nhash = 28102185eb4bab31\nfilter_index = 1001\n[TextureOverrideComponent0]\nhash = 12345678\nmatch_first_index = 0\nmatch_index_count = 100\nif ps == 1000\n    ps-t0 = ResourceDiffuse\n    $edge = 1\nelse if ps == 1001\n    ps-t0 = ResourceDiffuse\nendif\ndrawindexed = 20, 10, 0\n[TextureOverrideRim]\nhash = 87654321\nif $edge == 1\n    drawindexed = 5, 0, 0\nendif\n[ResourceDiffuse]\n";
    let found = run(&[source]).remove(0);
    assert!(found.at("TextureOverrideComponent0", line_of(source, "$edge = 1")).is_always());
}

const FORMATS: &str = r"
[TextureOverrideFormatBC3]
match_priority = 100
match_format = BC3_UNORM
match_height = >63
filter_index = 17.7

[TextureOverrideFormatBGRA]
match_format = B8G8R8A8_UNORM
match_width = height
filter_index = 17.6

[TextureOverrideFormatBC7]
match_format = BC7_UNORM
match_mips = >1
filter_index = 17.3

[TextureOverrideComponent0]
hash = 12345678
match_first_index = 0
match_index_count = 100
if ps-t1 == 17.7
    ps-t2 = ResourceNormal
    ps-t3 = ResourceLight
    ps-t4 = ResourceDiffuse
else if ps-t6 == 17.6
    ps-t5 = ResourceRamp
else if ps-t0 == 17.3
    ps-t4 = ResourceDiffuse
endif
drawindexed = 100, 0, 0

[ResourceNormal]
[ResourceLight]
[ResourceDiffuse]
[ResourceRamp]
";

fn seen_runs(source: &str, formats: &[(u32, u32)]) -> Vec<(bool, Vec<(String, String)>)> {
    seen_runs_under(&LOADER, source, formats)
}

pub(crate) fn seen_runs_under(framework: &Framework, source: &str, formats: &[(u32, u32)]) -> Vec<(bool, Vec<(String, String)>)> {
    told_runs(framework, source, Seen::default().with(0, 100, formats.iter().copied()))
}

pub(crate) fn told_runs(framework: &Framework, source: &str, seen: Seen) -> Vec<(bool, Vec<(String, String)>)> {
    let program = Program::read(source).seeing(seen);
    let inputs = inputs(&kinds(framework, &[&program]), &Scene::at_rest(framework));
    let found = conditions(&program, &Scene::drawing(framework, &program), &inputs);
    let runs = runs_in(&found, source, "TextureOverrideComponent0", "drawindexed = 100, 0, 0");
    runs.into_iter().map(|(when, bound)| (when.is_always(), bound.into_iter().filter(|(slot, _)| slot.starts_with("ps-t")).collect())).collect()
}

pub(crate) fn seen_sheets(source: &str, formats: &[(u32, u32)]) -> Vec<Vec<(String, String)>> {
    seen_runs(source, formats).into_iter().map(|(_, bound)| bound).collect()
}

#[test]
fn a_format_filter_the_facts_leave_open_takes_the_way_that_binds_more_of_the_part_s_sheets() {
    let worn = seen_sheets(FORMATS, &[(0, 98), (1, 77), (6, 87)]);
    assert_eq!(worn, bound(&[("ps-t2", "resourcenormal"), ("ps-t3", "resourcelight"), ("ps-t4", "resourcediffuse")]));
}

#[test]
fn a_format_the_game_does_not_bind_rules_its_way_out_however_many_sheets_it_binds() {
    let worn = seen_sheets(FORMATS, &[(0, 98), (1, 98), (6, 61)]);
    assert_eq!(worn, bound(&[("ps-t4", "resourcediffuse")]));
}

#[test]
fn ways_tied_on_an_inner_filter_keep_the_outer_one_they_agree_on() {
    let nested = FORMATS.replace("    ps-t4 = ResourceDiffuse\nelse if ps-t6 == 17.6\n    ps-t5 = ResourceRamp\nelse if ps-t0 == 17.3\n    ps-t4 = ResourceDiffuse\nendif", "    if ps-t6 == 17.6\n        ps-t5 = ResourceRamp\n    else if ps-t0 == 17.3\n        ps-t4 = ResourceDiffuse\n    endif\nelse\n    ps-t2 = ResourceDiffuse\nendif");
    let outer = bound(&[("ps-t2", "resourcenormal"), ("ps-t3", "resourcelight")]).remove(0);
    let worn = seen_runs(&nested, &[(0, 98), (1, 77), (6, 87)]);
    assert!(worn.iter().all(|(always, bound)| *always && bound.starts_with(&outer)), "{worn:?}");
}

#[test]
fn a_register_a_part_and_the_list_it_runs_both_test_takes_one_value_in_a_run() {
    let split = "[TextureOverrideFormatBC3]\nmatch_format = BC3_UNORM\nmatch_height = >63\nfilter_index = 17.7\n\n[TextureOverrideComponent0]\nhash = 12345678\nmatch_first_index = 0\nmatch_index_count = 100\nif ps-t1 == 17.7\n    ps-t2 = ResourceNormal\n    ps-t4 = ResourceDiffuse\nendif\nrun = CommandListLight\ndrawindexed = 100, 0, 0\n\n[CommandListLight]\nif ps-t1 == 0\n    ps-t3 = ResourceLight\nendif\n\n[ResourceNormal]\n[ResourceLight]\n[ResourceDiffuse]\n";
    assert_eq!(seen_sheets(split, &[(1, 77)]), bound(&[("ps-t2", "resourcenormal"), ("ps-t4", "resourcediffuse")]));
}

#[test]
fn a_list_of_another_ini_a_part_runs_counts_toward_the_filter_its_part_takes() {
    let (piece, sheets) = (FILTERED.find("[CommandListPiece]").unwrap(), FILTERED.find("[ResourceBase]").unwrap());
    let mine = format!("{}{}", &FILTERED[..piece], &FILTERED[sheets..]).replace("run = CommandListPiece", r"run = CommandList\Theirs\Piece");
    let theirs = format!("namespace = Theirs\n{}", &FILTERED[piece..]);
    let programs = Program::read_beside(&[], &[("mine.ini", &mine), ("theirs.ini", &theirs)]);
    let inputs = inputs(&kinds(&LOADER, &programs.iter().collect::<Vec<_>>()), &Scene::at_rest(&LOADER));
    let found = xxmi_eval::load_set::read(&LOADER, &programs, &inputs, &Default::default()).found.remove(0);
    let worn: Vec<Vec<(String, String)>> = runs_in(&found, &mine, "TextureOverrideComponent0", "drawindexed = 10, 0, 0").into_iter().map(|(_, bound)| bound.into_iter().filter(|(slot, _)| slot.starts_with("ps-t")).collect()).collect();
    assert_eq!(worn, bound(&[("ps-t3", "resourcebase")]));
}

#[test]
fn an_ini_param_a_pass_s_keys_are_weighed_by_writes_the_key_it_is_past_the_nearest_lane_by() {
    let program = Program::read("[Present]
x102 = 1
x97 = 1
y89 = 1
");
    let param = |at: &str| program.index.slots.keys().find(|name| xxmi_program::parameter_of(name) == Some(at)).expect("a param").clone();
    let lanes = [98, 100].map(|param| (String::new(), xxmi_host::Weighs { first: param * 4, step: 4, within: false }));
    let laned = Scene::laned(&LOADER, &lanes);
    let writes = |scene: &Scene, at: &str| xxmi_host::Host::writes(scene, &param(at));
    assert_eq!([writes(&laned, "x102"), writes(&laned, "x97"), writes(&Scene::at_rest(&LOADER), "x102")], [Some(xxmi_framework_table::Writes::Lane(2)), None, None]);
    let packed = [(String::from("present"), xxmi_host::Weighs { first: 88 * 4, step: 1, within: true })];
    let packed = Scene::laned(&LOADER, &packed);
    let weighs = |section: &str| xxmi_host::Host::weighs(&packed, section, &param("y89"));
    assert_eq!((weighs("present"), weighs("customshaderother"), writes(&packed, "y89")), (Some(5), None, None));
}

const WRITTEN: &str = r"
[TextureOverrideComponent0]
hash = 12345678
match_first_index = 0
match_index_count = 6
run = CommandListBones
vs-cb4 = ResourceKept
drawindexed = 6, 0, 0

[CommandListBones]
ResourceScratch = copy ResourceSource
cs-u5 = ResourceScratch
run = CustomShaderBake
ResourceKept = copy ResourceScratch

[CustomShaderBake]
cs = B.hlsl
dispatch = 1, 1, 1

[ResourceSource]
[ResourceScratch]
[ResourceKept]
";

#[test]
fn a_copy_of_what_a_pass_wrote_keeps_the_name_it_had_and_says_which_run_wrote_it() {
    let found = run(&[WRITTEN]).remove(0);
    assert_eq!(runs(WRITTEN, "TextureOverrideComponent0", "drawindexed = 6, 0, 0").into_iter().flat_map(|(_, bound)| bound).filter(|(slot, _)| slot == "vs-cb4").map(|(_, held)| held).collect::<Vec<_>>(), ["resourcesource"]);
    let draws = found.runs(found.entry("TextureOverrideComponent0"), line_of(WRITTEN, "drawindexed = 6, 0, 0"));
    let slot = found.slot("vs-cb4").expect("the palette's register");
    let by: Vec<usize> = draws.iter().flat_map(|draw| draw.wrote.iter().filter(|(at, _)| *at == slot).map(|(_, by)| *by)).collect();
    let [by] = by[..] else { panic!("{by:?}") };
    assert_eq!((found.wrote_at(by, "cs-u5"), found.copies_of(by).collect::<Vec<_>>()), (Some("resourcescratch"), vec!["resourcekept"]));
    assert_eq!(found.wrote_over(by), [], "a pass is said to write at its dispatch and as its run returns, and lies over no write of its own");
    let unwritten = WRITTEN.replace("cs-u5 = ResourceScratch\n", "");
    let found = run(&[&unwritten]).remove(0);
    let draws = found.runs(found.entry("TextureOverrideComponent0"), line_of(&unwritten, "drawindexed = 6, 0, 0"));
    assert!(draws.iter().all(|draw| draw.wrote.is_empty()));
    let nothing = WRITTEN.replace("ResourceScratch = copy ResourceSource\n", "ResourceScratch = null\n");
    assert_eq!(runs(&nothing, "TextureOverrideComponent0", "drawindexed = 6, 0, 0").into_iter().flat_map(|(_, bound)| bound).filter(|(slot, _)| slot == "vs-cb4").map(|(_, held)| held).collect::<Vec<_>>(), ["null"]);
    let inside = WRITTEN.replace("ResourceKept = copy ResourceScratch

", "
").replace("dispatch = 1, 1, 1
", "dispatch = 1, 1, 1
ResourceKept = copy ResourceScratch
");
    let found = run(&[&inside]).remove(0);
    let draws = found.runs(found.entry("TextureOverrideComponent0"), line_of(&inside, "drawindexed = 6, 0, 0"));
    let by: Vec<Option<&str>> = draws.iter().flat_map(|draw| draw.wrote.iter().filter(|(at, _)| *at == slot).map(|(_, by)| found.pass_run_by(*by))).collect();
    assert_eq!(by, [Some("customshaderbake")]);
}

const REMAPPED: &str = r"
[TextureOverrideComponent0]
hash = 12345678
match_first_index = 0
match_index_count = 6
vs-cb4 = ref ResourceKept
drawindexed = 6, 0, 0

[Present]
cs-t37 = ResourceTable
cs-t38 = ResourceMerged
cs-u5 = ResourcePalette
run = CustomShader\loader\SkeletonRemapper
ResourceKept = copy ResourcePalette

[ResourceTable]
[ResourceMerged]
[ResourcePalette]
[ResourceKept]
";

#[test]
fn a_remap_run_is_the_run_a_draw_binding_a_copy_of_its_palette_says_wrote_it() {
    let found = run(&[REMAPPED]).remove(0);
    assert_eq!(found.forward().map(|at| at.palette), Some("cs-u5"));
    let draws = found.runs(found.entry("TextureOverrideComponent0"), line_of(REMAPPED, "drawindexed = 6, 0, 0"));
    let slot = found.slot("vs-cb4").expect("the palette's register");
    let by: Vec<usize> = draws.iter().flat_map(|draw| draw.wrote.iter().filter(|(at, _)| *at == slot).map(|(_, by)| *by)).collect();
    assert_eq!(found.remaps().iter().map(|remap| remap.run).collect::<Vec<_>>(), by);
    assert_eq!(by.len(), 1);
}

#[test]
fn a_pass_that_binds_its_slots_to_nothing_binds_none_of_the_part_s_sheets() {
    let ini = "[ShaderOverrideFace]\nhash = 28102185eb4bab31\nfilter_index = 1000\n\n[TextureOverrideComponent0]\nhash = 12345678\nmatch_first_index = 0\nmatch_index_count = 30\nif ps == 1000\n    ps-t0 = null\n    ps-t1 = null\nelse\n    ps-t2 = ResourceBase\nendif\ndrawindexed = 30, 0, 0\n\n[ResourceBase]\n";
    assert_eq!(sheets(ini, "TextureOverrideComponent0", "drawindexed = 30, 0, 0"), bound(&[("ps-t2", "resourcebase")]));
}

#[test]
fn a_pass_two_parts_run_wrote_over_what_the_last_of_them_held_though_the_first_alone_changes_in_the_frame_after() {
    let source = r"
[Constants]
global $n = 0
[TextureOverrideA]
hash = 12345678
match_first_index = 0
match_index_count = 6
ResourceScratch = copy ResourceSource
run = CommandListBake
$n = 1
drawindexed = 6, 0, 0
[TextureOverrideB]
hash = 12345678
match_first_index = 6
match_index_count = 6
ResourceScratch = copy ResourceSource
cs-u5 = ResourceScratch
run = CustomShaderFirst
run = CommandListBake
vs-cb4 = ResourceKept
drawindexed = 6, 6, 0
[CommandListBake]
cs-u5 = ResourceScratch
run = CustomShaderBake
ResourceKept = copy ResourceScratch
[CustomShaderFirst]
cs = F.hlsl
dispatch = 1, 1, 1
[CustomShaderBake]
cs = B.hlsl
dispatch = 1, 1, 1
[ResourceSource]
[ResourceScratch]
[ResourceKept]
";
    let found = run(&[source]).remove(0);
    let slot = found.slot("vs-cb4").expect("the palette's register");
    let draws = found.runs(found.entry("TextureOverrideB"), line_of(source, "drawindexed = 6, 6, 0"));
    let by = draws[0].wrote.iter().find(|(at, _)| *at == slot).expect("what wrote it").1;
    let over: Vec<_> = found.wrote_over(by).into_iter().map(|(resource, by, _)| (resource, found.pass_run_by(by))).collect();
    assert_eq!(over, [("resourcescratch", Some("customshaderfirst"))]);
}
