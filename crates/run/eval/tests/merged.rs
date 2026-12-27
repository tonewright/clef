// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::fixture::LOADER;
use xxmi_eval::{Binding, Conditions};
use xxmi_program::Program;
use xxmi_host::Scene;
use xxmi_kinds::{inputs, kinds};

use crate::conditions::line_of;
use crate::runs::said;

const LOADER_INI: &str = "namespace = Loader\n[Constants]\nglobal $vg_offset = 0\nglobal $vg_count = 0\n[CustomShaderSkeletonMerger]\ncs = Merge.hlsl\ndispatch = 1, 1, 1\n";

const MOTION: &str = r"namespace = Mine
[Constants]
global $i = 0

[Present]
PoolSkeleton[$i] = copy PoolSkeletonRW[$i]
PoolExtra[$i] = copy PoolExtraRW[$i]
PoolOther[$i] = copy PoolOtherRW[$i]

[TextureOverrideBones]
hash = f02baf77
filter_index = 3381.7777

[TextureOverrideComponent0]
hash = aa
match_first_index = 0
$\Loader\vg_offset = 0
$\Loader\vg_count = 9
cs-cb8 = ref vs-cb4
cs-u6 = PoolSkeletonRW[$i]
run = CustomShader\Loader\SkeletonMerger
cs-cb8 = ref vs-cb3
cs-u6 = PoolExtraRW[$i]
run = CustomShader\Loader\SkeletonMerger
vs-cb4 = ref PoolSkeleton[$i]
vs-cb3 = ref PoolExtra[$i]
vs-cb5 = ref PoolOther[$i]
cs-cb7 = ref vs-cb4
cs-cb9 = ref vs-cb3
run = CustomShaderMotion
if vs-cb4 == 3381.7777
    drawindexed = 3, 0, 0
else
    drawindexed = 6, 0, 0
endif

[CustomShaderMotion]
cs = Motion.hlsl
dispatch = 1, 1, 1

[PoolSkeleton]
pool_size = 3

[PoolExtra]
pool_size = 3

[PoolOther]
pool_size = 3

[PoolSkeletonRW]
pool_size = 3

[PoolExtraRW]
pool_size = 3

[PoolOtherRW]
pool_size = 3
";

fn instanced() -> String {
    MOTION.replace("match_first_index = 0\n", "match_first_index = 0\n$i = @vs-cb2\n")
}

const MERGES: &str = "run = CustomShader\\Loader\\SkeletonMerger\n";

fn filled(mine: &str) -> String {
    let through = |mine: String, pool: &str, resource: &str| mine.replace(&format!("cs-u6 = {pool}[$i]\n{MERGES}"), &format!("cs-u6 = {resource}\n{MERGES}{pool}[$i] = ref {resource}\n"));
    through(through(mine.to_string(), "PoolSkeletonRW", "ResourceOne"), "PoolExtraRW", "ResourceTwo") + "\n[ResourceOne]\n[ResourceTwo]\n"
}

fn found(mine: &str) -> Conditions {
    let programs = Program::read_beside(&[], &[("mine.ini", mine), ("loader.ini", LOADER_INI)]);
    let inputs = inputs(&kinds(&LOADER, &programs.iter().collect::<Vec<_>>()), &Scene::at_rest(&LOADER));
    xxmi_eval::load_set::read(&LOADER, &programs, &inputs, &Default::default()).found.remove(0)
}

fn drawn(mine: &str) -> Vec<Vec<(String, String)>> {
    let found = found(mine);
    let bindings = Program::read(mine).index.bindings.clone();
    let runs = found.runs(found.entry("TextureOverrideComponent0"), line_of(mine, "drawindexed = 3, 0, 0"));
    runs.iter().map(|run| run.bound.iter().map(|(slot, held)| (bindings[*slot as usize].clone(), said(held))).collect()).collect()
}

#[test]
fn a_constant_buffer_bound_from_a_pool_the_merger_writes_or_fills_or_a_copy_of_one_holds_its_skeleton_current_or_the_frame_before_s() {
    for mine in [MOTION.to_string(), instanced(), filled(MOTION), filled(&instanced())] {
        let found = found(&mine);
        let [motion] = &found.computes(found.entry("TextureOverrideComponent0"))[..] else { panic!() };
        let held = |at: &str| match motion.others.iter().flatten().find(|(had, _)| *had == at) {
            Some((_, Binding::Merged { before })) => Some(*before),
            _ => None,
        };
        assert_eq!((held("cs-cb7"), held("cs-cb9")), (Some(false), Some(true)), "{mine}");
    }
}

#[test]
fn a_constant_buffer_bound_from_a_pool_filled_by_another_pass_s_output_holds_the_game_s() {
    for mine in [filled(MOTION), filled(&instanced())] {
        let mine = mine.replace(&format!("cs-cb8 = ref vs-cb3\ncs-u6 = ResourceTwo\n{MERGES}"), "cs-cb8 = null\ncs-u6 = ResourceTwo\nrun = CustomShaderMotion\n");
        let [way] = &drawn(&mine)[..] else { panic!("{:?}", drawn(&mine)) };
        let held = |at: &str| way.iter().find(|(had, _)| had == at).map(|(_, held)| held.as_str());
        assert_eq!((held("vs-cb4"), held("vs-cb3")), (Some("merged"), Some("game")), "{way:?}");
    }
}

#[test]
fn a_constant_buffer_bound_from_a_pool_the_merger_never_writes_keeps_what_it_held() {
    let [way] = &drawn(MOTION)[..] else { panic!("{:?}", drawn(MOTION)) };
    assert!(!way.iter().any(|(at, _)| at == "vs-cb5"), "{way:?}");
    assert!(way.contains(&(String::from("vs-cb4"), String::from("merged"))), "{way:?}");
}

#[test]
fn the_mark_test_of_a_register_holding_the_merged_skeleton_reads_as_before_the_bind() {
    let unmarked = |mine: &str| found(mine).at("TextureOverrideComponent0", line_of(mine, "drawindexed = 6, 0, 0")).is_never();
    let unbound = |mine: String| mine.replace("vs-cb4 = ref PoolSkeleton[$i]\n", "");
    assert_eq!([MOTION.to_string(), unbound(MOTION.to_string()), instanced(), unbound(instanced()), filled(MOTION), filled(&instanced())].map(|mine| unmarked(&mine)), [true; 6]);
}

#[test]
fn a_resource_written_as_a_pool_slot_her_instance_indexes_binds_as_the_pool_and_any_other_as_written() {
    let found = found(&instanced());
    assert_eq!([found.bound_as("poolskeleton[$i]"), found.bound_as("vs-cb4")], ["poolskeleton", "vs-cb4"]);
}
