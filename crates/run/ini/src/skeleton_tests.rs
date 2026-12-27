// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::fixture::draws;

#[test]
fn a_merged_skeleton_is_one_the_ini_declares_or_another_namespace_s_by_its_full_name() {
    let named = |lines: &str| draws(&format!("[CommandListDraw]\n{lines}\n")).merged_skeleton;
    assert!(draws("[ResourceMergedSkeleton]\n").merged_skeleton);
    assert!(named("if Resource\\RedCoatSkeleton0\\MergedSkeleton !== null\nendif"));
    assert!(named("vs-cb3 = ref Resource\\Mods\\Red Coat\\Skeleton.ini\\MergedSkeleton"));
    assert!(!named("vs-cb4 = ref Resource\\RedCoatSkeleton0\\MergedSkeletonRW"));
    assert!(!named("vs-cb4 = ref Resource\\RedCoatSkeleton0\\MergedSkeleton_Old"));
    assert!(!named("vs-cb4 = ref Resource\\RedCoatSkeleton0\\MergedSkeleton\\Copy"));
    assert!(!named("; vs-cb4 = ref Resource\\RedCoatSkeleton0\\MergedSkeleton"));
    assert!(!named("if ResourceMergedSkeleton !== null\n    vs-cb4 = ref ResourceMergedSkeleton\nendif"));
}
