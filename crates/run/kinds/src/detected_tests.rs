// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::fixture::RING;

use super::tests::{named, of};
use super::Kind;

const FLAG: &str = r"
[Constants]
global $breakcheck = 0
global persist $hat = 0
global $shape = 0
global persist $style = 0
global $styled = 0

[KeyHat]
key = VK_F1
type = cycle
$hat = 0,1

[Present]
post $breakcheck = 0
post $styled = 0

[TextureOverrideBreak]
hash = b222ae08
$breakcheck = 1
if $style == 1
    $styled = 1
endif
this = ResourceBreak

[TextureOverrideComponent0]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 3
if $hat == 0
    $shape = 1
endif
drawindexed = 3, 0, 0

[ResourceBreak]
filename = b.dds
";

#[test]
fn a_number_an_override_sets_and_the_frame_clears_is_detected_and_one_a_switch_decides_there_is_not() {
    let found = of(&[FLAG]);
    let flag = named(&found, "breakcheck");
    assert_eq!((flag.kind, flag.through_drawing), (Kind::Detected, true));
    assert_ne!(named(&found, "shape").kind, Kind::Detected);
    assert_ne!(named(&found, "styled").kind, Kind::Detected);
}

#[test]
fn a_number_any_override_sets_and_the_frame_clears_is_detected() {
    let found = of(&[r"
[Constants]
global $drawn = 0
global $bound = 0
global $seen = 0

[Present]
post $drawn = 0
post $bound = 0
post $seen = 0

[TextureOverrideComponent0]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 3
$drawn = 1
drawindexed = 3, 0, 0

[TextureOverrideFace]
hash = dddddddd
$bound = 1
ps-t0 = ResourceFace

[ShaderOverrideSeen]
hash = 0123456789abcdef
$seen = 1
ps-t0 = ResourceFace

[ResourceFace]
filename = f.dds
"]);
    assert_eq!(["drawn", "bound", "seen"].map(|v| named(&found, v).kind), [Kind::Detected; 3]);
}

const PASSES: &str = r"
[Constants]
global $lit = 0
global $rim = 0
global $edge = 0

[ShaderOverrideLit]
hash = 9061d137d16120bc
filter_index = 1718.1
$lit = 1
$rim = 1
post $lit = 0
post $rim = 0

[ShaderRegexLit]
shader_model = ps_5_0
filter_index = 1718.1
$lit = 1
post $lit = 0

[ShaderOverrideEdge]
hash = 0fbe7ebba08cd1b0
filter_index = 94715
$edge = 1
post $edge = 0

[Present]
post $edge = 0

[TextureOverrideComponent0]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 3
if $lit == 1 || $rim == 1 || $edge == 1
    drawindexed = 3, 0, 0
endif
";

#[test]
fn a_number_every_section_of_a_shader_filter_sets_for_its_draw_alone_is_that_filter_s_test_and_no_switch() {
    let found = of(&[PASSES]);
    let lit = named(&found, "lit");
    assert_eq!((lit.kind, lit.visible), (Kind::Constant, false));
    assert_eq!(named(&found, "rim").kind, Kind::Detected);
    assert_eq!(named(&found, "edge").kind, Kind::Detected);
}

#[test]
fn a_flag_the_loaders_own_detection_decides_is_detected() {
    let found = of(&[RING]);
    let flag = named(&found, r"\ring\ultactive");
    assert_eq!((flag.kind, flag.through_drawing), (Kind::Detected, true));
    assert_ne!(named(&found, r"\ring\object_detected").kind, Kind::Detected);
}

const PATCHED: &str = r"
[Constants]
global $ready = 0
global $both = 0
global $hashed = 0
global $keyed = 0

[ShaderRegexTwoSided]
shader_model = ps_5_0
$ready = 1
$both = 1
$keyed = 1

[ShaderOverrideBody]
hash = 0123456789abcdef
$hashed = 1

[KeyHashed]
key = VK_F2
type = cycle
$keyed = 0,1

[TextureOverrideSeen]
hash = aaaaaaaa
if $hashed == 0
    $both = 2
endif

[TextureOverrideComponent0]
hash = bbbbbbbb
match_first_index = 0
match_index_count = 3
if $ready == 1 || $both == 1 || $hashed == 1 || $keyed == 1
    drawindexed = 3, 0, 0
endif
";

#[test]
fn a_flag_only_a_shader_regex_sets_is_patched_and_one_a_shader_override_a_key_or_another_section_sets_too_is_not() {
    let found = of(&[PATCHED]);
    let ready = named(&found, "ready");
    assert_eq!((ready.kind, ready.patched), (Kind::Detected, true));
    assert!(!named(&found, "both").patched);
    assert!(!named(&found, "hashed").patched);
    assert!(!named(&found, "keyed").patched);
}

const FORMS: &str = r"
[Constants]
global persist $form = 1
global $shown = 0

[TextureOverrideForm]
hash = 703ef664
$shown = 8
$form = 2

[Present]
if $shown > 0
    $shown = $shown - 1
endif
if $shown <= 0
    $form = 1
endif

[TextureOverrideComponent0]
hash = bbbbbbbb
match_first_index = 0
match_index_count = 3
$pass = 0
if $form == 2
    local $p = 1
    if ps-t0->format == 98
        $pass = 1
        ps-t0 = ResourceA
    endif
    $tint = 1
    $only = 1
elif $form == 3
    local $p = 1
    if ps-t0->format == 98
        $pass = 1
        ps-t0 = ResourceC
    endif
    $tint = 3
else
    local $p = 1
    if ps-t0->format == 98
        $pass = 1
        ps-t0 = ResourceB
    endif
    $tint = 2
endif
if $p == 1
    $through = 1
endif
if $form == 2
    ps-t1 = ResourceA
    $early = 1
else
    ps-t1 = ResourceB
    $early = 1
endif
if $form == 2
    if ps-t0->format == 61
        $hue = 1
    endif
    $late = 1
else
    if ps-t0->format == 61
        $hue = 2
    endif
    $late = 1
endif
if $form == 2
    post $after = 1
else
    $after = 1
endif
if $form == 2
    run = CommandListA
    $ran = 1
else
    run = CommandListB
    $ran = 1
endif
if $form == 2
    $lone = 1
elif $form == 3
    $lone = 1
endif
if $form == 2
    $shade = 1
else
    $shade = 2
endif
if $form == 2
    if ps-t0->format == 61
        $tone = 1
    endif
else
    if ps-t0->format == 62
        $tone = 1
    endif
endif
if $form == 2
    if ps-t0->format == 61
        $fall = 1
    else
        $fall = 1
    endif
    if ps-t0->format == 61
        $more = 1
    endif
else
    if ps-t0->format == 61
        $fall = 1
    elif ps-t0->format == 62
        $fall = 1
    endif
    if ps-t0->format == 61
        $more = 1
    elif ps-t0->format == 62
        $more = 1
    endif
endif
if $form == 2
    run = CommandListA
    ps-t2 = ResourceA
    $went = 1
else
    run = CommandListA
    ps-t2 = ResourceA
    $went = 1
endif
drawindexed = 3, 0, 0

[CommandListA]
$a = 1

[CommandListB]
$b = 1

[ResourceA]
filename = a.dds

[ResourceB]
filename = b.dds

[ResourceC]
filename = c.dds
";

#[test]
fn a_number_every_arm_of_a_test_of_something_detected_writes_alike_is_not_detected() {
    let found = of(&[FORMS]);
    assert_eq!(["pass", "through", "went"].map(|v| named(&found, v).kind), [Kind::Derived; 3]);
    let detected = ["tint", "only", "early", "hue", "late", "after", "ran", "lone", "shade", "tone", "fall", "more"];
    assert_eq!(detected.map(|v| named(&found, v).kind), [Kind::Detected; 12]);
}

const CHECKED: &str = r"
namespace = alpha

[Constants]
global $map = 0

[TextureOverrideBody]
hash = 11111111
match_first_index = 0
$map = 0
checktextureoverride = ps-t0
if $map == 1
    ps-t0 = ref ResourceHair
endif
drawindexed = 30, 0, 0

[TextureOverrideDiffuse]
hash = aaaaaaaa
$map = 1

[ResourceHair]
filename = hair.dds
";

#[test]
fn a_number_a_check_decides_for_its_own_draw_is_no_switch_until_another_ini_reads_it() {
    assert_ne!(named(&of(&[CHECKED]), r"\alpha\map").kind, Kind::Detected);
    let reader = r"
[TextureOverrideOther]
hash = bbbbbbbb
if $\alpha\map == 1
    ps-t1 = ref ResourceOther
endif

[ResourceOther]
filename = other.dds
";
    assert_eq!(named(&of(&[CHECKED, reader]), r"\alpha\map").kind, Kind::Detected);
}

#[test]
fn a_number_the_frame_sets_two_ways_under_what_it_moves_and_no_switch_decides_is_framed_and_so_is_its_copy() {
    let found = of(&[r"
[Constants]
global $ready = 0
global $saw = 0
global $streak = 0
global $copied = 0
global $once = 0
global persist $kept = 0
global $hovered = 0
global $above = 0
global $chosen = 0
global persist $hat = 0

[KeyHat]
key = 1
type = cycle
$hat = 0,1

[Present]
local $seen = $saw
$saw = 0
$ready = 0
$kept = 0
$hovered = 0
$above = $streak > 1
if $seen
    $once = 1
    $kept = 1
    $above = 1
    $streak = $streak + 1
    if $streak >= 2
        $ready = 1
    endif
    if cursor_x > 400
        $hovered = 1
    endif
else
    $streak = 0
endif
$once = 1
$copied = $ready
$chosen = 0
if $hat == 1
    $chosen = 1
endif
$above = 0

[TextureOverrideBody]
hash = 12345678
if ps-t0->format == 99
    $saw = 1
endif
drawindexed = 3, 0, 0
"]);
    let framed = |name: &str| named(&found, name).framed;
    assert_eq!(["ready", "copied"].map(framed), [true; 2]);
    assert_eq!(["once", "kept", "hovered", "above", "chosen", "streak"].map(framed), [false; 6]);
}

#[test]
fn a_flag_set_only_under_a_test_looks_answer_apart_is_not_detected_and_one_set_elsewhere_too_or_under_one_they_answer_alike_is() {
    let source = r"
[Constants]
global $told = 0
global $listed = 0
global $both = 0
global $alike = 0

[Present]
post $alike = 0
post $told = 0
post $listed = 0
post $both = 0

[TextureOverrideBody]
hash = 12345678
match_first_index = 0
match_index_count = 100
if ps-t7->format == 99
    $told = 1
    run = CommandListTold
endif
if ps-t7->format == 98
    $alike = 1
endif
$both = 1
drawindexed = 100, 0, 0

[CommandListTold]
$listed = 1
$both = 1
";
    let bound = |format| Some(xxmi_facts::Bound::Is { format: Some(format), width: 64, height: 64 });
    let told = xxmi_facts::Seen::default().bound(0, 100, [(7, 77)]).looked("@look", [0.0, 7.0]).looks_bind(0, 100, 7, [bound(77), bound(99)]);
    let detected = |program: &xxmi_program::Program| {
        let found = super::kinds(&xxmi_framework_table::fixture::LOADER, &[program]);
        ["told", "listed", "both", "alike"].map(|name| named(&found, name).kind == Kind::Detected)
    };
    let read = xxmi_program::Program::read(source);
    assert_eq!(detected(&read), [true; 4]);
    assert_eq!(detected(&read.seeing(told)), [false, false, true, true]);
}
