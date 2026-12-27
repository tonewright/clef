// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_framework_table::fixture::LOADER;
use xxmi_program::Program;
use xxmi_host::Scene;
use xxmi_logic::expr::Value;

use super::{settle, Settled};

fn rest(source: &str, pinned: &[(&str, f64)]) -> Settled {
    let pinned: BTreeMap<String, f64> = pinned.iter().map(|(k, v)| (k.to_string(), *v)).collect();
    let program = Program::read(source);
    settle(&program, &Scene::drawing(&LOADER, &program), &pinned)
}

fn line_of(source: &str, needle: &str) -> usize {
    source
        .lines()
        .position(|l| l.trim() == needle)
        .unwrap_or_else(|| panic!("no line {needle:?}"))
}

const EXPORTER: &str = r"
[Constants]
global persist $swapvar_hair = 0
global $object_detected = 0
global $mod_enabled = 0
global $mod_id = -1000
global $draw_component_1 = 1

[Present]
if $object_detected
    if $mod_enabled
        post $object_detected = 0
        run = CommandListUpdateMergedSkeleton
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

[CommandListUpdateMergedSkeleton]
run = CommandListToggles

[CommandListToggles]
$draw_component_1 = ($swapvar_hair == 0)

[TextureOverrideComponent1]
hash = aaaaaaaa
$object_detected = 1
if $mod_enabled
    if ResourceMergedSkeleton !== null
        if $draw_component_1
            drawindexed = 100, 0, 0
        endif
    endif
endif
";

#[test]
fn a_draw_behind_the_exporter_s_flag_follows_the_switch_that_sets_it() {
    let draw = line_of(EXPORTER, "drawindexed = 100, 0, 0");
    assert!(rest(EXPORTER, &[("swapvar_hair", 0.0)]).ran("TextureOverrideComponent1", draw));
    assert!(!rest(EXPORTER, &[("swapvar_hair", 1.0)]).ran("TextureOverrideComponent1", draw));
}

#[test]
fn the_exporter_s_registration_comes_to_rest_enabled() {
    let settled = rest(EXPORTER, &[]);
    assert!(settled.steady);
    assert!(!settled.order_dependent);
    assert_eq!(settled.value("mod_enabled"), Value::Num(1.0));
    assert_eq!(settled.value("object_detected"), Value::Num(0.0));
}

#[test]
fn operators_bind_the_way_the_loader_binds_them() {
    let source = r"
[Constants]
global $a = 1
global $b = 2
global $out = 0

[Present]
$out = $a == 1 && $b + 1 > 2 * 1 || 0
";
    assert_eq!(rest(source, &[]).value("out"), Value::Num(1.0));
}

#[test]
fn an_unknown_name_stays_unknown_and_false_still_decides_an_and() {
    let source = r"
[Constants]
global $unknown = 0
global $decided = 1

[Present]
$unknown = vs-cb4 + 1
$decided = 0 && vs-cb4 == 3
";
    let settled = rest(source, &[]);
    assert_eq!(settled.value("unknown"), Value::Unknown);
    assert_eq!(settled.value("decided"), Value::Num(0.0));
}

#[test]
fn a_branch_taken_on_an_unknown_condition_is_marked_guessed() {
    let source = r"
[TextureOverrideComponent0]
if vs-cb4 == 3381.7777
    drawindexed = 10, 0, 0
endif
";
    assert!(rest(source, &[]).guessed);
}

#[test]
fn an_unknown_condition_runs_both_ways_and_keeps_only_what_they_agree_on() {
    let source = r"
[Constants]
global $check_count = 1
global $mod_enabled = 0
global $same = 0

[Present]
if $check_count > time
    $mod_enabled = 0
    $same = 1
else
    $mod_enabled = 1
    $same = 1
endif

[TextureOverrideComponent0]
if $mod_enabled
    drawindexed = 10, 0, 0
endif
";
    let settled = rest(source, &[]);
    assert_eq!(settled.value("mod_enabled"), Value::Unknown);
    assert_eq!(settled.value("same"), Value::Num(1.0));
    assert!(settled.ran("textureoverridecomponent0", line_of(source, "drawindexed = 10, 0, 0")));
}

#[test]
fn a_mod_on_screen_is_the_one_its_manager_put_in_the_active_slot() {
    let source = r"
[Constants]
global $managed_slot_id = 3
global persist $swapvar_corset = 0
global $draw_component_4 = 1

[CommandListProcessToggles]
if $managed_slot_id == $\manager\group_9\active_slot
    $draw_component_4 = ($swapvar_corset == 0)
endif

[Present]
run = CommandListProcessToggles
";
    let settled = rest(source, &[("swapvar_corset", 1.0)]);
    assert!(!settled.guessed);
    assert_eq!(settled.value("draw_component_4"), Value::Num(0.0));
}

#[test]
fn else_if_elif_and_else_take_exactly_one_arm() {
    let source = r"
[Constants]
global persist $x = 0
global $a = 0
global $b = 0
global $c = 0

[Present]
if $x == 0
    $a = 1
else if $x == 1
    $b = 1
elif $x == 2
    $c = 1
else
    $a = 9
endif
";
    let at = |x: f64| {
        let s = rest(source, &[("x", x)]);
        [s.value("a"), s.value("b"), s.value("c")]
    };
    assert_eq!(at(1.0), [Value::Num(0.0), Value::Num(1.0), Value::Num(0.0)]);
    assert_eq!(at(2.0), [Value::Num(0.0), Value::Num(0.0), Value::Num(1.0)]);
    assert_eq!(at(5.0), [Value::Num(9.0), Value::Num(0.0), Value::Num(0.0)]);
}

const DETECTED: &str = r"
namespace = fll\Master

[Constants]
global persist $swapvar = 1
global $active1 = 0

[TextureOverrideComponentDa]
hash = 703ef664
$active1 = 8
$swapvar = 2

[Present]
if $active1 > 0
    $active1 = $active1 - 1
endif
if $active1 <= 0
    $swapvar = 1
endif
";

#[test]
fn a_variant_chosen_by_detection_is_held_where_it_is_pinned() {
    let settled = rest(DETECTED, &[(r"\fll\master\swapvar", 2.0)]);
    assert_eq!(settled.value(r"\fll\master\swapvar"), Value::Num(2.0));
    assert!(settled.steady);
}

#[test]
fn a_variant_chosen_by_detection_is_unknown_until_somebody_pins_it() {
    let settled = rest(DETECTED, &[]);
    assert!(settled.steady);
    assert_eq!(settled.value(r"\fll\master\swapvar"), Value::Unknown);
}

#[test]
fn a_namespaced_file_reads_its_own_names_in_its_namespace() {
    let source = r"
namespace = by_RedCoat

[Constants]
global persist $shoulder = 0

[TextureOverrideComponent0]
if $shoulder == 1
    drawindexed = 10, 0, 0
endif
if $\other\shoulder == 1
    drawindexed = 20, 10, 0
endif
";
    let own = line_of(source, "drawindexed = 10, 0, 0");
    let theirs = line_of(source, "drawindexed = 20, 10, 0");
    let settled = rest(source, &[(r"\by_redcoat\shoulder", 1.0), (r"\other\shoulder", 1.0)]);
    assert!(settled.ran("textureoverridecomponent0", own));
    assert!(settled.ran("textureoverridecomponent0", theirs));
    assert!(!rest(source, &[("shoulder", 1.0)]).ran("textureoverridecomponent0", own));
}

#[test]
fn overrides_that_disagree_about_one_variable_are_order_dependent() {
    let source = r"
[Constants]
global $who = 0

[TextureOverrideA]
hash = aaaaaaaa
this = ResourceA
$who = 1

[TextureOverrideB]
hash = bbbbbbbb
this = ResourceB
$who = 2

[TextureOverrideComponent0]
if $who == 2
    drawindexed = 10, 0, 0
endif
";
    assert!(rest(source, &[]).order_dependent);
}

#[test]
fn a_section_that_only_watches_for_another_object_may_or_may_not_be_drawn() {
    let source = r"
[Constants]
global $pad_detected = 0
global $mod_enabled = 1

[TextureOverridePad]
hash = eeeeeeee
$pad_detected = 1

[Present]
if $pad_detected == 1
    $mod_enabled = 0
else
    $mod_enabled = 1
endif
post $pad_detected = 0

[TextureOverrideComponent0]
if $mod_enabled
    drawindexed = 10, 0, 0
endif
";
    let settled = rest(source, &[]);
    assert!(settled.guessed);
    assert!(settled.ran("textureoverridecomponent0", line_of(source, "drawindexed = 10, 0, 0")));
}

#[test]
fn a_flag_flipped_every_frame_is_at_rest_and_unknown() {
    let source = r"
[Constants]
global $state_id = 0

[Present]
if $state_id
    $state_id = 0
else
    $state_id = 1
endif
";
    let settled = rest(source, &[]);
    assert!(settled.steady);
    assert_eq!(settled.value("state_id"), Value::Unknown);
}

#[test]
fn an_unknown_that_decides_no_draw_is_not_a_guess() {
    let source = r"
[Constants]
global $merge_status_id = 0

[TextureOverrideComponent0]
if vs-cb4 == 3381.7777
    $merge_status_id = 1
endif
drawindexed = 10, 0, 0
if vs-cb3 == 3381.7777
    drawindexed = 20, 10, 0
endif
";
    let settled = rest(source, &[]);
    let solid = line_of(source, "drawindexed = 10, 0, 0");
    let merged = line_of(source, "drawindexed = 20, 10, 0");
    assert!(settled.ran("textureoverridecomponent0", solid));
    assert!(settled.ran("textureoverridecomponent0", merged));
    assert!(settled.guessed);
    let quiet = source.replace("    drawindexed = 20, 10, 0\n", "    $merge_status_id = 2\n");
    assert!(!rest(&quiet, &[]).guessed);
}

#[test]
fn a_program_that_never_stops_changing_is_not_steady_and_has_at_rest_what_the_change_never_decides() {
    let source = r"
[Constants]
global $tick = 0
global $late = 0
global $shape = 0

[Present]
$tick = $tick + 1
if $tick >= 3600
    $tick = 0
    $late = 1
endif
$shape = 1
";
    let settled = rest(source, &[]);
    assert_eq!((settled.steady, settled.value("late")), (false, Value::Num(0.0)));
    assert_eq!(["tick", "late", "shape"].map(|name| settled.rests_at(name)), [None, None, Some(1.0)]);
}

#[test]
fn what_draws_see_at_rest_is_what_both_orders_rest_at_though_one_order_alone_counts() {
    let counting_while = |x: u32| format!("[Constants]\nglobal $x = 0\nglobal $late = 0\nglobal $both = 0\nglobal $ticks = 0\n\n[TextureOverrideA]\nhash = aaaa0001\n$x = 1\ndrawindexed = 3, 0, 0\n\n[TextureOverrideB]\nhash = aaaa0002\n$x = 0\ndrawindexed = 3, 0, 0\n\n[Present]\n$both = 2\nif $x == {x}\n    $ticks = $ticks + 1\nendif\nif $ticks > 100\n    $late = 1\nendif\n");
    let (one, other) = (rest(&counting_while(0), &[]), rest(&counting_while(1), &[]));
    assert_ne!(one.steady, other.steady);
    for settled in [one, other] {
        assert_eq!(["late", "both"].map(|name| settled.felt_at_rest(name)), [None, Some(2.0)]);
    }
}

#[test]
fn a_local_does_not_leak_into_the_global_of_the_same_name() {
    let source = r"
[Constants]
global $x = 5
global $copy = 0

[CommandListInner]
local $x = 1
$copy = $x

[Present]
run = CommandListInner
";
    let settled = rest(source, &[]);
    assert_eq!(settled.value("copy"), Value::Num(1.0));
    assert_eq!(settled.value("x"), Value::Num(5.0));
}

#[test]
fn a_chain_that_sets_flags_from_keys_decides_the_draw_it_guards() {
    let source = r"
[Constants]
global persist $top = 0
global persist $band = 0
global $shenti0 = 0

[Present]
if $top == 0 && $band == 0
    $shenti0 = 1
else if $top == 1
    $shenti0 = 0
else
    $shenti0 = 0
endif

[TextureOverrideComponent2]
hash = cccccccc
if $shenti0 == 1
    drawindexed = 50, 0, 0
endif
";
    let draw = line_of(source, "drawindexed = 50, 0, 0");
    assert!(rest(source, &[("top", 0.0), ("band", 0.0)]).ran("textureoverridecomponent2", draw));
    assert!(!rest(source, &[("top", 0.0), ("band", 1.0)]).ran("textureoverridecomponent2", draw));
}

#[test]
fn a_hyphen_ends_a_namespaced_name_so_the_line_reading_it_is_refused() {
    let source = r"
[Constants]
global $y = 3
global $out = 0
global $far = 0

[Present]
$out = 1-$y
$far = $\mods\red-coat\chibang
";
    let settled = rest(source, &[(r"\mods\red-coat\chibang", 4.0)]);
    assert_eq!(settled.value("out"), Value::Num(-2.0));
    assert_eq!(settled.value("far"), Value::Num(0.0));
}

#[test]
fn post_runs_after_every_pre_statement_of_its_section() {
    let source = r"
[Constants]
global $seen = 0
global $flag = 0

[TextureOverrideComponent0]
hash = dddddddd
post $flag = 0
$flag = 1
$seen = $flag
";
    let settled = rest(source, &[]);
    assert_eq!(settled.value("seen"), Value::Num(1.0));
    assert_eq!(settled.value("flag"), Value::Num(0.0));
}

#[test]
fn an_if_closing_at_the_end_of_a_branch_leaves_the_else_if_to_the_if_around_it() {
    let source = "[Constants]
global persist $top = 0
global persist $neck = 0

[TextureOverrideComponent9]
if $top == 0
    drawindexed = 9180, 919305, 0
    if $neck == 0
        drawindexed = 10236, 909069, 0
    endif
else if $neck == 2
    drawindexed = 576, 928485, 0
endif
";
    let choker = line_of(source, "drawindexed = 576, 928485, 0");
    assert!(!rest(source, &[("top", 0.0), ("neck", 2.0)]).ran("textureoverridecomponent9", choker));
    assert!(rest(source, &[("top", 1.0), ("neck", 2.0)]).ran("textureoverridecomponent9", choker));
}

#[test]
fn a_global_is_declared_before_any_line_of_constants_runs_and_a_repeat_of_it_is_dropped() {
    let settled = rest("[Constants]\n$late = 5\nglobal $late = 1\nglobal $twice = 2\nglobal $twice = 3\nif $late == 5\n    $twice = $twice + 10\nendif\n", &[]);
    assert_eq!(["late", "twice"].map(|name| settled.value(name)), [5.0, 12.0].map(Value::Num));
}
