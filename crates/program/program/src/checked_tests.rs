// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::Program;

const CHECKED: &str = r"
[Constants]
global $map = 0
global $active = 0
global $calc = 0
global $tone = 0
global $hue = 0
global $shown = 0

[KeyMap]
key = m
condition = $active == 1
type = cycle
$active = 0,1

[Present]
post $shown = $tone

[TextureOverrideBody]
hash = 11111111
match_first_index = 0
$map = 0
$calc = 0
$tone = 0
$hue = 0
checktextureoverride = ps-t0
if $map == 1 && $calc == 2 && $tone == 1 && $hue == 1
    ps-t0 = ref ResourceHair
endif
drawindexed = 30, 0, 0

[TextureOverrideArms]
hash = 11111111
match_first_index = 30
checktextureoverride = ps-t0
drawindexed = 30, 30, 0

[TextureOverrideSecond]
hash = bbbbbbbb
match_priority = -1
$map = 1

[TextureOverrideFirst]
hash = bbbbbbbb
match_first_index = 30
$map = 1

[TextureOverrideAlpha]
hash = aaaaaaaa
$map = 1
$active = 1
$tone = 1
$hue = 1
if $map == 1
    $calc = $map * 2
endif

[TextureOverrideScoped]
hash = 22222222
match_first_index = 0
$map = 1

[TextureOverrideOwn]
hash = 55555555
if $active == 1
    ResourceSaved = ref ResourceHair
endif

[TextureOverrideLibrary]
hash = 66666666
Resource\RabbitFX\Diffuse = ref ResourceHair

[TextureOverrideIdle]
hash = 77777777
$calc = 1

[TextureOverrideReader]
hash = 12121212
if $active == 1
    run = CommandListRead
endif

[CommandListRead]
if $hue == 1
    ps-t5 = ref ResourceHair
endif

[TextureOverrideComponent0]
hash = 88888888
$active = 1

[TextureOverrideBuffer]
hash = 33333333
run = CommandListBuffer

[CommandListBuffer]
if $active == 1
    ib = ResourceIndex
endif

[TextureOverrideRole]
hash = 44444444
this = ResourceHair

[ResourceHair]
filename = hair.dds

[ResourceSaved]

[ResourceIndex]
filename = index.buf
";

fn named(program: &Program, sections: &[usize]) -> Vec<String> {
    sections.iter().map(|&at| program.sections[at].name.clone()).collect()
}

fn slot(program: &Program, name: &str) -> usize {
    program.index.names.iter().position(|had| had == name).unwrap()
}

fn decides(program: &Program, name: &str) -> bool {
    program.checks.decides(slot(program, name))
}

#[test]
fn a_hash_the_mods_own_draw_buffer_or_component_matches_names_no_texture() {
    let program = Program::read(CHECKED);
    let mut geometry: Vec<&str> = program.geometry_hashes().into_iter().collect();
    geometry.sort_unstable();
    assert_eq!(geometry, ["11111111", "33333333", "88888888"]);
    assert_eq!(program.checks.named(), [0x2222_2222, 0x5555_5555, 0x7777_7777, 0xaaaa_aaaa, 0xbbbb_bbbb]);
}

#[test]
fn a_check_runs_the_sections_its_draws_range_admits_by_priority_then_name() {
    let program = Program::read(CHECKED);
    let admitted = |entry| program.checks.admitted(&program, entry).into_iter().map(|(identity, sections)| (identity, named(&program, &sections))).collect::<Vec<_>>();
    let own = |names: &[&str]| names.iter().map(|name| format!("textureoverride{name}")).collect::<Vec<_>>();
    assert_eq!(admitted(Some((Some(0), None))), [(5, own(&["second"])), (4, own(&["alpha"])), (2, own(&["own"])), (1, own(&["scoped"]))]);
    assert_eq!(admitted(Some((Some(30), None))), [(5, own(&["second", "first"])), (4, own(&["alpha"])), (2, own(&["own"]))]);
    assert_eq!(admitted(None), [(5, own(&["second"])), (4, own(&["alpha"])), (2, own(&["own"]))]);
}

#[test]
fn a_check_decides_only_what_its_own_draw_clears_and_reads_and_nothing_computes() {
    let program = Program::read(CHECKED);
    assert_eq!(["map", "active", "calc", "tone", "hue"].map(|name| decides(&program, name)), [true, false, false, false, false]);
    assert!(program.checks.elsewhere(slot(&program, "active")) && !program.checks.elsewhere(slot(&program, "map")));
    let called = Program::read(&(CHECKED.replace("$map = 1\n", "run = CommandListMap\n") + "[CommandListMap]\n$map = 1\n"));
    assert!(decides(&called, "map"));
    let probed = Program::read(&(CHECKED.replace("checktextureoverride = ps-t0\nif $map", "run = CommandListProbe\nif $map") + "[CommandListProbe]\ncheckTextureOverride = ps-t0\n"));
    assert!(decides(&probed, "map"));
}

#[test]
fn an_ini_that_checks_nothing_leaves_every_variable_it_touches_to_detection() {
    let unchecked = Program::read("[TextureOverrideAlpha]\nhash = aaaaaaaa\n$seen = 1\n");
    assert!(unchecked.checks.is_empty() && unchecked.checks.elsewhere(slot(&unchecked, "seen")));
    let nested = CHECKED.replace("checktextureoverride = ps-t0\nif $map", "if $active == 0\n    checktextureoverride = ps-t0\nendif\nif $map").replace("checktextureoverride = ps-t0\ndrawindexed", "drawindexed");
    assert!(decides(&Program::read(&nested), "map"));
}

fn deep(n: usize, last: &str) -> String {
    (1..n).map(|k| format!("[CommandListDeep{k}]\nrun = CommandListDeep{}\n", k + 1)).collect::<String>() + &format!("[CommandListDeep{n}]\n{last}\n")
}

const BODY: &str = "[TextureOverrideBody]\nhash = 11111111\n$map = 0\ncheckTextureOverride = ps-t0\nif $map == 1\n    ps-t0 = ref ResourceHair\nendif\ndrawindexed = 3, 0, 0\n\n[TextureOverrideAlpha]\nhash = aaaaaaaa\n$map = 1\n\n[ResourceHair]\nfilename = hair.dds\n";

#[test]
fn a_run_deeper_than_the_loader_follows_is_never_read() {
    for (n, read) in [(16, true), (17, false)] {
        let set = Program::read(&format!("{BODY}[TextureOverrideSet]\nhash = 99999999\nrun = CommandListDeep1\n{}", deep(n, "$deep = 1")));
        let drawn = Program::read(&format!("[TextureOverrideDrawn]\nhash = 99999999\nrun = CommandListDeep1\n{}", deep(n, "drawindexed = 3, 0, 0")));
        let probed = Program::read(&(BODY.replace("checkTextureOverride = ps-t0\n", "run = CommandListDeep1\n") + &deep(n, "checkTextureOverride = ps-t0")));
        let watched = Program::read(&format!("{BODY}[TextureOverrideWatch]\nhash = 12121212\nrun = CommandListDeep1\n{}", deep(n, "if $map == 1\n    ps-t5 = ref ResourceHair\nendif")));
        assert_eq!([set.checks.named().contains(&0x9999_9999), drawn.geometry_hashes().contains("99999999"), decides(&probed, "map"), !decides(&watched, "map")], [read; 4], "{n} deep");
    }
}
