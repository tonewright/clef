// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_menu::Clicks;
use xxmi_answer::variable::Kind;
use xxmi_program::Program;

use super::clicked;
use xxmi_framework_table::fixture::LOADER;

fn of(sources: &[&str]) -> (Vec<Program>, Vec<Clicks>) {
    let programs: Vec<Program> = sources.iter().map(|s| Program::read(s)).collect();
    let clicks = clicked(&LOADER, &programs.iter().collect::<Vec<_>>()).1;
    (programs, clicks)
}

fn named(program: &Program, keys: &[usize]) -> Vec<String> {
    keys.iter().map(|&k| program.keys()[k].section.clone()).collect()
}

#[test]
fn a_click_s_keys_are_those_whose_condition_or_list_reads_what_the_cursor_is_over_and_a_latch_sets_what_one_reads() {
    let (programs, clicks) = of(&[r"
[Constants]
global persist $top = 0
global persist $skirt = 0
global $clicked = 0
global $hovered = 0

[KeyLatch]
key = VK_LBUTTON
type = hold
$clicked = 1

[KeyOver]
condition = $hovered == 1
key = VK_LBUTTON
type = cycle
$top = 0, 1
$clicked = 1

[KeySlot]
key = VK_LBUTTON
run = CommandListSlot

[KeyOuter]
key = VK_RBUTTON
run = CommandListOuter

[KeyPlain]
key = VK_F6
run = CommandListPlain

[CommandListSlot]
if $hovered == 1 && $clicked == 1
    $skirt = 1 - $skirt
endif

[CommandListOuter]
run = CommandListSlot

[CommandListPlain]
$top = 1 - $top

[Present]
$hovered = 0
if cursor_y > 0.5
    $hovered = 1
endif
"]);
    assert_eq!(named(&programs[0], &clicks[0].keys), ["keyover", "keyslot", "keyouter"]);
    assert_eq!(named(&programs[0], &clicks[0].latches), ["keylatch"]);
    assert_eq!(clicks[0].atoms.len(), 1);
}

#[test]
fn a_click_s_writes_are_those_under_a_hit_test_and_the_steps_one_drives() {
    let (_, clicks) = of(&[r"
[Constants]
global persist $top = 0
global persist $open = 0
global persist $scroll = 0
global $shown = 0
global $delta = 0
global persist $turn = 0
global $speed = 1

[Present]
if $shown == 0
    $open = 0
endif
$delta = 0
if cursor_x > 0.5
    $top = 1 - $top
    $delta = 1
endif
$scroll = $scroll + $delta
$turn = $turn + $speed
"]);
    assert_eq!((clicks[0].hits.len(), clicks[0].writes.len()), (1, 3));
}

#[test]
fn an_ini_no_click_reaches_has_none_and_one_reading_another_s_hit_has_its_test() {
    let (_, clicks) = of(&[
        r"
namespace = menu
[Constants]
global $over = 0
global persist $left = 0

[Present]
$over = 0
if cursor_x > 0.5
    $over = 1
    $left = cursor_x - 0.1
endif
",
        r"
namespace = part
[Constants]
global persist $top = 0

[Present]
if $\menu\over == 1
    $top = 1 - $top
endif
$seen = $\menu\left
",
        r"
namespace = other
[Constants]
global persist $hat = 0

[KeyHat]
key = VK_F6
$hat = 0, 1
",
    ]);
    assert_eq!((clicks[0].hits.len(), clicks[0].writes.len(), clicks[0].atoms.len(), clicks[0].waits.len(), clicks[0].drags.len()), (1, 1, 1, 1, 1));
    assert_eq!((clicks[1].hits.len(), clicks[1].writes.len(), clicks[1].atoms.len(), clicks[1].waits.len(), clicks[1].drags.len()), (1, 1, 0, 1, 1));
    assert!(clicks[2].is_empty() && clicks[2].writes.is_empty() && clicks[2].keys.is_empty() && clicks[2].waits.is_empty() && clicks[2].drags.is_empty());
}

#[test]
fn a_click_is_followed_into_the_lists_another_ini_holds_by_a_line_or_a_key() {
    let (programs, clicks) = of(&[
        r"
namespace = menu
[Constants]
global $over = 0

[KeySlot]
key = VK_LBUTTON
run = CommandList\part\Slot

[KeyPlain]
key = VK_LBUTTON
run = CommandList\part\Plain

[Present]
$over = 0
if cursor_x > 0.5
    $over = 1
    run = CommandList\part\Turn
endif
",
        r"
namespace = part
[Constants]
global persist $top = 0
global persist $hat = 0

[CommandListSlot]
if $\menu\over == 1
    $top = 1 - $top
endif

[CommandListPlain]
$top = 0

[CommandListTurn]
$hat = 1 - $hat
",
    ]);
    assert_eq!(named(&programs[0], &clicks[0].keys), ["keyslot"]);
    assert_eq!((clicks[1].hits.len(), clicks[1].writes.len()), (1, 2));
}

#[test]
fn a_click_that_runs_a_list_another_ini_runs_every_frame_switches_nothing_the_list_works_out() {
    let menu = "namespace = menu\n[KeySlot]\nkey = VK_LBUTTON\nrun = CommandListSlot\n[CommandListSlot]\nif cursor_x > 0.5\n    $\\part\\pick = 1 - $\\part\\pick\n    run = CommandList\\part\\Wear\nendif\n";
    let kinds = |frame: &str| {
        let part = format!("namespace = part\n[Constants]\nglobal persist $pick = 0\nglobal $worn = 0\n[Present]\n{frame}\n[CommandListWear]\n$worn = 7\nif $pick == 1\n    $worn = 9\nendif\n");
        let programs = [Program::read(menu), Program::read(&part)];
        let found = clicked(&LOADER, &programs.each_ref()).0;
        [r"\part\pick", r"\part\worn"].map(|name| found.iter().find(|v| v.name == name).map(|v| v.kind))
    };
    assert_eq!(kinds("run = CommandListWear"), [Some(Kind::Menu), Some(Kind::Derived)]);
    assert_eq!(kinds("$frames = 1"), [Some(Kind::Menu), Some(Kind::Menu)]);
}
