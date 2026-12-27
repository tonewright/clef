// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_facts::Seen;
use xxmi_ini::read_together_beside;
use xxmi_logic::{Compare, Condition};
use xxmi_frameworks::WWMI;
use xxmi_syntax::link::Registry;

const MENU: &str = "namespace = ui\n[Constants]\nglobal persist $value_15 = 1\nglobal persist $value_19 = 1\n\n[KeyClick]\nkey = VK_LBUTTON\nrun = CommandListClicked\n\n[CommandListClicked]\nif cursor_x > 10\n    $value_15 = 1 - $value_15\nendif\nif cursor_x > 20\n    $value_19 = 1 - $value_19\nendif\n\n[Present]\n$\\anim\\key_a = $value_15\n$\\anim\\key1 = $value_19\n";

const ANIMATED: &str = r"namespace = anim
[Constants]
global $frame = 1
global persist $speed = 0.5
global $frame_value = 0
global $key_a = 1
global $key1 = 0
global $key_c = 1

[Present]
post $key_c = $key_c - 1
if $key_a == 0
    $frame = 0
else
    if $key1 == 0
        if $frame > 1 && $key_c > 0
            if $frame_value >= 1
                $frame = $frame - 1
                $frame_value = 0
            endif
        else if $key_c <= 0 && $frame <= 60
            if $frame_value >= 1
                $frame = $frame + 1
                $frame_value = 0
            endif
        endif
    endif
    if $key1 == 1
        if $frame <= 60 && $key_c > 0
            if $frame_value >= 1
                $frame = $frame + 1
                $frame_value = 0
            endif
        else if $key_c <= 0 && $frame > 1
            if $frame_value >= 1
                $frame = $frame - 1
                $frame_value = 0
            endif
        endif
    endif
    if $frame_value < 1
        $frame_value = $frame_value + $speed
    endif
endif

[TextureOverrideUltHair]
hash = f0c34a19
$key_c = 2

[TextureOverrideComponent3]
hash = c4df4691
match_first_index = 0
match_index_count = 30
if $frame == 1
    drawindexed = 10, 0, 0
endif
if $frame == 2
    drawindexed = 10, 10, 0
endif
if $frame < 44
    drawindexed = 10, 20, 0
endif
";

#[test]
fn an_animation_counter_draws_only_the_frame_it_rests_at() {
    let together = read_together_beside(&WWMI, &[&Registry::default()], &[("Mods\\A\\mod.ini", ANIMATED)], &[("Mods\\A\\UI\\ui.ini", MENU)], &Seen::default(), &Default::default());
    let said: Vec<&Condition> = together.draws[0].calls.iter().map(|c| &c.condition).collect();
    assert_eq!(said, [&Condition::term(r"\ui\value_15", Compare::Ne, 0), &Condition::never(), &Condition::always()]);
    assert_eq!(framed("$frame = (time * $fps % ($last - $first + 1) + $first) // 1"), [false, true, false], "every frame of a clock was drawn at once, or none");
    for drawn_as_told in ["$frame = time - $since < 10", "$frame = time * $fps // 1", "$frame = time * $fps % $stepped // 1", "if $stepped == 1\n    $frame = time * $fps % 30 // 1\nendif"] {
        assert_eq!(framed(drawn_as_told), [true; 3], "{drawn_as_told}");
    }
}

fn framed(clock: &str) -> Vec<bool> {
    let ini = format!("[Constants]\nglobal $fps = 20\nglobal $first = 1\nglobal $last = 29\nglobal $frame = 0\nglobal $since = 0\nglobal $stepped = 3\n\n[KeyStep]\nkey = 9\ntype = cycle\n$stepped = 1,3\n\n[KeySince]\nkey = 8\nrun = CommandListSince\n\n[CommandListSince]\n$since = time\n\n[Present]\n{clock}\n\n[TextureOverrideComponent0]\nhash = c4df4691\nmatch_first_index = 0\nmatch_index_count = 30\nif $frame == 0\n    drawindexed = 10, 0, 0\nelif $frame == 1\n    drawindexed = 10, 10, 0\nelif $frame == 29\n    drawindexed = 10, 20, 0\nendif\n");
    let together = read_together_beside(&WWMI, &[&Registry::default()], &[("Mods\\A\\mod.ini", &ini)], &[], &Seen::default(), &Default::default());
    together.draws[0].calls.iter().map(|c| c.condition != Condition::never()).collect()
}
