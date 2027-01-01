// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_framework_table::fixture::LOADER;
use xxmi_program::Program;

use super::{Asked, Replays, Timed};
use xxmi_answer::moving::Moving;

const INI: &str = r"
[Constants]
global persist $on = 1
global persist $speed = 1
global persist $menu = 1
global $prev = 0
global $dt = 0
global $phase = 0
global $swing = 0
global $drift = 0
global $eased = 0
global $frame = 0
global $fight = 0
global $power = 0
global $began = -100
global $ran = 0
global $missed = 1
[KeyOn]
key = VK_1
type = cycle
$on = 0,1
[KeySpeed]
key = VK_2
type = cycle
$speed = 1,2
[Present]
$dt = time - $prev
$prev = time
if $dt > 0.1
    $dt = 0.1
endif
if $fight == 1
    $power = $power + $dt
endif
$fight = 0
if $on == 1
    $phase = $phase + $dt * (0.42 + 0.75 * $power)
endif
$swing = $swing + $dt * $speed
$drift = $drift + $dt * $menu
$eased = $eased * 0.99 + time * 0.01
$frame = $frame + 1
$missed = 1 - $ran
$ran = 0
[TextureOverrideHud]
hash = cc
$fight = 1
[TextureOverrideUpper]
hash = aa
$ran = 1
if $on == 1
    run = CustomShaderSoft
    drawindexed = 3, 0, 0
endif
[CustomShaderSoft]
cs = Soft.hlsl
x1 = $phase
y1 = $frame
z1 = $dt
w1 = time - $began
x2 = $power
y2 = $swing
z2 = $drift
w2 = $eased
x3 = $missed
dispatch = 1, 1, 1
";

#[test]
fn a_parameter_present_moves_is_a_rate_a_count_or_a_frames_length_and_nothing_where_a_choice_or_what_was_drawn_moves_it_at_a_pass_or_a_draw() {
    let parts = BTreeMap::from([(String::from("TextureOverrideUpper"), 0)]);
    let told = |ini: &str, part| Replays::of(&LOADER, &[&Program::read(ini)]).timed(0, &parts, &[Asked { shader: "CustomShaderSoft", drawn: false, part, params: vec!["x1", "y1", "z1", "w1", "x2", "y2", "z2", "w2", "x3", "x9"] }]).remove(0);
    let moving = |moving| Some(Timed::Moving(moving));
    let passes = told(INI, Some(0));
    let drawn = INI.replace("cs = Soft.hlsl", "vs = Soft.hlsl").replace("dispatch = 1, 1, 1", "drawindexed = 3, 0, 0");
    assert_eq!((told(&drawn, Some(0)), told(&drawn, None)), (passes.clone(), passes.clone()));
    let both = INI.replace("dispatch = 1, 1, 1", "dispatch = 1, 1, 1\nx1 = time * 2\ndrawindexed = 3, 0, 0");
    let first = |drawn| Replays::of(&LOADER, &[&Program::read(&both)]).timed(0, &parts, &[Asked { shader: "CustomShaderSoft", drawn, part: Some(0), params: vec!["x1"] }]).remove(0).remove(0);
    assert_eq!((first(false), first(true)), (passes[0].clone(), moving(Moving::Clock { scale: 2.0, plus: 0.0 })));
    assert_eq!(passes, [
        moving(Moving::Clock { scale: 0.42, plus: 0.0 }),
        moving(Moving::Frames(1.0)),
        moving(Moving::Step { scale: 1.0, most: Some(0.1) }),
        moving(Moving::Clock { scale: 1.0, plus: 100.0 }),
        Some(Timed::Number(0.0)),
        None,
        None,
        None,
        None,
        None,
    ]);
}

#[test]
fn a_clock_that_meets_what_it_is_compared_with_soon_or_that_an_unfollowed_choice_moves_is_none() {
    let parts = BTreeMap::from([(String::from("TextureOverrideUpper"), 0)]);
    let told = |present: &str, sent: &str, keys: &str| {
        let ini = format!("[Constants]\nglobal $prev = 0\nglobal $dt = 0\nglobal $v = 0\nglobal $a = 1\nglobal $b = 1\nglobal $c = 1\n{keys}\n[Present]\n$dt = time - $prev\n$prev = time\nif $dt > 0.1\n    $dt = 0.1\nendif\n{present}\n[TextureOverrideUpper]\nhash = aa\nrun = CustomShaderSoft\ndrawindexed = 3, 0, 0\n[CustomShaderSoft]\ncs = Soft.hlsl\nx1 = {sent}\ndispatch = 1, 1, 1\n");
        Replays::of(&LOADER, &[&Program::read(&ini)]).timed(0, &parts, &[Asked { shader: "CustomShaderSoft", drawn: false, part: Some(0), params: vec!["x1"] }]).remove(0).remove(0)
    };
    let clock = |scale, plus| Some(Timed::Moving(Moving::Clock { scale, plus }));
    let grown = "$v = $v + $dt";
    let key = |name: &str, line: &str| format!("[Key{name}]\nkey = VK_{name}\ntype = cycle\n{line}\n");
    for (present, sent, keys, want) in [
        (grown, "$v", String::new(), clock(1.0, 0.0)),
        ("$v = $v + $dt\nif $v > 1000\n$v = $v - 1000\nendif", "$v", String::new(), clock(1.0, 0.0)),
        ("$v = $v + $dt\nif $v > 2\n$v = 0\nendif", "$v", String::new(), None),
        ("if $v < 1\n$v = $v + $dt * 0.5\nendif", "$v", String::new(), None),
        ("$v = $v + 1\nif $v >= 60\n$v = 0\nendif", "$v", String::new(), None),
        ("$v = $v + 1\nif $v > 1000000\n$v = 1\nendif", "$v", String::new(), Some(Timed::Moving(Moving::Frames(1.0)))),
        ("$v = $v + 5\nif $v == 5\n$v = 100\nendif", "$v", String::new(), None),
        ("if time > 5\n$v = 1\nendif", "$v", String::new(), None),
        ("$v = time % 10", "$v", String::new(), None),
        ("$v = time % 3600", "$v", String::new(), clock(1.0, 0.0)),
        ("", "(0 - time) % 10", String::new(), None),
        ("", "(0 - time) % 3600", String::new(), clock(-1.0, 0.0)),
        ("$v = $v + $dt\n$a = time // 60\nif $a >= 1\n$v = 0\nendif", "$v", String::new(), None),
        ("$v = $v + $dt\n$a = time // 3600\nif $a >= 1\n$v = 0\nendif", "$v", String::new(), clock(1.0, 0.0)),
        ("$v = $v + $dt\n$a = time * time\nif $a >= 9\n$v = 0\nendif", "$v", String::new(), None),
        ("$v = $v + $dt\nif $b == 1 && $c == 1\nelse\n$a = time * time\nendif\nif $a >= 9\n$v = 0\nendif", "$v", String::new(), clock(1.0, 0.0)),
        ("$v = $v + $dt", "$v\nif time > 60\nx1 = 0\nendif", String::new(), None),
        ("$v = $v + 1\nif $v > 100000\n$v = 0\nendif", "$v", String::new(), None),
        ("", "time % 10", String::new(), None),
        ("if $v == 0\n$v = $dt\nendif", "$v", String::new(), None),
        ("if $a == 1\n$v = time\n$a = 0\nendif", "$v", String::new(), None),
        ("if $a == 1\n$b = time\n$a = 0\nendif\n$v = time - $b", "$v", String::new(), clock(1.0, 0.0)),
        ("", "(time - 3605) % 600", String::new(), None),
        ("$v = $v + $dt\n$a = time\nif $a > 5\n$v = 0\nendif\n$a = 0", "$v", String::new(), None),
        ("$v = $v + $dt\n$a = time - 30\nif $a > 5\n$v = 0\nendif\n$a = $b * 2", "$v", String::new(), None),
        ("$v = $v + $dt\n$b = time\n$a = $b\nif $a > 5\n$v = 0\nendif\n$a = 0\n$b = 0", "$v", String::new(), None),
        ("$v = $v + $dt\n$a = 0\n$a = $dt\nif $a > 5\n$v = 0\nendif\n$a = 2\nif $a == 2\n$b = 3\nendif", "$v", String::new(), clock(1.0, 0.0)),
        ("$v = $v + $dt\nx7 = time\nif x7 > 5\n$v = 0\nendif", "$v", String::new(), None),
        ("", "time\nif x1 > 5\nx1 = 5\nendif", String::new(), None),
        ("y7 = $a\n$v = $v + $dt * y7", "$v", key("1", "$a = 1,2"), None),
        ("$v = $v + $dt * $a", "$v", key("1", "run = CommandListA") + "[CommandListA]\n$a = 1 - $a\n", None),
        ("if $a == 0 && $b == 0\nelse\n$v = $v + $dt\nendif", "$v", key("1", "$a = 1,0") + &key("2", "$b = 1,0"), None),
        ("$v = $v + $dt", "$v", key("1", "$a = 1,0") + &key("2", "$b = 1,0"), clock(1.0, 0.0)),
    ] {
        assert_eq!(told(present, sent, &keys), want, "{present} / {sent} / {keys}");
    }
}

#[test]
fn a_clock_more_keys_move_together_than_replays_are_kept_for_is_none() {
    let keyed = |keys: usize| {
        let each = |line: &dyn Fn(usize) -> String| (0..keys).map(line).collect::<String>();
        let ini = format!("[Constants]\nglobal $v = 0\n{}{}[Present]\n$v = time{}\n[TextureOverrideUpper]\nhash = aa\nrun = CustomShaderSoft\ndrawindexed = 3, 0, 0\n[CustomShaderSoft]\ncs = Soft.hlsl\nx1 = $v\ndispatch = 1, 1, 1\n", each(&|k| format!("global $k{k} = 1\n")), each(&|k| format!("[KeyK{k}]\nkey = {k}\ntype = cycle\n$k{k} = 0,1\n")), each(&|k| format!(" + 0 * $k{k}")));
        Replays::of(&LOADER, &[&Program::read(&ini)]).timed(0, &BTreeMap::new(), &[Asked { shader: "CustomShaderSoft", drawn: false, part: None, params: vec!["x1"] }]).remove(0).remove(0)
    };
    assert_eq!(keyed(2), Some(Timed::Moving(Moving::Clock { scale: 1.0, plus: 0.0 })));
    assert_eq!(keyed(12), None);
}
