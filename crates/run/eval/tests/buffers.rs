// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::fixture::LOADER;
use xxmi_eval::conditions;
use xxmi_program::{Program, Unmatched};
use xxmi_facts::Seen;
use xxmi_host::Scene;
use xxmi_kinds::{inputs, kinds};

use crate::conditions::line_of;

const PORT: &str = r"
[Constants]
global $pass = 0
global persist $ink = 1

[KeyInk]
key = VK_F5
type = cycle
$ink = 0,1

[TextureOverridePass1]
match_type = Buffer
match_usage = dynamic
match_byte_width = 64
match_bind_flags = constant_buffer
match_first_index = 0
match_index_count = 100
match_priority = 102
filter_index = 9944.1

[TextureOverridePass2]
match_type = Buffer
match_usage = dynamic
match_byte_width = 8192
match_bind_flags = constant_buffer
match_first_index = 0
match_index_count = 100
match_priority = 102
filter_index = 9944.2

[TextureOverridePass3]
match_type = Buffer
match_usage = dynamic
match_byte_width = 1024
match_bind_flags = constant_buffer
match_first_index = 0
match_index_count = 100
match_priority = 102
filter_index = 9944.3

[TextureOverrideComponent0]
hash = 12345678
match_first_index = 0
match_index_count = 100
run = CommandListPass
if $pass == 1
    ps-t3 = ResourceExtra
endif
if $pass == 3 && $ink == 1
    drawindexed = 99, 0, 0
else
    drawindexed = 100, 0, 0
endif

[CommandListPass]
if ps-cb1 == 9944.1
    $pass = 1
else if ps-cb1 == 9944.2
    $pass = 2
else if ps-cb1 == 9944.3
    $pass = 3
endif

[ResourceExtra]
";

fn never(source: &str, seen: Seen, lines: &[&str]) -> Vec<bool> {
    let program = Program::read(source).seeing(seen);
    let inputs = inputs(&kinds(&LOADER, &[&program]), &Scene::at_rest(&LOADER));
    let found = conditions(&program, &Scene::drawing(&LOADER, &program), &inputs);
    lines.iter().map(|line| found.at("TextureOverrideComponent0", line_of(source, line)).is_never()).collect()
}

#[test]
fn a_pixel_buffer_test_reads_the_tag_of_the_size_the_part_s_colour_pass_is_bound() {
    let read = |seen: Seen| never(PORT, seen, &["ps-t3 = ResourceExtra", "drawindexed = 99, 0, 0", "drawindexed = 100, 0, 0"]);
    let sized = |sizes: &[(u32, u32)]| Seen::default().sized(0, 100, sizes.iter().copied());
    assert_eq!(read(sized(&[(0, 256), (1, 64)])), [false, true, false], "pass 1");
    assert_eq!(read(sized(&[(1, 1024)])), [true, false, false], "pass 3");
    assert_eq!(read(sized(&[(1, 512)])), [true, true, false], "a size no tag asks reads 0");
    assert_eq!(read(Seen::default()), [false, false, false], "no facts");
    assert_eq!(read(sized(&[(0, 64)])), [false, false, false], "nothing declared at the register");
    assert_eq!(read(Seen::default().sized(0, 50, [(1, 64)])), [false, false, false], "another part's");
    assert_eq!(read(sized(&[(1, 64)]).sized(0, 100, [(1, 1024)])), [false, false, false], "two parts of the range that disagree");
    assert_eq!(read(sized(&[(1, 64)]).sized(0, 100, [(1, 64)])), [false, true, false], "two that agree");
    for other in ["vs-cb1", "ps-cb1->format"] {
        assert_eq!(never(&PORT.replace("ps-cb1", other), sized(&[(1, 64)]), &["drawindexed = 99, 0, 0"]), [false], "{other}");
    }
}

const HASHED: &str = r"
[TextureOverrideHashed]
hash = a394978d
filter_index = 98969

[TextureOverrideComponent0]
hash = 12345678
match_first_index = 0
match_index_count = 100
if ps-cb4 == 98969
    ps-t2 = ResourceA
endif
drawindexed = 100, 0, 0

[ResourceA]
";

#[test]
fn a_tag_by_hash_is_that_of_a_buffer_of_the_length_its_hash_gives_and_unknown_where_it_gives_none() {
    let sized = |bytes: u32| Seen::default().sized(0, 100, [(4, bytes)]);
    let seen = || sized(64);
    let not = HASHED.replace("ps-cb4 == 98969", "ps-cb4 != 98969");
    let reads = |bytes: u32| [HASHED, &not].map(|source| never(source, sized(bytes), &["ps-t2 = ResourceA"])[0]);
    assert_eq!([reads(64), reads(4096)], [[true, false], [false, true]]);
    assert_eq!(never(&HASHED.replace("a394978d", "d14bed8b"), seen(), &["ps-t2 = ResourceA"]), [false]);
    let typed = HASHED.replace("hash = a394978d\n", "match_type = Buffer\nmatch_byte_width = 128\n");
    assert_eq!(never(&typed, seen(), &["ps-t2 = ResourceA"]), [true]);
    let texture = HASHED.replace("hash = a394978d\n", "match_format = BC7_UNORM\n");
    assert_eq!(never(&texture, seen(), &["ps-t2 = ResourceA"]), [true], "a texture's tag");
}

#[test]
fn a_variable_set_under_a_pixel_buffer_test_no_import_answers_holds_one_of_the_numbers_its_arms_give() {
    let routed = "[Constants]\nglobal $route = 0\n[TextureOverrideHashed]\nhash = d14bed8b\nfilter_index = 98969\n\
[TextureOverrideComponent0]\nhash = 12345678\nmatch_first_index = 0\nmatch_index_count = 100\n$route = 0\n\
if ps-t0->format == 0\n    $route = 2\nelse if ps-cb4 != 98969\n    $route = 1\nendif\n\
if $route == 1\n    ps-t2 = ResourceA\nelse if $route == 2\n    ps-t3 = ResourceA\nendif\ndrawindexed = 100, 0, 0\n[ResourceA]\n";
    let seen = Seen::default().with(0, 100, [(0, 77)]).sized(0, 100, [(4, 64)]);
    assert_eq!(never(routed, seen, &["ps-t2 = ResourceA", "ps-t3 = ResourceA"]), [false, true]);
}

#[test]
fn a_size_no_tag_asks_is_named_with_the_sizes_they_ask() {
    let read = |bytes: u32| Program::read(PORT).seeing(Seen::default().sized(0, 100, [(1, bytes)])).unmatched(LOADER.tags());
    assert_eq!(read(512), [Unmatched { first: Some(0), count: Some(100), register: 1, bytes: 512, asked: vec![64, 1024, 8192] }]);
    assert_eq!(read(64), []);
}

#[test]
fn the_conditions_name_the_pixel_buffers_they_read() {
    let both = format!("{PORT}\n[CommandListMore]\nif ps-cb4 == 1 && vs-cb3 == 2 && ps-t0 == 3\n    $pass = 4\nendif\n");
    assert_eq!(Program::read(&both).buffers_read(), [1, 4]);
}
