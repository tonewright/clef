// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which numbering a mesh's bone ids are in as the loader draws the mod: the merged skeleton's, or the game's own for
//! each component. The runtime draws by it and the manager reads a mod by it, so the two agree.

use crate::Draws;

const NAME: &[u8] = b"\\mergedskeleton";

impl Draws {
    /// Whether this mesh's bone ids are the merged skeleton's: its mod names one and every component states its range.
    /// Otherwise each component draws against the palette the game binds for it.
    pub fn holds_merged_ids(&self) -> bool {
        self.merged_skeleton && !self.components.is_empty() && self.components.iter().all(|c| c.vg_offset.is_some() && c.vg_count.is_some())
    }
}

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

    const RANGED: &str = "[TextureOverrideComponent0]\nmatch_first_index = 0\nmatch_index_count = 30\nvg_offset = 0\nvg_count = 1\ndrawindexed = 3, 0, 0\n";

    #[test]
    fn a_mesh_holds_merged_ids_where_its_mod_names_a_merged_skeleton_and_every_component_its_range() {
        let named = format!("[ResourceMergedSkeleton]\n\n{RANGED}");
        assert!(draws(&named).holds_merged_ids());
        assert!(!draws(RANGED).holds_merged_ids());
        assert!(!draws(&named.replace("vg_offset = 0\nvg_count = 1\n", "")).holds_merged_ids());
    }

    #[test]
    fn a_merged_skeleton_is_one_the_ini_declares_or_another_namespace_s_by_its_full_name() {
        let named = |lines: &str| draws(&format!("[CommandListDraw]\n{lines}\n")).merged_skeleton;
        assert!(draws("[ResourceMergedSkeleton]\n").merged_skeleton);
        assert!(named("if Resource\\IdolishSkeleton0\\MergedSkeleton !== null\nendif"));
        assert!(named("vs-cb3 = ref Resource\\Mods\\Ciaccona - Idol\\Skeleton.ini\\MergedSkeleton"));
        assert!(!named("vs-cb4 = ref Resource\\IdolishSkeleton0\\MergedSkeletonRW"));
        assert!(!named("vs-cb4 = ref Resource\\IdolishSkeleton0\\MergedSkeleton_Old"));
        assert!(!named("vs-cb4 = ref Resource\\IdolishSkeleton0\\MergedSkeleton\\Copy"));
        assert!(!named("; vs-cb4 = ref Resource\\IdolishSkeleton0\\MergedSkeleton"));
        assert!(!named("if ResourceMergedSkeleton !== null\n    vs-cb4 = ref ResourceMergedSkeleton\nendif"));
    }
}
