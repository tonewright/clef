// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::{fixture::LOADER, Framework};
use xxmi_eval::{conditions, Conditions};
use xxmi_program::Program;
use xxmi_host::Scene;
use xxmi_kinds::{inputs, kinds};
use xxmi_logic::{Compare, Condition};

pub(crate) fn run(sources: &[&str]) -> Vec<Conditions> {
    run_under(&LOADER, sources)
}

pub(crate) fn run_under(framework: &Framework, sources: &[&str]) -> Vec<Conditions> {
    let programs: Vec<Program> = sources.iter().map(|s| Program::read(s)).collect();
    let inputs = inputs(&kinds(framework, &programs.iter().collect::<Vec<_>>()), &Scene::at_rest(framework));
    programs.iter().map(|p| conditions(p, &Scene::drawing(framework, p), &inputs)).collect()
}

pub(crate) fn line_of(source: &str, text: &str) -> usize {
    source.lines().position(|l| l.trim() == text).unwrap_or_else(|| panic!("no line {text:?}"))
}

fn when(source: &str, entry: &str, text: &str) -> Condition {
    run(&[source])[0].at(entry, line_of(source, text))
}

fn anywhere(sources: &[&str], ini: usize, text: &str) -> Condition {
    run(sources)[ini].line(line_of(sources[ini], text))
}

const EXPORTER: &str = r"
[Constants]
global persist $swapvar_hair = 0
global $object_detected = 0
global $mod_enabled = 0
global $mod_id = -1000
global $draw_component_0 = 1
global $draw_component_1 = 1

[KeySwapHair]
condition = $object_detected
key = VK_NUMPAD1
type = cycle
$swapvar_hair = 0,1,2

[Present]
if $object_detected
    if $mod_enabled
        post $object_detected = 0
        run = CommandListToggles
    else
        if $mod_id == -1000
            run = CommandListRegisterMod
        endif
    endif
endif

[CommandListRegisterMod]
$mod_id = $\Loader\mod_id
if $mod_id >= 0
    $mod_enabled = 1
endif

[CommandListToggles]
$draw_component_1 = ($swapvar_hair == 0)

[TextureOverrideComponent1]
hash = aaaaaaaa
$object_detected = 1
if $mod_enabled
    if $draw_component_0
        drawindexed = 10, 0, 0
    endif
    if $draw_component_1
        drawindexed = 100, 10, 0
    endif
endif
";

#[test]
fn an_exporter_flag_reads_as_the_switch_it_is_computed_from() {
    assert_eq!(when(EXPORTER, "TextureOverrideComponent1", "drawindexed = 100, 10, 0"), Condition::term("swapvar_hair", Compare::Eq, 0));
}

#[test]
fn the_loader_s_own_bookkeeping_leaves_nothing_in_a_condition() {
    assert_eq!(when(EXPORTER, "TextureOverrideComponent1", "drawindexed = 10, 0, 0"), Condition::always());
}

#[test]
fn a_flag_set_in_two_sections_reads_as_what_both_leave_it_at() {
    let source = r"
[Constants]
global persist $top = 0
global $show = 0

[KeyTop]
type = cycle
key = 1
$top = 0,1

[CommandListA]
$show = 0
[CommandListB]
if $top == 1
    $show = 1
endif

[Present]
run = CommandListA
run = CommandListB

[TextureOverrideBody]
hash = 12345678
if $show
    drawindexed = 3, 0, 0
endif
";
    assert_eq!(when(source, "TextureOverrideBody", "drawindexed = 3, 0, 0"), Condition::term("top", Compare::Eq, 1));
}

#[test]
fn a_chain_of_arms_setting_one_flag_reads_as_the_arm_that_sets_the_value_tested() {
    let source = r"
[Constants]
global persist $look = 0
global $part = 0

[KeyLook]
type = cycle
key = 1
$look = 0,1,2,3

[Present]
if $look == 0
    $part = 5
elif $look == 1 || $look == 3
    $part = 7
else
    $part = 5
endif

[TextureOverrideBody]
hash = 12345678
if $part == 7
    drawindexed = 3, 0, 0
endif
";
    assert_eq!(when(source, "TextureOverrideBody", "drawindexed = 3, 0, 0"), Condition::term("look", Compare::Eq, 1).or(&Condition::term("look", Compare::Eq, 3)));
}

#[test]
fn a_flip_of_a_switch_is_the_switch_at_its_other_value() {
    let source = r"
[Constants]
global persist $coat = 0
global $bare = 0

[KeyCoat]
key = 1
type = cycle
$coat = 0,1

[Present]
$bare = 1 - $coat

[TextureOverrideBody]
hash = 12345678
if $bare == 1
    drawindexed = 3, 0, 0
endif
";
    assert_eq!(when(source, "TextureOverrideBody", "drawindexed = 3, 0, 0"), Condition::term("coat", Compare::Eq, 0));
}

#[test]
fn a_command_list_run_under_a_switch_carries_it_to_what_it_draws() {
    let source = r"
[Constants]
global persist $skirt = 0

[KeySkirt]
type = cycle
key = 1
$skirt = 0,1

[TextureOverrideComponent0]
hash = 12345678
if $skirt == 1
    run = CommandListSkirt
endif

[CommandListSkirt]
drawindexed = 3, 0, 0
";
    assert_eq!(anywhere(&[source], 0, "drawindexed = 3, 0, 0"), Condition::term("skirt", Compare::Eq, 1));
}

#[test]
fn a_variable_another_ini_declares_reads_as_itself() {
    let variant = r"
[TextureOverrideComponent0]
hash = 12345678
if $\chixia\master\swapvar == 2
    drawindexed = 3, 0, 0
endif
";
    assert_eq!(anywhere(&[variant], 0, "drawindexed = 3, 0, 0"), Condition::term(r"\chixia\master\swapvar", Compare::Eq, 2));
}

#[test]
fn a_master_s_detected_variant_is_an_input_of_the_mod() {
    let master = r"
namespace = fll\master

[Constants]
global persist $swapvar = 1

[TextureOverrideSecond]
hash = 87654321
$swapvar = 2

[Present]
post $swapvar = 1
";
    let variant = r"
[TextureOverrideComponent0]
hash = 12345678
if $\fll\master\swapvar == 2
    drawindexed = 3, 0, 0
endif
";
    assert_eq!(anywhere(&[master, variant], 1, "drawindexed = 3, 0, 0"), Condition::term(r"\fll\master\swapvar", Compare::Eq, 2));
}

#[test]
fn a_variable_held_as_another_mod_s_takes_nothing_the_ini_beside_works_out_for_it() {
    let lent = "namespace = fll\\master\n[Constants]\nglobal persist $face = 0\n[KeyFace]\nkey = VK_F1\ntype = activate\nrun = CommandListToggle\n[CommandListToggle]\n$face = 1 - $face\n";
    let mine = "[TextureOverrideComponent0]\nhash = 12345678\nif $\\fll\\master\\face == 1\n    drawindexed = 3, 0, 0\nendif\n";
    let programs: Vec<Program> = [lent, mine].iter().map(|s| Program::read(s)).collect();
    let theirs = std::collections::BTreeSet::from([String::from(r"fll\master")]);
    let mut given = inputs(&xxmi_kinds::clicked_laned(&LOADER, &programs.iter().collect::<Vec<_>>(), &[], &theirs, &mut []).0, &Scene::at_rest(&LOADER));
    given.theirs.insert(String::from(r"\fll\master\face"));
    let found = xxmi_eval::load_set::read(&LOADER, &programs, &given, &Default::default()).found.remove(1);
    assert_eq!(found.line(line_of(mine, "drawindexed = 3, 0, 0")), Condition::term(r"\fll\master\face", Compare::Eq, 1));
}

#[test]
fn a_guard_nothing_can_answer_runs_both_ways_and_leaves_no_condition() {
    let source = r"
[Constants]
global persist $x = 0

[KeyX]
type = cycle
key = 1
$x = 0,1

[TextureOverrideBody]
hash = 12345678
if $x == 1 && time > 3
    drawindexed = 3, 0, 0
else
    drawindexed = 4, 0, 0
endif
";
    assert_eq!(when(source, "TextureOverrideBody", "drawindexed = 3, 0, 0"), Condition::term("x", Compare::Eq, 1));
    assert_eq!(when(source, "TextureOverrideBody", "drawindexed = 4, 0, 0"), Condition::always());
}

#[test]
fn a_draw_no_value_of_any_switch_reaches_never_runs() {
    let source = r"
[Constants]
global $never = 0

[TextureOverrideBody]
hash = 12345678
if $never == 1
    drawindexed = 3, 0, 0
endif
";
    assert_eq!(when(source, "TextureOverrideBody", "drawindexed = 3, 0, 0"), Condition::never());
}

#[test]
fn a_list_a_plain_run_calls_runs_its_post_lines_after_the_draw_and_a_pre_run_runs_them_at_once() {
    let list = "[Constants]\nglobal $v = 0\n[CommandListSet]\n$v = 1\npost $v = 0\n[TextureOverrideBody]\nhash = 12345678\n";
    let plain = format!("{list}run = CommandListSet\nif $v == 1\n    drawindexed = 3, 0, 0\nendif\n");
    assert_eq!(when(&plain, "TextureOverrideBody", "drawindexed = 3, 0, 0"), Condition::always());
    let pre = format!("{list}pre run = CommandListSet\nif $v == 1\n    drawindexed = 3, 0, 0\nendif\n");
    assert_eq!(when(&pre, "TextureOverrideBody", "drawindexed = 3, 0, 0"), Condition::never());
}

#[test]
fn a_command_list_nothing_in_the_file_runs_keeps_the_conditions_inside_it() {
    let source = r"
[Constants]
global persist $hat = 0

[KeyHat]
type = cycle
key = 1
$hat = 0,1

[CommandList\other\Hat]
if $hat == 1
    this = ResourceHat
endif
";
    assert_eq!(anywhere(&[source], 0, "this = ResourceHat"), Condition::term("hat", Compare::Eq, 1));
}

#[test]
fn a_persist_variable_nothing_writes_is_still_offered_as_an_input() {
    let source = r"
[Constants]
global persist $menu_choice = 2

[TextureOverrideBody]
hash = 12345678
if $menu_choice == 2
    drawindexed = 3, 0, 0
endif
";
    assert_eq!(when(source, "TextureOverrideBody", "drawindexed = 3, 0, 0"), Condition::term("menu_choice", Compare::Eq, 2));
}

const MENU: &str = r"
[Constants]
global persist $hair = 0
global persist $menu = 0
global $active = 0
global $active0 = 0

[KeyMenu]
condition = $active == 1
key = /
type = cycle
$menu = 0,1

[KeyHair]
condition = $active == 1 && $menu == 1
key = 1
type = cycle
$hair = 0,1

[KeyOnScreen]
condition = $active0 == 1
key = 2
type = cycle
$hair = 0,1

[TextureOverrideWatch]
hash = 01020304
$active0 = 1

[Present]
post $active0 = 0

[TextureOverrideBody]
hash = 12345678
$active = 1
if $hair == 1
    drawindexed = 3, 0, 0
endif
";

fn key(source: &str, section: &str) -> Condition {
    Condition::of(&run(&[source])[0].pressed(section)[0].guard)
}

#[test]
fn a_keys_guard_on_the_loader_s_own_state_falls_away() {
    assert_eq!(key(MENU, "KeyMenu"), Condition::always());
}

#[test]
fn a_key_pressable_only_while_another_switch_is_set_keeps_that_switch() {
    assert_eq!(key(MENU, "KeyHair"), Condition::term("menu", Compare::Eq, 1));
}

#[test]
fn a_keys_guard_on_what_is_on_screen_this_frame_falls_away() {
    assert_eq!(key(MENU, "KeyOnScreen"), Condition::always());
}

#[test]
fn a_keys_guard_on_a_kept_variant_detection_stays() {
    let source = r"
namespace = fll\Master
[Constants]
global persist $swapvar = 1
global persist $bikini = 0
[KeyBikini]
condition = $swapvar == 2
key = 3
type = cycle
$bikini = 0,1
[TextureOverrideComponentDa]
hash = 703ef664
$swapvar = 2
";
    assert_eq!(key(source, "KeyBikini"), Condition::term(r"\fll\master\swapvar", Compare::Eq, 2));
}

#[test]
fn a_keys_guard_on_a_variable_nothing_in_the_mod_writes_falls_away() {
    let source = r"
[Constants]
global persist $hair = 0
[KeyHair]
condition = $active0 == 1
key = 1
type = cycle
$hair = 0,1
";
    assert_eq!(key(source, "KeyHair"), Condition::always());
}

#[test]
fn a_counter_at_rest_takes_a_number_written_to_it_and_none_of_its_steps() {
    let source = "[Constants]
global $tick = 0

[Present]
$tick = $tick + 1

[TextureOverrideA]
hash = 12345678
$tick = 5
if $tick == 5
    drawindexed = 3, 0, 0
endif
";
    assert_eq!(when(source, "TextureOverrideA", "drawindexed = 3, 0, 0"), Condition::always());
}

#[test]
fn a_line_two_ways_reach_runs_where_either_does() {
    let source = "[Constants]
global persist $x = 0
global $y = 0

[KeyX]
key = x
type = cycle
$x = 0,1

[TextureOverrideA]
hash = 12345678
if $x == 1
    run = CommandListShared
else
    run = CommandListShared
endif
drawindexed = 3, 0, 0

[CommandListShared]
$y = 1
";
    assert_eq!(when(source, "TextureOverrideA", "$y = 1"), Condition::always());
}
