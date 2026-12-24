// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether an ini names another's merged skeleton.

const NAME: &[u8] = b"\\mergedskeleton";

pub(crate) fn reaches_another_namespace_s(source: &str) -> bool {
    let word = |c: &u8| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'\\';
    source.lines().filter(|line| !line.trim_start().starts_with(';')).any(|line| {
        let bytes = line.as_bytes();
        line.match_indices('\\').any(|(at, _)| bytes.get(at..at + NAME.len()).is_some_and(|w| w.eq_ignore_ascii_case(NAME)) && !bytes.get(at + NAME.len()).is_some_and(word))
    })
}

#[cfg(test)]
mod tests {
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
}
