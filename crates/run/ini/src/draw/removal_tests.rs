// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::tests::state;
use crate::fixture::draws;

#[test]
fn a_removal_under_the_loaders_guard_is_unconditional() {
    let ini = "\
[TextureOverrideBlackShirt]
hash = 34c0d81d
match_priority = 0
if $managed_slot_id == $\\modmanageragl\\group_9\\active_slot
    handling = skip
endif
";
    let removals = draws(ini).removals;
    assert_eq!(removals.len(), 1);
    assert!(removals[0].condition.is_always());
}

#[test]
fn a_removal_names_the_namespaced_variable() {
    let ini = "\
namespace = by_Somebody

[Constants]
global persist $shirt = 0

[TextureOverrideShirt]
hash = 12345678
if $shirt == 1
    handling = skip
endif
";
    let removals = draws(ini).removals;
    assert_eq!(removals.len(), 1);
    assert_eq!(removals[0].condition.variables(), vec![r"\by_somebody\shirt"]);
}

#[test]
fn a_removal_that_runs_a_list_no_file_declares_or_one_only_in_another_branch_still_removes() {
    let ini = "\
[Constants]
global persist $swapvar = 1

[KeySwap]
key = ALT VK_DOWN
type = cycle
$swapvar = 0,1

[TextureOverrideTail]
if $swapvar == 1
hash = f49ec658
run = CommandListSkinTexture
handling = skip
endif

[TextureOverrideCape]
hash = 11223344
run = CommandListDrawCape
handling = skip

[TextureOverrideVeil]
hash = 55667788
run = CommandList\\WWMIv1\\SetShapeKey
handling = skip

[TextureOverrideHorns]
hash = 4cb99618
if $swapvar == 1
run = CommandList\\ZZMI\\SetTextures
else
ib = null
endif

[CommandListDrawCape]
drawindexed = 12, 0, 0
";
    let removals = draws(ini).removals;
    assert_eq!(removals.iter().map(|r| r.hash.as_str()).collect::<Vec<_>>(), ["f49ec658", "4cb99618"], "{removals:?}");
    assert!(removals[0].condition.holds(&state(&[("swapvar", 1)])));
    assert!(!removals[0].condition.holds(&state(&[("swapvar", 0)])));
    assert!(removals[1].condition.holds(&state(&[("swapvar", 0)])));
    assert!(!removals[1].condition.holds(&state(&[("swapvar", 1)])));
}

#[test]
fn a_skip_beside_a_draw_from_the_caller_is_no_removal() {
    let ini = "\
[TextureOverrideBackground]
hash = f1d5488f
handling = skip
draw = from_caller
";
    assert!(draws(ini).removals.is_empty());
}
