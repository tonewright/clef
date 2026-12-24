// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeSet;

use xxmi_frameworks::WWMI;
use xxmi_ini::eval::load_set::Worked;
use xxmi_ini::eval::Seen;
use xxmi_world::{Asking, Silent};
use xxmi_ini::{read_together_beside, read_together_named};
use xxmi_syntax::link::Registry;

const SCOPED: &str = "namespace = sea
[Constants]
global persist $scope = 0
global persist $shade = 0
global persist $open = 0
global persist $wet = 0
global persist $dry = 0
global persist $mode = 0
global persist $tint = 0
global $in_rect = 0

[Present]
$in_rect = 0
if cursor_x * res_width >= 100
    $in_rect = 1
endif
if $in_rect == 1
    $scope = 1 - $scope
    $shade = 1 - $shade
    $open = 1 - $open
    $tint = 1 - $tint
endif

[KeyWet]
key = VK_F1
run = CommandListWet

[CommandListWet]
if $scope == 0 && $tint == 0 && $shade == 0 && $mode == 0
    $wet = 1 - $wet
endif

[KeyMode]
key = VK_F3
$mode = 1 - $mode

[KeyDry]
condition = $open == 1
key = VK_F2
$dry = 1 - $dry

[TextureOverrideComponent0]
hash = c4df4691
match_first_index = 0
match_index_count = 30
if $wet == 1
    drawindexed = 10, 0, 0
endif
if $shade == 1
    drawindexed = 10, 10, 0
endif
if $dry == 1
    drawindexed = 10, 20, 0
endif
";

#[test]
fn a_saved_menu_choice_a_key_reads_rests_only_where_every_draw_and_every_key_s_writes_stay_the_same() {
    let together = side_by_side::Hands::of(4).lend(|| read_together_beside(&WWMI, &[&Registry::default()], &[(r"Mods\Sea\mod.ini", SCOPED)], &[], &Seen::default(), &Default::default()));
    let read = |key: &str| -> BTreeSet<String> {
        let taken = &together.keys[0][key];
        taken.iter().flat_map(|t| std::iter::once(&t.guard).chain(t.groups.iter().flatten().map(|(when, _)| when))).flat_map(|c| c.variables()).map(|n| n.to_string()).collect()
    };
    assert_eq!(read("keywet"), BTreeSet::from([r"\sea\mode", r"\sea\shade", r"\sea\wet"].map(String::from)));
    assert!(read("keydry").contains(r"\sea\open"));
}

#[test]
fn a_copy_of_a_menu_choice_a_key_reads_rests_only_with_the_choice_it_copies() {
    let copied = SCOPED.replace("[KeyWet]", "[TextureOverrideHair]\nhash = 0badf00d\n$\\part\\scope = $scope\n\n[KeyWet]").replace("if $scope == 0 &&", "if $\\part\\scope == 0 &&").replace("if $dry == 1\n", "if $scope == 1\n    drawindexed = 10, 20, 0\nendif\nif $dry == 1\n");
    let part = "namespace = part\n[Constants]\nglobal persist $scope = 0\n";
    let together = read_together_beside(&WWMI, &[&Registry::default()], &[(r"Mods\Sea\mod.ini", &copied)], &[(r"Mods\Sea\Part\part.ini", part)], &Seen::default(), &Default::default());
    let taken = &together.keys[0]["keywet"];
    let read: BTreeSet<String> = taken.iter().flat_map(|t| std::iter::once(&t.guard).chain(t.groups.iter().flatten().map(|(when, _)| when))).flat_map(|c| c.variables()).map(|n| n.to_string()).collect();
    assert_eq!(read, BTreeSet::from([r"\sea\mode", r"\sea\scope", r"\sea\shade", r"\sea\wet"].map(String::from)));
}

#[test]
fn a_menu_choice_a_draw_reads_is_never_read_again_at_rest() {
    let runs = |ini: &str| {
        let worked = Worked::keeping();
        read_together_named(&WWMI, &[&Registry::default()], (&[(r"Mods\Sea\mod.ini", ini)], &[]), (&Asking::new(&Silent), &Default::default()), &|_, _| None, &worked, &Default::default());
        worked.runs()
    };
    assert_eq!(runs(SCOPED), runs(&SCOPED.replace(" && $shade == 0", "")));
}

#[test]
fn a_pass_a_guard_runs_is_read_as_composed_the_first_time_the_mod_is_worked_out() {
    let guarded = "[Constants]\nglobal persist $page = 0\nglobal $last = -1\n[KeyPage]\nkey = VK_F1\ntype = cycle\n$page = 0,1\n[TextureOverrideA]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 900\nhandling = skip\nif $last != $page\nps-t9 = ResourceA\nrun = CustomShaderTint\n$last = $page\nendif\nps-t3 = ref ResourceTinted\ndrawindexed = 3, 0, 0\n[CustomShaderTint]\nvs = Quad.hlsl\nps = Tint.hlsl\ntopology = triangle_strip\no0 = ResourceTinted\ndraw = 4, 0\n[ResourceTinted]\nwidth = 64\nheight = 64\nformat = R8G8B8A8_UNORM\n[ResourceA]\nfilename = A.dds\n";
    let worked = Worked::keeping();
    let read = read_together_named(&WWMI, &[&Registry::default()], (&[(r"Mods\Tint\mod.ini", guarded)], &[]), (&Asking::new(&Silent), &Default::default()), &|_, _| None, &worked, &Default::default());
    assert!(matches!(&read.draws[0].composed[..], [(_, Ok(_))]), "{:?} {:?}", read.draws[0].composed, read.draws[0].renders);
    assert_eq!(worked.runs(), 1);
}
