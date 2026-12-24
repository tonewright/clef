// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A component WWMI's exporter wrote as emptied.

/// Whether `drawindexed` runs of these index counts are one triangle in all: WWMI's exporter writing a component
/// emptied in Blender, a speck 1.9 units across at most that draws nothing and names nothing.
pub fn emptied(counts: impl IntoIterator<Item = u32>) -> bool {
    counts.into_iter().map(u64::from).sum::<u64>() <= 3
}

#[cfg(test)]
mod tests {
    #[test]
    fn runs_of_one_triangle_in_all_are_emptied_and_more_are_not() {
        assert!(super::emptied([3]) && super::emptied([1, 2]) && super::emptied([]));
        assert!(!super::emptied([4]) && !super::emptied([3, 3]));
    }
}
