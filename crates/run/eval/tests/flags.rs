// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_logic::Condition;

use crate::conditions::{line_of, run};

const FLAG: &str = r"
[Constants]
global $layout = 0

[TextureOverrideBody]
hash = 12345678
match_first_index = 0
match_index_count = 3
run = CommandListPrepare
if $layout == 1
    drawindexed = 1, 0, 0
elif $layout == 2
    drawindexed = 2, 0, 0
endif

[TextureOverrideHair]
hash = 12345678
match_first_index = 3
match_index_count = 3
if $layout == 2
    drawindexed = 4, 0, 0
endif

[CommandListPrepare]
$layout = 0
if vs-cb3 == 10
    $layout = 1
    run = CustomShaderMask
    ResourceCopy = copy ResourceRows
    ps-cb4 = ref ResourceCopy
endif

[CustomShaderMask]
cs = Mask.hlsl
cs-u0 = ref ResourceRows
dispatch = 1, 1, 1

[ResourceRows]
[ResourceCopy]
";

fn at(source: &str, entry: &str, draw: u32) -> Condition {
    run(&[source])[0].at(entry, line_of(source, &format!("drawindexed = {draw}, 0, 0")))
}

fn drawn(source: &str) -> [bool; 2] {
    [1, 2].map(|draw| at(source, "TextureOverrideBody", draw) != Condition::never())
}

#[test]
fn a_flag_set_beside_a_pass_feeding_the_game_s_constants_is_one_of_the_numbers_its_draw_gave_it_until_that_draw_ends() {
    for test in ["vs-cb3 == 10", "o0->format == 10", "vs-cb3 == 10 && o0->format == 10"] {
        let source = FLAG.replace("vs-cb3 == 10", test);
        assert_eq!(drawn(&source), [true, false], "{test}");
        assert_eq!(at(&source, "TextureOverrideHair", 4), Condition::always(), "{test}");
    }
    for (said, by) in [("ps-cb4 = ref ResourceCopy", "vs-cb4 = ref ResourceCopy"), ("    ResourceCopy = copy ResourceRows\n", "")] {
        assert_eq!(drawn(&FLAG.replace(said, by)), [true, true], "{by}");
    }
}
