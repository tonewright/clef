// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::tests::{named, of};
use super::Kind;

#[test]
fn what_a_click_writes_behind_a_hit_test_kept_in_a_variable_is_a_menu_switch_whatever_its_shape() {
    let found = of(&[r"
[Constants]
global persist $swapvar_hair = 0
global persist $swapvar_bow = 0
global $draw_hair = 1
global $mx = 0
global $in_rect = 0

[CommandListRect]
$in_rect = 0
if $mx >= 100
    $in_rect = 1
endif

[Present]
local $cx = cursor_x
$mx = $cx * res_width
run = CommandListRect
if $in_rect == 1
    if $swapvar_hair < 0
        $swapvar_hair = $swapvar_hair + 1
    else
        $swapvar_hair = -1
    endif
    $swapvar_bow = 1 - $swapvar_bow
endif
$draw_hair = ($swapvar_hair == 0)

[TextureOverrideComponent0]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 10
if $draw_hair == 1
    drawindexed = 10, 0, 0
endif
if $swapvar_bow == 1
    drawindexed = 5, 10, 0
endif
"]);
    let hair = named(&found, "swapvar_hair");
    assert_eq!((hair.kind, hair.values.as_slice()), (Kind::Menu, [-1.0, 0.0].as_slice()));
    assert_eq!(named(&found, "swapvar_bow").kind, Kind::Menu);
}

#[test]
fn a_clock_a_saved_choice_or_its_copy_runs_stays_a_clock_and_a_click_s_step_is_a_menu_variable() {
    let found = of(&[r"
[Constants]
global persist $swapvar_wave = 0
global persist $page = 0
global persist $tab = 0
global $frame = 0
global $beat = 0
global $wave = 0
global $mx = 0
global $in_rect = 0

[Present]
$mx = cursor_x * res_width
$in_rect = 0
if $mx >= 100
    $in_rect = 1
endif
if $in_rect == 1
    $swapvar_wave = 1 - $swapvar_wave
    $page = $page + 1
endif
$wave = $swapvar_wave
if $wave == 1
    $beat = $beat + 1
endif
if cursor_x > 400
    $tab = $tab + 1
endif
if $swapvar_wave == 1
    $frame = $frame + 1
endif

[TextureOverrideComponent0]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 10
if $frame == 3
    drawindexed = 10, 0, 0
endif
if $beat == 3
    drawindexed = 5, 10, 0
endif
"]);
    assert_eq!(named(&found, "frame").kind, Kind::Counter);
    assert_eq!(named(&found, "beat").kind, Kind::Counter);
    assert_eq!(named(&found, "wave").kind, Kind::Derived);
    assert_eq!(named(&found, "page").kind, Kind::Menu);
    assert_eq!(named(&found, "tab").kind, Kind::Menu);
}

#[test]
fn a_toggle_a_click_steps_that_decides_the_model_only_through_a_table_set_under_it_is_a_menu_switch() {
    let found = of(&[r"
[Constants]
global persist $swapvar_hair = 0
global persist $swapvar_bow = 0
global $hair0 = 0
global $hair1 = 0
global $mx = 0
global $in_rect = 0

[Present]
$mx = cursor_x * res_width
$in_rect = 0
if $mx >= 100
    $in_rect = 1
endif
if $in_rect == 1
    $swapvar_hair = $swapvar_hair + 1
    if $swapvar_hair > 1
        $swapvar_hair = 0
    endif
endif
run = CommandListTable

[CommandListTable]
$hair0 = 0
$hair1 = 0
if $swapvar_hair == 0
    if $swapvar_bow == 0
        $hair0 = 1
    endif
else
    $hair1 = 1
endif

[TextureOverrideComponent0]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 10
if $hair0 == 1
    drawindexed = 10, 0, 0
endif
if $hair1 == 1
    drawindexed = 5, 10, 0
endif
"]);
    let hair = named(&found, "swapvar_hair");
    assert_eq!((hair.kind, hair.values.as_slice()), (Kind::Menu, [0.0, 1.0].as_slice()));
}

#[test]
fn a_toggle_a_click_moves_through_a_flag_a_clicked_key_raises_or_a_copy_of_a_hit_test_another_ini_makes_is_a_menu_switch() {
    let found = of(&[r"
[Constants]
global persist $swapvar_hair = 0
global $over = 0

[Present]
$over = $\menu\hover
if $over == 1
    $swapvar_hair = $swapvar_hair + 1
endif

[TextureOverrideComponent0]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 10
if $swapvar_hair == 1
    drawindexed = 10, 0, 0
endif
if $\menu\swapvar_bow == 1
    drawindexed = 5, 10, 0
endif
", r"
namespace = menu

[Constants]
global persist $swapvar_bow = 0
global $hover = 0
global $pending = 0

[KeyPick]
condition = $hover == 1
key = VK_LBUTTON
run = CommandListPick

[CommandListPick]
$pending = 1

[Present]
$hover = cursor_x > 0.5
if $pending == 1
    $swapvar_bow = 1 - $swapvar_bow
    $pending = 0
endif
"]);
    assert_eq!((named(&found, "swapvar_hair").kind, named(&found, r"\menu\swapvar_bow").kind), (Kind::Menu, Kind::Menu));
}

#[test]
fn only_a_test_of_the_cursor_a_saved_choice_cannot_hold_or_a_step_by_what_a_click_sets_makes_a_click() {
    let found = of(&[r"
[Constants]
global persist $swapvar_a = 0
global persist $swapvar_b = 0
global persist $swapvar_hair = 0
global persist $preset = 0
global $level_a = 0
global $level_b = 0
global $speed = 1
global $mx = 0

[KeyPreset]
key = P
type = cycle
$preset = 0,1

[Present]
local $cx = cursor_x
local $k = 2
$mx = $cx
if $mx > 0.5 && $mx < 0.9
    $swapvar_hair = $swapvar_hair + 1
endif
if $preset == 1
    $swapvar_hair = 0
endif
if $swapvar_a == 1
    $level_a = $level_a + $k
endif
if $swapvar_b == 1
    $level_b = $level_b + $speed
endif

[TextureOverrideComponent0]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 10
if $swapvar_hair == 1
    drawindexed = 10, 0, 0
endif
if $level_a == 4
    drawindexed = 5, 10, 0
endif
if $level_b == 4
    drawindexed = 5, 15, 0
endif
"]);
    assert_eq!(named(&found, "swapvar_hair").kind, Kind::Menu);
    assert_eq!(named(&found, "level_a").kind, Kind::Counter);
    assert_ne!(named(&found, "level_b").kind, Kind::Menu);
}

#[test]
fn a_guard_over_a_run_shows_only_where_the_run_draws() {
    let found = of(&[r"
[Constants]
global persist $hair = 0
global persist $help = 0
global persist $quiet = 0
global $note = 0

[KeyHelp]
key = H
type = cycle
$help = 0,1

[KeyQuiet]
key = Q
type = cycle
$quiet = 0,1

[Present]
if cursor_x > 100
    run = CommandListPick
endif
if $help == 1
    run = CustomShaderHelp
endif
if $quiet == 1
    run = CommandListQuiet
endif

[CommandListPick]
$hair = 1

[CommandListQuiet]
$note = 1

[CustomShaderHelp]
ps-t100 = ResourceHelp
draw = 6, 0

[TextureOverrideComponent0]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 10
if $hair == 1
    drawindexed = 10, 0, 0
endif
"]);
    assert_eq!(named(&found, "hair").kind, Kind::Menu);
    assert_eq!((named(&found, "help").visible, named(&found, "quiet").visible), (true, false));
}

#[test]
fn a_menu_a_click_steps_holds_each_value_its_steps_reach_up_to_what_it_or_its_copy_is_asked() {
    let menu = "[Constants]\nglobal persist $look = 0\nglobal $step = 0\n[KeyClick]\nkey = VK_LBUTTON\nrun = CommandListClicked\n[CommandListClicked]\nif cursor_x > 10\n    $step = 1\nendif\n[Present]\n$\\part\\look = $look\n$look = $look + $step\n$step = 0\n";
    let part = "namespace = part\n[Constants]\nglobal $look = 0\n[TextureOverrideComponent0]\nhash = aaaaaaaa\nmatch_first_index = 0\nmatch_index_count = 10\nif $look == 2\n    drawindexed = 10, 0, 0\nendif\nif $look == 0.5\n    drawindexed = 5, 10, 0\nendif\n";
    let found = of(&[menu, part]);
    let (look, copy) = (named(&found, "look"), named(&found, r"\part\look"));
    assert_eq!((look.kind, look.values.as_slice(), copy.copy.as_deref()), (Kind::Menu, &[0.0, 1.0, 2.0][..], Some("look")));
    assert_eq!(copy.values, look.values);
    let draw = "[TextureOverrideComponent0]\nhash = aaaaaaaa\nmatch_first_index = 0\nmatch_index_count = 10\nif $look == 2\n    drawindexed = 10, 0, 0\nendif\n";
    let direct = format!("{}{draw}", menu.replace("$\\part\\look = $look\n", ""));
    let found = of(&[&direct]);
    assert_eq!(named(&found, "look").values, [0.0, 1.0, 2.0]);
    let down = direct.replace("global persist $look = 0", "global persist $look = 3").replace("$look = $look + $step\n", "$look = $look - $step\nif $look < 0\n    $look = 99\nendif\n");
    let found = of(&[&down]);
    assert_eq!(named(&found, "look").values, [0.0, 1.0, 2.0, 3.0, 99.0]);
    let far = of(&[&direct.replace("if $look == 2", "if $look == 100")]);
    assert_eq!(named(&far, "look").values, (0..=64).map(f64::from).collect::<Vec<_>>());
    let flipped = menu.replace("    $step = 1\n", "    $look = 1 - $look\n").replace("$look = $look + $step\n", "");
    let found = of(&[&flipped, part]);
    let look = named(&found, "look");
    assert!(look.kind == Kind::Menu && !look.values.contains(&2.0), "{look:?}");
}

#[test]
fn what_a_click_hands_a_list_choosing_its_target_is_written_into_each_target_never_copied() {
    let panel = r"
namespace = panel
[Constants]
global $opt = 0
global $drawn = -1
global $lmb = 0
global $over = -1
[KeyLMB]
key = VK_LBUTTON
type = hold
$lmb = 1
[CommandListApply]
if $drawn == 0
    $\slot\makeup = $opt
elif $drawn == 1
    $\slot\shoes = $opt
endif
[Present]
$over = -1
if cursor_x > 0.5
    $over = 2
elif cursor_x > 0.2
    $over = 1
elif cursor_x > 0.1
    $over = 0
endif
if $lmb == 1 && $over >= 0
    if cursor_y > 0.5
        $drawn = $over
    else
        $opt = $over
        run = CommandListApply
    endif
endif
";
    let slot = "namespace = slot\n[Constants]\nglobal persist $makeup = 0\nglobal persist $shoes = 0\n[TextureOverrideComponent0]\nhash = aaaaaaaa\nmatch_first_index = 0\nmatch_index_count = 10\nif $makeup == 2\n    drawindexed = 10, 0, 0\nendif\nif $shoes == 1\n    drawindexed = 5, 10, 0\nendif\n";
    let found = of(&[panel, slot]);
    for name in [r"\slot\makeup", r"\slot\shoes"] {
        let target = named(&found, name);
        assert_eq!((target.kind, target.copy.as_deref(), target.values.as_slice()), (Kind::Menu, None, &[0.0, 1.0, 2.0][..]), "{name}");
    }
}

#[test]
fn a_value_put_back_under_a_saved_choice_is_the_menu_s_and_a_number_set_under_one_is_its_table() {
    let found = of(&[r"
[Constants]
global persist $vest = 0
global persist $restore = 0
global persist $look = 0
global persist $saved_look = 1
global $chest = 0

[Present]
if cursor_x > 0.5 && cursor_x < 0.6
    $vest = 1 - $vest
endif
if cursor_x > 0.7 && cursor_x < 0.8
    $restore = 1
endif
if $restore == 1
    $look = $saved_look
    $restore = 0
endif
if $vest == 1
    $chest = 1
else
    $chest = 0
endif
x100 = $chest

[TextureOverrideComponent0]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 10
if $look == 1
    drawindexed = 10, 0, 0
endif
"]);
    assert_eq!(named(&found, "look").kind, Kind::Menu);
    assert_ne!(named(&found, "chest").kind, Kind::Menu);
}
