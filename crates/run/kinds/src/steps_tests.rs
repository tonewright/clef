// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::tests::{named, of};
use super::{Drive, Kind};

#[test]
fn a_variable_stepped_by_another_names_what_its_step_adds() {
    let found = of(&[r"
[Constants]
global persist $which = 0
global persist $size = 0
global $step = 0

[KeyGrow]
key = RIGHT
type = hold
$step = 0.02

[Present]
if $which == 1
    $size = $size + $step
endif
$\Loader\shapekey_id = 110
$\Loader\shapekey_value = $size
"]);
    assert_eq!(named(&found, "size").stepped_by, ["step"]);
}

#[test]
fn a_local_is_read_as_what_it_was_computed_from_and_never_found_as_a_variable_of_its_own() {
    let found = of(&[r"
[Constants]
global persist $size = 0
global $target = 0

[KeyTarget]
type = cycle
key = T
$target = 0,1

[Present]
local $ds = ($target - $size) / 4
$size = $size + $ds
$\Loader\shapekey_id = 110
$\Loader\shapekey_value = $size
"]);
    assert_eq!(named(&found, "target").drives, [Drive::ShapeKey(110)]);
    assert!(found.iter().all(|v| !v.name.contains('\u{1}')), "{found:#?}");
}

#[test]
fn a_copy_under_comparisons_of_its_source_takes_only_what_passes_them_unless_its_arm_may_move_the_source() {
    let restored = |arm: &str| {
        let found = of(&[&format!("[Constants]\nglobal persist $shape = 1\nglobal persist $saved = -1\n\n[KeyShape]\nkey = 1\ntype = cycle\n$shape = 0,1\n\n[KeyAbove]\nkey = 4\ntype = cycle\n$saved = -1,2\n\n[KeySave]\nkey = 2\nrun = CommandListSave\n\n[KeyRestore]\nkey = 3\nrun = CommandListRestore\n\n[CommandListSave]\n$saved = $shape\n\n[CommandListRestore]\nif $saved >= 0 && (1 >= $saved || 0)\n    {arm}\nendif\n\n[CommandListForget]\n$saved = -1\n\n[TextureOverrideSkin]\nhash = deadbeef\n$saved = -1\n")]);
        (named(&found, "saved").values.clone(), named(&found, "shape").values.clone())
    };
    let every = vec![-1.0, 0.0, 1.0, 2.0];
    assert_eq!(restored("$shape = $saved"), (every.clone(), vec![0.0, 1.0]));
    for moves in ["$saved = -1", "run = CommandListForget", "checktextureoverride = ps-t0"] {
        assert_eq!(restored(&format!("{moves}\n    $shape = $saved")).1, every, "{moves}");
    }
}

#[test]
fn one_less_itself_flips_where_another_step_of_itself_counts() {
    let kind = |value: &str| {
        let found = of(&[&format!("[Constants]\nglobal $t = 0\n[Present]\n$t = {value}\n[TextureOverrideComponent0]\nhash = aaaaaaaa\nmatch_first_index = 0\nmatch_index_count = 3\nif $t == 1\n    drawindexed = 3, 0, 0\nendif\n")]);
        named(&found, "t").kind
    };
    assert_ne!(kind("1 - $t"), Kind::Counter);
    assert_eq!(kind("2 - $t"), Kind::Counter);
}
