// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::fixture::draws;

const PART: &str = r"
[Constants]
global persist $long = 0
global $first = 3
global $count = 6
[KeyLong]
key = VK_F1
type = cycle
$long = 0,1

[TextureOverrideComponent0]
hash = 0a0b0c0d
match_first_index = 0
match_index_count = 900
ib = ResourceIndexBuffer
vb0 = ResourcePositionBuffer
handling = skip
drawindexed = $count, $first, 0
if $long == 1
  drawindexed = $count * 2, 9, 0
endif

[ResourceIndexBuffer]
format = DXGI_FORMAT_R32_UINT
filename = Meshes/Index.buf
[ResourcePositionBuffer]
stride = 12
filename = Meshes/Position.buf
";

#[test]
fn a_draw_whose_numbers_are_variables_draws_the_range_they_hold_where_it_runs_and_is_no_lost_draw() {
    let read = draws(PART);
    let ranges: Vec<(u32, u32, bool)> = read.calls.iter().map(|call| (call.first_index, call.count, call.condition.is_always())).collect();
    assert_eq!((read.components[0].lost.as_deref(), &ranges[..]), (None, &[(3, 6, true), (9, 12, false)][..]));
}

const SPLIT: &str = r"
[TextureOverrideWeaponIB]
hash = bc96ab6e
handling = skip
drawindexed = auto

[TextureOverrideWeaponA]
hash = bc96ab6e
match_first_index = 0
ib = ResourceWeaponAIB

[TextureOverrideWeaponB]
hash = bc96ab6e
match_first_index = 900
ib = ResourceWeaponBIB

[TextureOverrideWeaponZ]
hash = bc96ab6e
match_first_index = 1800
ib = ResourceWeaponZIB

[ResourceWeaponAIB]
format = DXGI_FORMAT_R32_UINT
filename = WeaponA.ib
[ResourceWeaponBIB]
format = DXGI_FORMAT_R32_UINT
filename = WeaponB.ib
[ResourceWeaponZIB]
format = DXGI_FORMAT_R32_UINT
filename = WeaponZ.ib
";

#[test]
fn an_index_buffer_sections_auto_draw_draws_whole_the_buffer_each_part_named_before_it_binds_and_is_no_part() {
    let read = draws(SPLIT);
    let drawn: Vec<(u32, u32, bool, &str)> = read.calls.iter().map(|call| (call.first_index, call.count, call.whole, call.source.index.as_ref().map_or("", |index| index.file.as_str()))).collect();
    let lost: Vec<Option<&str>> = read.components.iter().map(|component| component.lost.as_deref()).collect();
    assert_eq!((&drawn[..], &lost[..]), (&[(0, 0, true, "WeaponA.ib"), (0, 0, true, "WeaponB.ib")][..], &[None, None][..]));
}

const CHANGING: &str = r"
[Constants]
global persist $outfit = 0
global $shown = 0
global $next = 0
global $burnt = 1
global $last = 0
global $changing = 0
global $ready = 0
[KeyOutfit]
key = VK_F1
type = cycle
$outfit = 0,1

[Present]
if $ready == 0
    $shown = $outfit
    $next = $outfit
    $ready = 1
elif $shown == $next
    if $next != $outfit
        $next = $outfit
        $burnt = 0
    endif
else
    $burnt = $burnt + (time - $last) / 0.4
    if $burnt >= 1
        $shown = $next
    endif
endif
$last = time
$changing = $shown != $next

[TextureOverrideComponent0]
hash = 0a0b0c0d
match_first_index = 0
match_index_count = 900
handling = skip
if ($shown == 1) || ($changing && ($next == 1))
    run = CommandListGame
endif
if ($shown == 0) || ($changing && ($next == 0))
    ib = ResourceIndexBuffer
    drawindexed = 6, 0, 0
endif

[CommandListGame]
if $changing
    ib = ResourceBurning
    drawindexed = 900, 0, 0
else
    drawindexed = auto
endif

[ResourceIndexBuffer]
format = DXGI_FORMAT_R32_UINT
filename = Meshes/Index.buf
[ResourceBurning]
format = DXGI_FORMAT_R32_UINT
";

#[test]
fn an_auto_draw_in_a_list_draws_the_buffer_bound_where_it_runs_and_a_draw_reached_only_while_an_outfit_changes_is_never_drawn() {
    use xxmi_logic::{Compare, Condition};
    let read = draws(CHANGING);
    let drawn: Vec<(u32, u32, bool, &Condition)> = read.calls.iter().map(|call| (call.first_index, call.count, call.whole, &call.condition)).collect();
    let worn = |outfit: i32| Condition::term("outfit", Compare::Eq, outfit);
    assert_eq!((read.components[0].lost.as_deref(), &drawn[..]), (None, &[(0, 900, false, &Condition::never()), (0, 0, true, &worn(1)), (0, 6, false, &worn(0))][..]));
}
