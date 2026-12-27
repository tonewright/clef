// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The skeletons of its own a mod merges each part's bones into, and which of them is the mesh's.

use std::collections::BTreeMap;

use xxmi_eval::{Conditions, Merged};
use xxmi_host::Host;

use super::component::{ComponentInfo, Merge};
use super::{DrawCall, Gather};

type Read<'a> = (&'a BTreeMap<String, u32>, &'a dyn Host, &'a [DrawCall], &'a [Gather]);

pub(super) fn merges(conditions: &Conditions, host: &dyn Host, name: &str) -> bool {
    let Some(writes) = host.framework().merger.as_ref().and_then(|merger| conditions.slot(merger.writes)) else { return false };
    conditions.merges(conditions.entry(name)).iter().any(|run| xxmi_eval::whole(run.count).is_some_and(|n| n > 0) && run.skeleton(writes).is_some())
}

pub(super) fn merged(conditions: &Conditions, (parts, host, calls, gathers): Read<'_>, mut components: Vec<ComponentInfo>) -> (Vec<ComponentInfo>, Option<String>) {
    let Some(writes) = host.framework().merger.as_ref().and_then(|merger| conditions.slot(merger.writes)) else { return (components, None) };
    let runs: Vec<(u32, Merged<'_>)> = parts.iter().flat_map(|(name, &id)| conditions.merges(conditions.entry(name)).into_iter().map(move |run| (id, run))).collect();
    for (id, run) in &runs {
        let Some(c) = components.iter_mut().find(|c| c.id == *id) else { continue };
        let Some(skeleton) = run.skeleton(writes) else { continue };
        let (Some(offset), Some(count)) = (xxmi_eval::whole(run.offset), xxmi_eval::whole(run.count)) else {
            if !c.unranged.iter().any(|s| s == skeleton) {
                c.unranged.push(skeleton.to_string());
            }
            continue;
        };
        let one = Merge { skeleton: skeleton.to_string(), offset, count };
        if !c.merges.contains(&one) {
            c.merges.push(one);
        }
    }
    let Some(mesh) = skeleton_of(&components, conditions, calls, gathers) else { return (components, None) };
    for c in components.iter_mut().filter(|c| !c.merges.is_empty()) {
        (c.vg_offset, c.vg_count) = c.merges.iter().find(|m| m.skeleton == mesh).map_or((None, None), |m| (Some(m.offset), Some(m.count)));
    }
    (components, Some(mesh))
}

pub(super) fn before(conditions: &Conditions, (parts, host): (&BTreeMap<String, u32>, &dyn Host), components: &[ComponentInfo], current: &str) -> Option<String> {
    let merger = host.framework().merger.as_ref()?;
    let read = conditions.skeletons(merger, parts.keys().map(|name| conditions.entry(name)));
    let ranges = |c: &ComponentInfo, skeleton: &str| c.merges.iter().filter(|m| m.skeleton == skeleton).map(|m| (m.offset, m.count)).collect::<Vec<_>>();
    let alike = |skeleton: &&str| components.iter().all(|c| ranges(c, skeleton) == ranges(c, current));
    let mut found = read.into_iter().filter(|(_, before)| *before).map(|(skeleton, _)| skeleton).filter(alike);
    let one = found.next()?;
    found.next().is_none().then(|| one.to_string())
}

fn skeleton_of(components: &[ComponentInfo], conditions: &Conditions, calls: &[DrawCall], gathers: &[Gather]) -> Option<String> {
    let mut counted: Vec<(&str, usize)> = Vec::new();
    for c in components {
        let mut mine: Vec<&str> = Vec::new();
        for m in c.merges.iter().filter(|m| m.count != 0) {
            if mine.contains(&m.skeleton.as_str()) {
                continue;
            }
            mine.push(&m.skeleton);
            match counted.iter_mut().find(|(had, _)| *had == m.skeleton) {
                Some((_, n)) => *n += 1,
                None => counted.push((&m.skeleton, 1)),
            }
        }
    }
    let through = |read: &str, skeleton: &str| gathers.iter().any(|g| g.name == read && g.skeleton == skeleton);
    let unnamed = calls.iter().any(|call| call.skeleton == super::Skeleton::Unknown);
    let read = |skeleton: &str| unnamed && conditions.pools(skeleton) || calls.iter().filter_map(|call| call.skeleton.as_deref()).any(|read| read == skeleton || through(read, skeleton));
    let most = counted.iter().map(|&(s, n)| (read(s), n)).max()?;
    counted.iter().find(|&&(s, n)| (read(s), n) == most).map(|(s, _)| s.to_string())
}

#[cfg(test)]
mod tests {
    const SPLIT: &str = r"[TextureOverrideComponent0]
hash = 0a0b0c0d
match_first_index = 0
match_index_count = 6
$\WWMIv1\vg_offset = 0
$\WWMIv1\vg_count = 4
run = CommandListMergeSkeleton
$\WWMIv1\vg_offset = 0
$\WWMIv1\vg_count = 0
run = CommandListMergeSkeleton.Split
run = CommandListOverrideSharedResources
drawindexed = 6, 0, 0

[TextureOverrideComponent1]
hash = 0a0b0c0d
match_first_index = 6
match_index_count = 3
$\WWMIv1\vg_offset = 4
$\WWMIv1\vg_count = 5
run = CommandListMergeSkeleton
$\WWMIv1\vg_offset = 2
run = CommandListMergeSkeleton.Split
run = CommandListOverrideSharedResources.Split
drawindexed = 3, 0, 0

[CommandListMergeSkeleton]
cs-cb8 = ref vs-cb4
cs-u6 = ResourceMergedSkeletonRW
run = CustomShader\WWMIv1\SkeletonMerger
cs-cb8 = ref vs-cb3
cs-u6 = ResourceExtraMergedSkeletonRW
run = CustomShader\WWMIv1\SkeletonMerger

[CommandListMergeSkeleton.Split]
cs-cb8 = ref vs-cb4
cs-u6 = ResourceMergedSkeletonRWSplit
run = CustomShader\WWMIv1\SkeletonMerger

[CommandListOverrideSharedResources]
ib = ResourceIndexBuffer
vb0 = ResourcePositionBuffer
if vs-cb4 == 3381.7777
    vs-cb4 = ResourceMergedSkeleton
endif

[CommandListOverrideSharedResources.Split]
ib = ResourceIndexBuffer.Split
vb0 = ResourcePositionBuffer.Split
if vs-cb4 == 3381.7777
    vs-cb4 = ResourceMergedSkeletonSplit
endif

[Present]
ResourceMergedSkeleton = copy ResourceMergedSkeletonRW
ResourceMergedSkeletonSplit = copy ResourceMergedSkeletonRWSplit

[ResourceMergedSkeleton]
[ResourceMergedSkeletonRW]
type = RWBuffer
format = R32G32B32A32_FLOAT
array = 768
[ResourceExtraMergedSkeletonRW]
type = RWBuffer
format = R32G32B32A32_FLOAT
array = 768
[ResourceMergedSkeletonSplit]
[ResourceMergedSkeletonRWSplit]
type = RWBuffer
format = R32G32B32A32_FLOAT
array = 768
[ResourceIndexBuffer]
type = Buffer
format = DXGI_FORMAT_R32_UINT
filename = Meshes/Index.buf
[ResourcePositionBuffer]
type = Buffer
stride = 12
filename = Meshes/Position.buf
[ResourceIndexBuffer.Split]
type = Buffer
format = DXGI_FORMAT_R32_UINT
filename = Meshes/Split/Index.buf
[ResourcePositionBuffer.Split]
type = Buffer
stride = 12
filename = Meshes/Split/Position.buf
";

    fn merge(skeleton: &str, offset: u32, count: u32) -> super::Merge {
        super::Merge { skeleton: skeleton.to_string(), offset, count }
    }

    #[test]
    fn a_part_merges_at_the_slots_its_section_set_last_into_each_skeleton_a_merger_run_writes_and_states_the_meshs() {
        let read = crate::fixture::draws(SPLIT);
        let merges: Vec<_> = read.components.iter().map(|c| c.merges.clone()).collect();
        let (main, extra, split) = ("resourcemergedskeletonrw", "resourceextramergedskeletonrw", "resourcemergedskeletonrwsplit");
        assert_eq!(merges, [
            vec![merge(main, 0, 4), merge(extra, 0, 4), merge(split, 0, 0)],
            vec![merge(main, 4, 5), merge(extra, 4, 5), merge(split, 2, 5)],
        ]);
        assert_eq!(read.skeleton.as_deref(), Some(main));
        assert_eq!(read.components.iter().map(|c| (c.vg_offset, c.vg_count)).collect::<Vec<_>>(), [(Some(0), Some(4)), (Some(4), Some(5))]);
    }

    #[test]
    fn the_skeleton_of_the_frame_before_is_the_one_merged_from_its_register_alone_over_the_mesh_s_ranges() {
        let before = |ini: &str| crate::fixture::draws(ini).skeleton_before;
        let extra = "cs-cb8 = ref vs-cb3\ncs-u6 = ResourceExtraMergedSkeletonRW\nrun = CustomShader\\WWMIv1\\SkeletonMerger\n";
        assert_eq!(before(SPLIT).as_deref(), Some("resourceextramergedskeletonrw"));
        assert_eq!(before(&SPLIT.replacen(extra, &format!("{extra}{}", extra.replace("Extra", "Other")), 1)), None);
        assert_eq!(before(&SPLIT.replacen(extra, &format!("{extra}{}", extra.replace("vs-cb3", "vs-cb4")), 1)), None);
        assert_eq!(before(&SPLIT.replacen(extra, &format!("{extra}$\\WWMIv1\\vg_offset = 9\nrun = CustomShader\\WWMIv1\\SkeletonMerger\n"), 1)), None);
    }

    #[test]
    fn a_draw_on_a_pool_the_merger_writes_or_fills_reads_its_palette_as_though_no_line_bound_it_at_the_slots_merged_there() {
        let direct = SPLIT.replace("cs-u6 = ResourceMergedSkeletonRW\n", "cs-u6 = PoolMergedSkeletonRW[$i]\n");
        let filled = SPLIT.replace(
            "cs-u6 = ResourceMergedSkeletonRW\nrun = CustomShader\\WWMIv1\\SkeletonMerger\n",
            "if #PoolMergedSkeletonRW[$i] == -1\nPoolMergedSkeletonRW[$i] = copy ResourceMergedSkeletonRW\nendif\nif #PoolMergedSkeletonRW[$i] == 0\ncs-u6 = ResourceMergedSkeletonRW0\nrun = CustomShader\\WWMIv1\\SkeletonMerger\nPoolMergedSkeletonRW[$i] = ref ResourceMergedSkeletonRW0\nendif\n",
        );
        for ini in [direct, filled] {
            let pooled = ini
                .replace("vs-cb4 = ResourceMergedSkeleton\n", "vs-cb4 = ref PoolMergedSkeleton[$i]\n")
                .replace("ResourceMergedSkeleton = copy ResourceMergedSkeletonRW\n", "PoolMergedSkeleton[$i] = copy PoolMergedSkeletonRW[$i]\n")
                + "[Constants]\nglobal $i = 0\n[PoolMergedSkeleton]\npool_size = 3\n[PoolMergedSkeletonRW]\npool_size = 3\n[ResourceMergedSkeletonRW0]\ntype = RWBuffer\nformat = R32G32B32A32_FLOAT\narray = 768\n";
            for ini in [pooled.clone(), pooled.replace("match_first_index", "$i = @vs-cb2\nmatch_first_index")] {
                let read = crate::fixture::draws(&ini);
                assert_eq!(read.calls.iter().map(|call| call.skeleton.clone()).collect::<Vec<_>>(), [super::super::Skeleton::Unknown, super::super::Skeleton::Mod(String::from("resourcemergedskeletonrwsplit"))], "{ini}");
                assert_eq!(read.components.iter().map(|c| (c.vg_offset, c.vg_count)).collect::<Vec<_>>(), [(Some(0), Some(4)), (Some(4), Some(5))], "{ini}");
            }
        }
    }

    #[test]
    fn a_merger_of_the_mods_own_under_any_name_is_known_by_the_registers_its_run_binds() {
        let own = SPLIT.replace(r"run = CustomShader\WWMIv1\SkeletonMerger", "run = CustomShaderBones") + "[CustomShaderBones]\ncs = Shaders/Merge.hlsl\ndispatch = 1, 1, 1\n";
        let read = crate::fixture::draws(&own);
        assert_eq!(read.skeleton.as_deref(), Some("resourcemergedskeletonrw"));
        assert_eq!(read.components.iter().map(|c| (c.vg_offset, c.vg_count)).collect::<Vec<_>>(), [(Some(0), Some(4)), (Some(4), Some(5))]);
    }

    #[test]
    fn a_pass_binding_the_mergers_registers_that_reads_a_skeleton_the_mod_merges_is_its_own_pass_whose_draws_are_built_and_merges_nothing() {
        let pose_after = |after: &str, reads: &str| {
            let ini = SPLIT.replacen(after, &format!("{after}run = CommandListPose\n"), 1).replacen("[Present]\n", "[Present]\nResourceCopy = copy ResourceMergedSkeletonRW\n", 1)
                + &format!("[CommandListPose]\ncs-cb8 = ref vs-cb4\n{reads}cs-u6 = ResourcePoseRW\nrun = CustomShaderPose\nResourcePose = copy ResourcePoseRW\nvs-cb4 = ref ResourcePose\n[CustomShaderPose]\ncs = Shaders/Pose.hlsl\ndispatch = 1, 1, 1\n[ResourceCopy]\n[ResourcePose]\n[ResourcePoseRW]\ntype = RWBuffer\nformat = R32G32B32A32_FLOAT\narray = 768\n");
            let read = crate::fixture::draws(&ini);
            (read.components[0].merges.iter().map(|m| m.skeleton.clone()).collect::<Vec<_>>(), read.remaps.built.clone(), read.components[0].computed.iter().map(|c| c.to_ascii_lowercase()).collect::<Vec<_>>())
        };
        let merged = ["resourcemergedskeletonrw", "resourceextramergedskeletonrw", "resourcemergedskeletonrwsplit"];
        for after in ["run = CommandListMergeSkeleton.Split\n", "run = CommandListOverrideSharedResources\n"] {
            assert_eq!(pose_after(after, "cs-t38 = ResourceCopy\n").0, merged);
            assert!(pose_after(after, "").0.contains(&String::from("resourceposerw")));
        }
        let (_, built, computed) = pose_after("run = CommandListOverrideSharedResources\n", "cs-t38 = ResourceCopy\n");
        assert_eq!((built, computed), (vec![String::from("resourceposerw")], vec![String::from("customshaderpose")]));
    }

    #[test]
    fn the_mesh_s_skeleton_is_the_one_a_gather_its_draws_read_gathers_from() {
        let gather = "[Present]\ncs-t37 = ResourceTable\n$\\WWMIv1\\blend_remap_id = 0\n$\\WWMIv1\\vg_count = 9\ncs-t38 = ResourceExtraMergedSkeletonRW\ncs-u5 = ResourceRemappedRW\nrun = CustomShader\\WWMIv1\\SkeletonRemapper\nResourceGathered = copy ResourceRemappedRW\n";
        let tables = "[ResourceTable]\ntype = Buffer\nformat = DXGI_FORMAT_R16_UINT\nfilename = Meshes/Forward.buf\n[ResourceRemappedRW]\ntype = RWBuffer\nformat = R32G32B32A32_FLOAT\narray = 768\n[ResourceGathered]\n";
        let ini = SPLIT.replace("vs-cb4 = ResourceMergedSkeleton\n", "vs-cb4 = ResourceGathered\n").replace("vs-cb4 = ResourceMergedSkeletonSplit\n", "vs-cb4 = ResourceGathered\n").replacen("[Present]\n", gather, 1) + tables;
        assert_eq!(crate::fixture::draws(&ini).skeleton.as_deref(), Some("resourceextramergedskeletonrw"));
    }

    #[test]
    fn a_section_skipping_the_games_draw_and_merging_its_bones_is_a_part_where_one_drawing_nothing_else_is_not() {
        let hidden = |merges: &str| {
            let ini = SPLIT.replacen("[TextureOverrideComponent1]", "[TextureOverrideHidden]", 1).replacen("run = CommandListOverrideSharedResources.Split\ndrawindexed = 3, 0, 0\n", "handling = skip\n", 1);
            let read = crate::fixture::draws(&ini.replacen("$\\WWMIv1\\vg_offset = 4\n$\\WWMIv1\\vg_count = 5\nrun = CommandListMergeSkeleton\n", merges, 1));
            read.components.iter().map(|c| (c.match_first_index, c.vg_offset, c.vg_count)).collect::<Vec<_>>()
        };
        assert_eq!(hidden("$\\WWMIv1\\vg_offset = 4\n$\\WWMIv1\\vg_count = 5\nrun = CommandListMergeSkeleton\n"), [(0, Some(0), Some(4)), (6, Some(4), Some(5))]);
        assert_eq!(hidden(""), [(0, Some(0), Some(4))]);
        let kept = SPLIT.replacen("[TextureOverrideComponent1]", "[TextureOverrideKept]", 1).replacen("run = CommandListOverrideSharedResources.Split\ndrawindexed = 3, 0, 0\n", "", 1);
        assert_eq!(crate::fixture::draws(&kept).components.len(), 1);
    }

    #[test]
    fn a_merge_is_read_on_each_way_the_parts_switches_take_to_it() {
        let branched = "if $x == 1\n    $\\WWMIv1\\vg_offset = 3\nelse\n    $\\WWMIv1\\vg_offset = 4\nendif\n";
        let read = crate::fixture::draws(&SPLIT.replacen("$\\WWMIv1\\vg_offset = 4\n", branched, 1));
        let mut main: Vec<_> = read.components[1].merges.iter().filter(|m| m.skeleton == "resourcemergedskeletonrw").cloned().collect();
        main.sort_by_key(|m| m.offset);
        assert_eq!(main, [merge("resourcemergedskeletonrw", 3, 5), merge("resourcemergedskeletonrw", 4, 5)]);
    }

    #[test]
    fn a_merge_on_a_way_its_own_section_set_no_range_on_has_none() {
        let (main, extra, split) = ("resourcemergedskeletonrw", "resourceextramergedskeletonrw", "resourcemergedskeletonrwsplit");
        let none = crate::fixture::draws(&SPLIT.replacen("$\\WWMIv1\\vg_offset = 4\n$\\WWMIv1\\vg_count = 5\n", "", 1).replacen("$\\WWMIv1\\vg_offset = 2\n", "", 1));
        assert_eq!((none.components[1].merges.clone(), none.components[1].unranged.clone()), (vec![], vec![main.to_string(), extra.to_string(), split.to_string()]));
        let one_arm = crate::fixture::draws(&SPLIT.replacen("$\\WWMIv1\\vg_offset = 4\n", "if $x == 1\n    $\\WWMIv1\\vg_offset = 3\nendif\n", 1));
        assert!(one_arm.components[1].merges.contains(&merge(main, 3, 5)) && one_arm.components[1].unranged.contains(&main.to_string()));
    }

    #[test]
    fn a_draw_reads_the_skeleton_the_copy_its_way_binds_where_the_merger_reads_was_made_from() {
        let read = crate::fixture::draws(SPLIT);
        let skeletons: Vec<_> = read.calls.iter().map(|c| (c.component, c.skeleton.as_deref())).collect();
        assert_eq!(skeletons, [(0, Some("resourcemergedskeletonrw")), (1, Some("resourcemergedskeletonrwsplit"))]);
    }

    #[test]
    fn a_draw_reads_the_skeleton_the_sections_run_before_it_on_its_draw_left_bound() {
        let read = |priority: i32| {
            let chained = "match_priority = -20\n$\\WWMIv1\\vg_offset = 0";
            let later = format!("[TextureOverrideComponent0.Body]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 6\nmatch_priority = {priority}\ndrawindexed = 3, 6, 0\n\n[CommandListMergeSkeleton]");
            let read = crate::fixture::draws(&SPLIT.replacen("$\\WWMIv1\\vg_offset = 0", chained, 1).replacen("[CommandListMergeSkeleton]", &later, 1));
            read.calls.iter().find(|c| c.first_index == 6).map(|c| c.skeleton.clone())
        };
        assert_eq!(read(-10), Some(super::super::Skeleton::Mod(String::from("resourcemergedskeletonrw"))));
        assert_eq!(read(-30), Some(super::super::Skeleton::Game));
    }

    const LOCAL: &str = r"
[TextureOverrideMarkBoneDataCB]
hash = f02baf77
filter_index = 3381.7777

[TextureOverrideComponent0]
hash = 0a0b0c0d
match_first_index = 0
match_index_count = 6
handling = skip
$\WWMIv1g_offset = 0
$\WWMIv1g_count = 4
run = CommandListMergeSkeleton
ResourceGameBones = ref vs-cb4
ib = ResourceIndexBuffer
if vs-cb4 == 3381.7777
    vs-cb4 = ResourceMergedSkeleton
    vb4 = ResourceLocalBlend
    vs-cb4 = ref ResourceGameBones
    drawindexed = 6, 0, 0
else
    drawindexed = 6, 0, 0
endif

[CommandListMergeSkeleton]
cs-cb8 = ref vs-cb4
cs-u6 = ResourceMergedSkeletonRW
run = CustomShader\WWMIv1\SkeletonMerger

[Present]
ResourceMergedSkeleton = copy ResourceMergedSkeletonRW

[ResourceGameBones]
[ResourceMergedSkeleton]
[ResourceMergedSkeletonRW]
type = RWBuffer
format = R32G32B32A32_FLOAT
array = 768
[ResourceIndexBuffer]
format = DXGI_FORMAT_R32_UINT
filename = Meshes/Index.buf
[ResourceLocalBlend]
stride = 8
filename = Local/Blend.buf
";

    #[test]
    fn a_draw_where_the_game_binds_its_marked_bones_reads_them_and_one_where_it_does_not_is_never_drawn() {
        let drawn = |ini: &str| {
            let read = crate::fixture::draws(ini);
            read.calls.iter().filter(|c| !c.condition.is_never()).map(|c| c.skeleton.clone()).collect::<Vec<_>>()
        };
        assert_eq!(drawn(LOCAL), [super::super::Skeleton::Game]);
        assert_eq!(drawn(&LOCAL.replace("f02baf77", "d14bed8b")).len(), 2);
        assert_eq!(drawn(&LOCAL.replace("ib = ResourceIndexBuffer\n", "ib = ResourceIndexBuffer\nvs-cb4 = ResourceMergedSkeleton\n")).len(), 2);
    }

    #[test]
    fn a_draw_reached_two_ways_reads_on_each_the_skeleton_it_binds_and_on_an_unknown_one_the_one_mod_s_another_binds() {
        let arms = "if vs-cb4 == 3381.7777\n    vs-cb4 = ResourceMergedSkeleton\n    vb4 = ResourceLocalBlend\n    vs-cb4 = ref ResourceGameBones\n    drawindexed = 6, 0, 0\nelse\n    drawindexed = 6, 0, 0\nendif";
        let read = |before: &str, arm: &str| {
            let switched = format!("ResourceOther = ref vs-cb3\n{before}if $x == 1\n    {arm}\nendif\ndrawindexed = 6, 0, 0");
            let ini = format!("[Constants]\nglobal $x = 0\n[KeyX]\nkey = 1\ntype = cycle\n$x = 0,1\n{}[ResourceOther]\n", LOCAL.replace(arms, &switched));
            let calls = crate::fixture::draws(&ini).calls;
            let at = |x: i32| calls.iter().filter(|c| c.condition.holds(&std::collections::BTreeMap::from([(String::from("x"), x)]))).map(|c| c.skeleton.clone()).collect::<Vec<_>>();
            (at(0), at(1))
        };
        use super::super::Skeleton;
        let merged = Skeleton::Mod(String::from("resourcemergedskeletonrw"));
        assert_eq!(read("", "vs-cb4 = ResourceMergedSkeleton"), (vec![Skeleton::Game], vec![merged.clone()]));
        assert_eq!(read("vs-cb4 = ResourceMergedSkeleton\n", "vs-cb4 = ref ResourceOther"), (vec![merged.clone()], vec![merged]));
        assert_eq!(read("", "vs-cb4 = ref ResourceOther"), (vec![Skeleton::Game], vec![Skeleton::Unknown]));
        assert_eq!(read("", "vs-cb4 = ref ResourceGameBones"), (vec![Skeleton::Game], vec![Skeleton::Game]));
    }

    #[test]
    fn a_draw_past_every_value_its_key_takes_reads_no_skeleton_and_one_past_a_value_another_key_writes_reads_the_game_s() {
        let arms = "if vs-cb4 == 3381.7777\n    vs-cb4 = ResourceMergedSkeleton\n    vb4 = ResourceLocalBlend\n    vs-cb4 = ref ResourceGameBones\n    drawindexed = 6, 0, 0\nelse\n    drawindexed = 6, 0, 0\nendif";
        let switched = "if $x == 0\n    vs-cb4 = ResourceMergedSkeleton\nelse if $x == 1\n    vs-cb4 = ResourceMergedSkeleton\nendif\ndrawindexed = 6, 0, 0";
        let read = |besides: &str| {
            let ini = format!("[Constants]\nglobal $x = 0\n[KeyX]\nkey = 1\ntype = cycle\n$x = 0,1\n{besides}{}", LOCAL.replace(arms, switched));
            let mut read: Vec<_> = crate::fixture::draws(&ini).calls.iter().filter(|c| !c.condition.is_never()).map(|c| c.skeleton.clone()).collect();
            read.dedup();
            read
        };
        use super::super::Skeleton;
        let merged = Skeleton::Mod(String::from("resourcemergedskeletonrw"));
        assert_eq!(read(""), std::slice::from_ref(&merged));
        assert_eq!(read("[KeyWide]\nkey = 2\n$x = 2\n"), [merged, Skeleton::Game]);
    }
}
