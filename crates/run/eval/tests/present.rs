// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::fixture::LOADER;
use xxmi_eval::Conditions;
use xxmi_program::Program;
use xxmi_host::Scene;
use xxmi_kinds::{inputs, kinds};

use crate::conditions::line_of;
use crate::runs::said;

const LOADER_INI: &str = "namespace = Loader\n[Constants]\nglobal $vg_offset = 0\nglobal $vg_count = 0\n[CustomShaderSkeletonMerger]\ncs = Merge.hlsl\ndispatch = 1, 1, 1\n";

const FOOT: &str = r"namespace = Mine
[Constants]
global $i = 0
global persist $foot = 0

[KeyFoot]
key = VK_F1
type = cycle
$foot = 0,1,2

[Present]
PoolSkeleton[$PoolInstanceID[0]] = copy PoolSkeletonRW[$PoolInstanceID[0]]
PoolExtra[$PoolInstanceID[0]] = copy PoolExtraRW[$PoolInstanceID[0]]
if $foot > 0
    run = CommandListBare
endif

[CommandListBare]
cs-t9 = ref PoolSkeletonRW[$PoolInstanceID[0]]
cs-u5 = ResourcePivotRW
if $foot == 2
    run = CustomShaderPivot
else
    run = CustomShaderWorn
endif
cs-u5 = null
PoolPivot[$PoolInstanceID[0]] = copy ResourcePivotRW
cs-t9 = ref PoolExtraRW[$PoolInstanceID[0]]
cs-u5 = ResourcePivotRW
if $foot == 2
    run = CustomShaderPivot
else
    run = CustomShaderWorn
endif
cs-u5 = null
PoolPivotExtra[$PoolInstanceID[0]] = copy ResourcePivotRW

[TextureOverrideBones]
hash = f02baf77
filter_index = 3381.7777

[TextureOverrideComponent0]
hash = aa
match_first_index = 0
$i = @vs-cb2
$PoolInstanceID[#PoolSkeletonRW[$i]] = $i
local $bare = $i
$\Loader\vg_offset = 0
$\Loader\vg_count = 9
cs-cb8 = ref vs-cb4
cs-u6 = PoolSkeletonRW[$i]
run = CustomShader\Loader\SkeletonMerger
cs-cb8 = ref vs-cb3
cs-u6 = PoolExtraRW[$i]
run = CustomShader\Loader\SkeletonMerger
if vs-cb4 == 3381.7777
    vs-cb4 = ref PoolSkeleton[$i]
    vs-cb3 = ref PoolExtra[$i]
    if $foot == 2
        vs-cb4 = ref PoolPivot[$bare]
        vs-cb3 = ref PoolPivotExtra[$bare]
    endif
endif
drawindexed = 3, 0, 0

[TextureOverrideComponent1]
hash = aa
match_first_index = 100
drawindexed = 6, 0, 0

[CustomShaderPivot]
cs = Pivot.hlsl
dispatch = 1, 1, 1

[CustomShaderWorn]
cs = Worn.hlsl
dispatch = 1, 1, 1

[ResourcePivotRW]
type = RWBuffer
format = R32G32B32A32_FLOAT
array = 3072

[PoolInstanceID]
pool_size = 3

[PoolSkeleton]
pool_size = 3

[PoolExtra]
pool_size = 3

[PoolPivot]
pool_size = 3

[PoolPivotExtra]
pool_size = 3

[PoolSkeletonRW]
pool_size = 3

[PoolExtraRW]
pool_size = 3
";

fn found(mine: &str) -> Conditions {
    let programs = Program::read_beside(&[], &[("mine.ini", mine), ("loader.ini", LOADER_INI)]);
    let inputs = inputs(&kinds(&LOADER, &programs.iter().collect::<Vec<_>>()), &Scene::at_rest(&LOADER));
    xxmi_eval::load_set::read(&LOADER, &programs, &inputs, &Default::default()).found.remove(0)
}

type Named = Vec<(String, String)>;

fn drawn(mine: &str) -> Vec<(String, Named, Vec<usize>)> {
    let found = found(mine);
    let bindings = Program::read(mine).index.bindings.clone();
    let mut out: Vec<_> = found
        .runs(found.entry("TextureOverrideComponent0"), line_of(mine, "drawindexed = 3, 0, 0"))
        .into_iter()
        .map(|run| {
            let bound = run.bound.iter().map(|(slot, held)| (bindings[*slot as usize].clone(), said(held))).collect();
            (format!("{:?}", found.condition(&run.when)), bound, run.wrote.iter().map(|(_, by)| *by).collect())
        })
        .collect();
    out.sort();
    out
}

#[test]
fn a_constant_buffer_bound_from_a_pool_a_resource_is_copied_into_holds_the_copy_and_the_run_that_wrote_it() {
    let found = found(FOOT);
    let pivots: Vec<usize> = found.computes(found.entry("present")).iter().filter(|c| c.pass == "customshaderpivot").map(|c| c.run).collect();
    let drawn = drawn(FOOT);
    let bare = drawn.iter().find(|(_, bound, _)| bound.iter().all(|(_, held)| held == "resourcepivotrw")).expect("a way binding the pivot's copy");
    assert_eq!(bare.2, pivots);
    assert!(drawn.iter().any(|(_, bound, _)| bound.contains(&(String::from("vs-cb3"), String::from("merged before")))));
}

#[test]
fn a_compute_view_bound_from_the_mergers_pool_reads_its_skeleton_this_frame_or_the_frame_before() {
    let found = found(FOOT);
    let read: Vec<(String, Vec<String>)> = found
        .computes(found.entry("present"))
        .iter()
        .map(|c| (c.pass.to_string(), c.others.iter().flatten().map(|(_, held)| said(held)).collect()))
        .collect();
    assert_eq!(read.iter().filter(|(pass, _)| pass == "customshaderpivot").flat_map(|(_, held)| held.clone()).collect::<Vec<_>>(), ["merged", "merged before"]);
}

fn read_by(mine: &str) -> Vec<(String, Vec<String>, Named)> {
    let found = found(mine);
    let draws = [(found.entry("TextureOverrideComponent0"), line_of(mine, "drawindexed = 3, 0, 0"))];
    let named = |bound: &[(&str, &str)]| bound.iter().map(|(at, held)| (at.to_string(), held.to_string())).collect();
    found.computes_read(&draws).iter().map(|c| (c.pass.to_string(), c.ways.iter().map(|(when, _)| format!("{:?}", found.condition(when))).collect(), named(&c.bound))).collect()
}

#[test]
fn a_pass_present_runs_is_read_where_a_draw_binds_as_a_constant_buffer_or_no_framework_s_copy_as_a_vertex_buffer_what_it_wrote_and_only_on_those_ways() {
    let foot = format!("{:?}", xxmi_logic::Condition::term("\\mine\\foot", xxmi_logic::Compare::Eq, 2));
    let pivot = vec![(String::from("cs-u5"), String::from("resourcepivotrw"))];
    let run = (String::from("customshaderpivot"), vec![foot], pivot.clone());
    assert_eq!(read_by(FOOT), [run.clone(), run]);
    assert!(read_by(&FOOT.replace("vs-cb4 = ref PoolPivot[$bare]\n", "vs-t5 = ref ResourcePivotRW\n").replace("vs-cb3 = ref PoolPivotExtra[$bare]\n", "")).is_empty());
    let blended = FOOT.replace("vs-cb4 = ref PoolPivot[$bare]\n", "vb0 = ref ResourcePivotRW\n").replace("vs-cb3 = ref PoolPivotExtra[$bare]\n", "");
    let worn = read_by(&blended);
    assert!(!worn.is_empty() && worn.iter().all(|(pass, _, bound)| pass == "customshaderpivot" && *bound == pivot), "{worn:?}");
    assert!(read_by(&blended.replace("CustomShaderPivot", "CustomShaderBlendRemapper").replace("cs-u5", "cs-u4")).is_empty());
    let shared = FOOT.replacen("cs-u5 = ResourcePivotRW\nif $foot == 2\n    run = CustomShaderPivot\nelse\n    run = CustomShaderWorn\nendif\n", "if $foot == 2\n    cs-u5 = ResourcePivotRW\nelse\n    cs-u5 = ResourceOtherRW\nendif\nrun = CustomShaderPivot\n", 1) + "\n[ResourceOtherRW]\ntype = RWBuffer\nformat = R32G32B32A32_FLOAT\narray = 3072\n";
    assert!(read_by(&shared).iter().all(|(_, _, bound)| *bound == pivot), "{:?}", read_by(&shared));
}

const BLENDED: &str = r"namespace = Mine
[Constants]
global persist $skin = 0
global $update = 1
global $ready = 0
global $last = -1

[KeySkin]
key = VK_F1
type = cycle
$skin = 0,1

[Present]
if $skin != $last
    $update = 1
endif
if $update
    run = CommandListBlend
    $update = 0
endif

[CommandListBlend]
cs-t0 = ResourceBody
cs-u0 = ResourceBlended
run = CustomShaderBlend
$ready = 1
$last = $skin

[CustomShaderBlend]
cs = Blend.hlsl
dispatch = 8, 8, 1

[ResourceBody]
filename = Body.dds

[ResourceBlended]
type = Texture2D
format = R8G8B8A8_UNORM
width = 64
height = 64
mode = uav

[TextureOverrideComponent0]
hash = aa
match_first_index = 0
ps-t3 = ResourceBody
if $skin == 1 && $ready
    ps-t3 = ResourceBlended
endif
drawindexed = 3, 0, 0
";

#[test]
fn a_pass_present_runs_once_is_read_where_a_draw_binds_what_it_wrote_at_a_pixel_texture_and_only_on_those_ways() {
    let skin = format!("{:?}", xxmi_logic::Condition::term("\\mine\\skin", xxmi_logic::Compare::Eq, 1));
    let bound = vec![(String::from("cs-t0"), String::from("resourcebody")), (String::from("cs-u0"), String::from("resourceblended"))];
    assert_eq!(read_by(BLENDED), [(String::from("customshaderblend"), vec![skin], bound)]);
    assert!(read_by(&BLENDED.replace("ps-t3 = ResourceBlended", "vs-t3 = ResourceBlended")).is_empty());
}

#[test]
fn what_another_ini_s_present_copies_from_a_register_is_the_game_s_and_no_section_s_of_the_frame_before() {
    let mine = "namespace = Mine\n[TextureOverrideA]\nhash = 11111111\nmatch_first_index = 0\nmatch_index_count = 3\nps-t1 = Resource\\Theirs\\Copy\nrun = CommandList\\Theirs\\Nop\ndrawindexed = 3, 0, 0\n[TextureOverrideB]\nhash = 11111111\nmatch_first_index = 3\nmatch_index_count = 3\nps-t0 = ResourceA\ndrawindexed = 6, 0, 0\n[ResourceA]\n";
    let theirs = "namespace = Theirs\n[Constants]\nglobal $z = 0\n[Present]\nResourceCopy = ref ps-t0\n[CommandListNop]\n$z = 1\n[ResourceCopy]\n";
    let found = crate::tried::beside(mine, theirs);
    let ways: Vec<_> = crate::runs::runs_in(&found[0], mine, "TextureOverrideA", "drawindexed = 3, 0, 0").into_iter().map(|(_, bound)| bound).collect();
    assert_eq!(ways, crate::pass::bound(&[("ps-t1", "game ps-t0")]));
}
