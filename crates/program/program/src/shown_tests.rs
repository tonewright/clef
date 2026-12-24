// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::Program;

const SHOWN: &str = "[Constants]\nglobal $object_detected = 0\n[Present]\nif $object_detected\n    post $object_detected = 0\nendif\n\
[TextureOverrideComponent0]\nhash = 11111111\nmatch_first_index = 0\n$object_detected = 1\ndrawindexed = 3, 0, 0\n\
[TextureOverrideTexture0]\nhash = 2222AAAA\nif $object_detected\n    this = ResourceTexture0\nendif\n\
[ResourceTexture0]\nfilename = a.dds\n";

fn shown(ini: &str) -> Vec<String> {
    Program::read(ini).shown_only().into_iter().collect()
}

#[test]
fn a_swap_is_shown_only_where_every_bind_of_it_needs_its_own_draws_on_screen() {
    let unset = SHOWN.replace("$object_detected = 1\n", "");
    let absent = SHOWN.replace("if $object_detected\n", "if $object_detected == 0\n");
    let bare = SHOWN.replace("endif\n[Resource", "endif\nthis = ResourceTexture0\n[Resource");
    let listed = SHOWN.replace("    this = ResourceTexture0\n", "    run = CommandListBind\n") + "[CommandListBind]\nthis = ResourceTexture0\n";
    let negated = SHOWN.replace("if $object_detected\n", "if -$object_detected\n");
    let twice = format!("{SHOWN}[TextureOverrideTexture0Again]\nhash = 2222aaaa\nthis = ResourceTexture0\n");
    let kept = SHOWN.replace("post $object_detected = 0\n", "");
    let by_texture = SHOWN.replace("endif\n[Resource", "endif\n$object_detected = 1\n[Resource");
    let other = SHOWN.replace("if $object_detected\n", "if $\\other\\object_detected\n");
    let one = || vec![String::from("2222aaaa")];
    let cases = [&SHOWN.to_string(), &unset, &absent, &bare, &listed, &negated, &twice, &kept, &by_texture, &other].map(|ini| shown(ini));
    assert_eq!(cases, [one(), vec![], vec![], vec![], one(), one(), vec![], vec![], vec![], vec![]]);
}
