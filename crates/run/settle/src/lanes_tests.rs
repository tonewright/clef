// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_framework_table::fixture::LOADER;
use xxmi_program::Program;

use super::{Lane, Replayed, Replays};

fn lanes(framework: &xxmi_framework_table::Framework, programs: &[&Program], home: usize, pass: &str, parts: (&BTreeMap<String, u32>, &[u32]), params: &[(&str, Option<&str>)]) -> Vec<Replayed> {
    Replays::of(framework, programs).lanes(home, pass, parts, params)
}

const INI: &str = r"
[Constants]
global $seen = 0
global $ready = 0
global $ran = 0
global $any = 0
global $reset = 1
global $missed = 1
global $flip = 0
global $a = 0
global $b = 0
global $c = 0
global $d = 0
global $z = 0

[Present]
$ready = $seen
$seen = 0
if $any == 0
    $reset = 1
endif
if $ran == 0
    $missed = 1
endif
$any = 0
$ran = 0
if $flip == 0
    $flip = 1
else
    $flip = 0
endif

[TextureOverrideLower]
hash = bb
$seen = 1
$any = 1
$a = 1

[TextureOverrideUpper]
hash = aa
run = CustomShaderSoft
$ran = 1
$reset = 0
$missed = 0
$any = 1
$b = 1

[TextureOverrideHands]
hash = cc
$any = 1
$c = 1
$z = 1

[TextureOverrideFeet]
hash = dd
$any = 1
$d = 1

[CustomShaderSoft]
cs = Soft.hlsl
x1 = $ready
y1 = $reset
z1 = $flip
w1 = 2
x2 = $a + $b + $c + $d
y2 = $missed
z2 = $a
x3 = $c + $d
y3 = $ready + $z * 0
dispatch = 1, 1, 1
";

#[test]
fn a_pass_parameter_is_before_the_parts_drawn_the_frame_before_fresh_after_a_frame_without_the_body_steady_or_else_moving() {
    let program = Program::read(INI);
    let parts = [("TextureOverrideUpper", 0), ("TextureOverrideLower", 1), ("TextureOverrideHands", 2), ("TextureOverrideFeet", 3)];
    let parts: BTreeMap<String, u32> = parts.iter().map(|&(name, id)| (name.to_string(), id)).collect();
    let read = lanes(&LOADER, &[&program], 0, "CustomShaderSoft", (&parts, &[0]), &["x1", "y1", "z1", "w1", "x2", "y2", "z2", "x3", "y3"].map(|name| (name, None)));
    let (before, fresh) = (Replayed::Lane(Lane::Before(vec![1])), Replayed::Lane(Lane::Fresh));
    assert_eq!(read, [before.clone(), fresh, Replayed::Moving, Replayed::Steady, Replayed::Moving, Replayed::Moving, Replayed::Steady, Replayed::Steady, before]);
}

#[test]
fn a_parameter_a_list_of_another_ini_sets_is_read_as_one_the_pass_s_own_ini_sets() {
    let parts: BTreeMap<String, u32> = [("TextureOverrideUpper", 0), ("TextureOverrideLower", 1)].iter().map(|&(name, id)| (name.to_string(), id)).collect();
    let mine = "namespace = Mine\n[Constants]\nglobal $seen = 0\nglobal $back = 0\n[Present]\n$back = $seen\n$seen = 0\n[TextureOverrideLower]\nhash = bb\n$seen = 1\n[TextureOverrideUpper]\nhash = aa\n{own}run = CommandList\\Theirs\\Set\nrun = CustomShaderSoft\n[CustomShaderSoft]\ncs = Soft.hlsl\ndispatch = 1, 1, 1\n";
    let read = |own: &str, set: &str| {
        let programs = [Program::read(&mine.replace("{own}", own)), Program::read(&format!("namespace = Theirs\n[CommandListSet]\n{set}\n"))];
        lanes(&LOADER, &programs.iter().collect::<Vec<_>>(), 0, "CustomShaderSoft", (&parts, &[0]), &[("x1", None)])
    };
    assert_eq!([read("", "x1 = $\\Mine\\back"), read("x1 = $back\n", "x1 = 4")], [[Replayed::Lane(Lane::Before(vec![1]))], [Replayed::Steady]]);
}

const HEARD: &str = r"
[Constants]
global $k = 0

[TextureOverrideUpper]
hash = aa
run = CustomShaderSoft
run = CustomShaderOther

[TextureOverrideLower]
hash = bb
$k = 1
run = CustomShaderSoft

[CustomShaderSoft]
cs = Soft.hlsl
x1 = 2 + $k * 0
y1 = x1 + $k * 0
if x1 == 2
    dispatch = 1, 1, 1
endif

[CustomShaderOther]
cs = Other.hlsl
x1 = 7
dispatch = 1, 1, 1
";

#[test]
fn a_pass_is_heard_at_its_own_dispatches_an_if_s_among_them_its_runs_in_a_frame_joined_and_its_parameters_read_by_name() {
    let program = Program::read(HEARD);
    let parts: BTreeMap<String, u32> = [("TextureOverrideUpper", 0), ("TextureOverrideLower", 1)].iter().map(|&(name, id)| (name.to_string(), id)).collect();
    assert_eq!(lanes(&LOADER, &[&program], 0, "CustomShaderSoft", (&parts, &[0, 1]), &[("x1", None), ("y1", None)]), [Replayed::Steady, Replayed::Steady]);
}

const LATCHED: &str = r"
[Constants]
global persist $x = 0
global $other_x = 1
global $form = 0
global $draw = 0

[KeyX]
key = VK_F1
type = cycle
$x = 0,1

[Present]
if $x > 1
    $x = 0
endif

[TextureOverrideUpper]
hash = aa
if o0->format == 10
    $form = 1
endif
if $form == 1
    $draw = $other_x
else
    $draw = $x
endif
run = CustomShaderSoft

[CustomShaderSoft]
cs = Soft.hlsl
x1 = $draw
dispatch = 1, 1, 1
";

#[test]
fn a_parameter_the_loader_model_reads_as_a_variable_no_part_s_draw_writes_is_steady_though_what_copies_it_is_written_each_frame() {
    let program = Program::read(LATCHED);
    let parts = BTreeMap::from([(String::from("TextureOverrideUpper"), 0)]);
    let read = |read_as: Option<&str>| lanes(&LOADER, &[&program], 0, "CustomShaderSoft", (&parts, &[0]), &[("x1", read_as)]);
    assert_eq!([read(None), read(Some("x")), read(Some("form"))], [[Replayed::Moving], [Replayed::Steady], [Replayed::Moving]]);
}
