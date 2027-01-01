// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_frameworks::WWMI;
use xxmi_facts::Seen;
use xxmi_ini::read_together_beside;
use xxmi_kinds::Kind;
use xxmi_syntax::link::Registry;

const WATCHER: &str = r"
namespace = Mod1

[Constants]
global $active
global $swapvar2 = 0
global $FRA1 = 0
global $FRA2 = 0
global $C_S = 0
global $DT = 0.0
global $DTR = 0.9
global $other = 0

[TextureOverrideA1]
hash = 4e4dc18e
if $active == 1
    $FRA1 = 1
endif

[TextureOverrideA2]
hash = 6b2be47e
if $active == 1
    $FRA2 = 1
endif

[TextureOverrideNoise]
hash = 11111111
$other = 1

[Present]
post $active = 0
post $FRA1 = 0
post $FRA2 = 0
post $other = 0

if $FRA1 == 1 && $FRA2 == 1
    if $C_S == 0
        $C_S = 1
        $DT = time + $DTR
        $swapvar2 = 0
    else
        if time >= $DT
            $swapvar2 = 2
        else
            $swapvar2 = 0
        endif
    endif
else if $FRA1 == 1 && $FRA2 == 0
    $swapvar2 = 1
else if $FRA2 == 1 && $FRA1 == 0
    $swapvar2 = 0
    $C_S = 0
    $DT = 0.0
endif

[TextureOverridePosition]
hash = 89d30421
$active = 1
";

#[test]
fn a_variable_the_meshes_on_screen_decide_settles_to_a_value_for_each_set_of_the_hashes_it_depends_on() {
    let together = read_together_beside(&WWMI, &[&Registry::default()], &[(r"Mods\A\mod1.ini", WATCHER)], &[], &Seen::default(), &Default::default());
    let found = |name: &str| together.variables.iter().find(|v| v.name.ends_with(name)).unwrap();
    let swap = found("swapvar2");
    assert_eq!(swap.kind, Kind::Detected);
    let sighted = swap.sighted.as_ref().unwrap();
    assert_eq!(sighted.hashes, ["4e4dc18e", "6b2be47e", "89d30421"]);
    let at = |seen: &[&str]| sighted.at(&sighted.hashes.iter().map(|h| seen.contains(&h.as_str())).collect::<Vec<_>>());
    assert_eq!(at(&["89d30421", "6b2be47e"]), Some(0.0));
    assert_eq!(at(&["89d30421", "4e4dc18e"]), Some(1.0));
    assert_eq!(at(&["4e4dc18e"]), Some(0.0));
    assert_eq!(at(&[]), Some(0.0));
    let other = found("other").sighted.as_ref().unwrap();
    assert_eq!((other.hashes.as_slice(), other.values.as_slice()), (["11111111".to_string()].as_slice(), [Some(0.0), Some(1.0)].as_slice()));
}

#[test]
fn a_variable_a_key_also_decides_is_left_to_the_key_and_one_among_many_watched_hashes_is_still_read() {
    let mut text = String::from("[Constants]\nglobal persist $auto = 1\nglobal $seen = 0\nglobal $gated = 0\n\n[KeyAuto]\nkey = VK_F1\ntype = cycle\n$auto = 0,1\n\n[TextureOverrideSeen]\nhash = aaaa0001\n$seen = 1\n\n[TextureOverrideGated]\nhash = aaaa0002\nif $auto == 1\n    $gated = 1\nendif\n");
    for at in 0..12 {
        text.push_str(&format!("\n[TextureOverrideNoise{at}]\nhash = bbbb{at:04x}\n$noise{at} = 1\n"));
    }
    let together = read_together_beside(&WWMI, &[&Registry::default()], &[(r"Mods\A\mod1.ini", &text)], &[], &Seen::default(), &Default::default());
    let found = |name: &str| together.variables.iter().find(|v| v.name.ends_with(name)).unwrap();
    assert_eq!(found("seen").sighted.as_ref().map(|s| s.hashes.clone()), Some(vec!["aaaa0001".to_string()]));
    assert_eq!((found("gated").kind, found("gated").sighted.clone()), (Kind::Detected, None));
}

#[test]
fn in_a_mod_that_counts_frames_a_variable_the_meshes_decide_is_read_and_one_the_count_decides_or_no_mesh_moves_is_not() {
    let text = "[Constants]\nglobal $seen = 0\nglobal $late = 0\nglobal $same = 0\nglobal $ticks = 0\n\n[TextureOverrideSeen]\nhash = aaaa0001\n$seen = 1\n\n[TextureOverrideLate]\nhash = aaaa0002\nif $ticks > 100\n    $late = 1\nendif\n\n[TextureOverrideSame]\nhash = aaaa0003\n$same = 0\n\n[Present]\npost $seen = 0\npost $late = 0\npost $same = 0\n$ticks = $ticks + 1\n";
    let together = read_together_beside(&WWMI, &[&Registry::default()], &[(r"Mods\A\mod1.ini", text)], &[], &Seen::default(), &Default::default());
    let found = |name: &str| together.variables.iter().find(|v| v.name.ends_with(name)).unwrap();
    assert_eq!(found("seen").sighted.as_ref().map(|s| (s.hashes.clone(), s.values.clone())), Some((vec!["aaaa0001".to_string()], vec![Some(0.0), Some(1.0)])));
    assert_eq!(["seen", "late", "same"].map(|name| found(name).kind), [Kind::Detected; 3]);
    assert_eq!(["late", "same"].map(|name| found(name).sighted.clone()), [None, None]);
}

#[test]
fn a_key_that_decides_a_variable_leaves_it_to_the_key_though_the_count_decides_it_with_every_mesh_drawn() {
    let text = "[Constants]\nglobal persist $auto = 1\nglobal $gated = 0\nglobal $ticks = 0\n\n[KeyAuto]\nkey = VK_F1\ntype = cycle\n$auto = 0,1\n\n[TextureOverrideGated]\nhash = aaaa0002\nif $auto == 1\n    $gated = 1\nendif\n\n[TextureOverrideLate]\nhash = aaaa0003\nif $ticks > 100\n    $gated = 2\nendif\n\n[Present]\npost $gated = 0\n$ticks = $ticks + 1\n";
    let together = read_together_beside(&WWMI, &[&Registry::default()], &[(r"Mods\A\mod1.ini", text)], &[], &Seen::default(), &Default::default());
    let gated = together.variables.iter().find(|v| v.name.ends_with("gated")).unwrap();
    assert_eq!((gated.kind, gated.sighted.clone()), (Kind::Detected, None));
}

#[test]
fn a_variable_a_mesh_sets_by_what_a_resource_holds_is_read_with_the_lines_that_fill_it_run() {
    let text = "[Constants]\nglobal $seen = 0\n\n[ResourceHeld]\ntype = Buffer\ndata = 1.0\n\n[TextureOverrideSeen]\nhash = aaaa0001\nResourceHeld = null\nif ResourceHeld === null\n    $seen = 1\nelse\n    $seen = 2\nendif\n\n[Present]\npost $seen = 0\n";
    let together = read_together_beside(&WWMI, &[&Registry::default()], &[(r"Mods\A\mod1.ini", text)], &[], &Seen::default(), &Default::default());
    let seen = together.variables.iter().find(|v| v.name.ends_with("seen")).unwrap();
    assert_eq!(seen.sighted.as_ref().map(|s| s.values.clone()), Some(vec![Some(0.0), Some(1.0)]));
}
