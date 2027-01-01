// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::fixture::LOADER;
use xxmi_host::{filters::entry_sets_in, Scene};
use xxmi_program::{hash_tags, Program};
use xxmi_facts::Seen;
use xxmi_logic::expr::Value;

use crate::pass::{bound, seen_sheets, told_runs};

const FEWER: &str = "
[TextureOverrideComponent0]
hash = 12345678
match_first_index = 0
match_index_count = 100
if ps-t0 == 4.5
    ps-t2 = ResourceA
else
    ps-t2 = ResourceB
    ps-t3 = ResourceC
endif
drawindexed = 100, 0, 0
[ResourceA]
[ResourceB]
[ResourceC]
";

fn reads(filters: &str) -> &'static str {
    let more = FEWER.replace("    ps-t2 = ResourceA\nelse\n    ps-t2 = ResourceB\n    ps-t3 = ResourceC\n", "    ps-t2 = ResourceA\n    ps-t3 = ResourceC\nelse\n    ps-t2 = ResourceB\n");
    let bc7 = [(0, 98)];
    let (fewer, more) = (seen_sheets(&format!("{filters}{FEWER}"), &bc7), seen_sheets(&format!("{filters}{more}"), &bc7));
    let (a, ac, b, bc) = (bound(&[("ps-t2", "resourcea")]), bound(&[("ps-t2", "resourcea"), ("ps-t3", "resourcec")]), bound(&[("ps-t2", "resourceb")]), bound(&[("ps-t2", "resourceb"), ("ps-t3", "resourcec")]));
    match (fewer == a, fewer == bc, more == ac, more == b) {
        (true, _, true, _) => "settled",
        (_, true, true, _) => "open",
        (_, true, _, true) => "zero",
        _ => "unknown",
    }
}

#[test]
fn a_filter_tag_reads_settled_open_or_not_as_its_keys_and_the_part_s_formats_say() {
    let one = |keys: &str| format!("[TextureOverrideF]\n{keys}\nfilter_index = 4.5\n");
    let cases = [
        (one("match_format = 98"), "settled"),
        (one("match_type = Texture2D\nmatch_format = BC7_UNORM"), "settled"),
        (one("match_format = BC7_UNORM\n$变量x = 1"), "settled"),
        (one("match_format = BC7_UNORM\nmatch_height = >63"), "open"),
        (one("match_format = BC7_TYPELESS_X"), "open"),
        (one("match_format = BC7_UNORM\nmatch_bind_flags = render_target"), "open"),
        (one("match_format = BC7_UNORM\nmatch_bind_flags = constant_buffer"), "zero"),
        (one("match_format = BC7_UNORM\nmatch_first_index = >0"), "open"),
        (one("match_type = Buffer\nmatch_format = BC7_UNORM"), "zero"),
        (one("match_format = BC3_UNORM"), "zero"),
        (one("match_first_index = 0
match_index_count = 50
match_format = BC7_UNORM"), "zero"),
        (one("hash = zz12\nmatch_format = BC7_UNORM"), "zero"),
        (one("match_priority = 5"), "zero"),
        (format!("[TextureOverrideHigh]\nmatch_priority = 9\nmatch_format = BC7_UNORM\nmatch_mips = >1\nfilter_index = 9.5\n{}", one("match_format = BC7_UNORM")), "open"),
        (format!("[TextureOverrideHigh]\nmatch_priority = 9\nmatch_format = BC7_UNORM\nfilter_index = 9.5\n{}", one("match_format = BC7_UNORM")), "zero"),
        (format!("[TextureOverrideTie]\nmatch_format = BC7_UNORM\nmatch_mips = >1\nfilter_index = 9.5\n{}", one("match_format = BC7_UNORM")), "unknown"),
    ];
    for (filters, read) in cases {
        assert_eq!(reads(&filters), read, "{filters}");
    }
}

#[test]
fn a_ranged_section_s_test_reads_the_tag_of_the_texture_its_register_holds() {
    let source = format!("[TextureOverrideF]\nmatch_format = BC7_UNORM\nfilter_index = 4.5\n{FEWER}");
    let read = |seen: Seen| {
        let program = Program::read(&source).seeing(seen);
        let sets = entry_sets_in(&program, &Scene::drawing(&LOADER, &program), &program);
        (program.textures_read(), sets.iter().map(|set| set.first().copied()).collect::<Vec<_>>())
    };
    let seen = Seen::default().with(0, 100, [(0, 98)]);
    assert_eq!(read(seen.clone()), (vec![0], vec![Some(Value::Num(4.5))]));
    assert_eq!(read(seen.at(0, 100, [(0, 77)])), (vec![0], vec![Some(Value::Num(0.0))]));
}

#[test]
fn a_tag_by_hash_reads_where_the_game_binds_that_texture_not_where_it_binds_another_or_binds_it_elsewhere_or_nowhere_and_stays_unknown_where_nothing_says() {
    let tag = "[TextureOverrideF]
hash = 9f722603
filter_index = 4.5
";
    let format = "[TextureOverrideG]
match_format = BC7_UNORM
filter_index = 7.5
";
    let read = |source: &str, seen: Seen| {
        let program = Program::read(&format!("{source}{FEWER}")).seeing(seen);
        entry_sets_in(&program, &Scene::drawing(&LOADER, &program), &program)[0][0]
    };
    let seen = Seen::default().with(0, 100, [(0, 98), (1, 98)]);
    let here = |bound: bool| seen.clone().textured((0, 100), 0, 0x9f72_2603, bound);
    assert_eq!(read(tag, here(true)), Value::Num(4.5));
    assert_eq!(read(tag, here(false)), Value::Num(0.0));
    assert_eq!(read(&format!("{tag}{format}"), here(true)), Value::Num(4.5));
    assert_eq!(read(&format!("{tag}{format}"), here(false)), Value::Num(7.5));
    assert_eq!(read(tag, here(true).at(0, 100, [(0, 77)])), Value::Unknown);
    assert_eq!(read(tag, here(false).at(0, 100, [(0, 77)])), Value::Num(0.0));
    assert_eq!(read(tag, here(false).textured((0, 100), 1, 0x9f72_2603, true).at(0, 100, [(0, 77)])), Value::Unknown);
    assert_eq!(read(tag, seen.clone()), Value::Unknown);
    assert_eq!(read(tag, seen.clone().textured((0, 100), 1, 0x9f72_2603, true)), Value::Num(0.0));
    assert_eq!(read(tag, seen.clone().untextured((0, 100), 0x9f72_2603)), Value::Num(0.0));
    let shifted = |register: u32| Seen::default().with(0, 100, [(0, 0), (1, 98)]).textured((0, 100), register, 0x9f72_2603, true);
    assert_eq!([shifted(0), shifted(1)].map(|seen| read(tag, seen)), [Value::Num(4.5), Value::Num(0.0)]);
    assert_eq!([shifted(0), shifted(1)].map(|seen| read(&format!("{tag}{format}"), seen)), [Value::Num(4.5), Value::Num(0.0)], "a tag the ini tests nothing by leaves no doubt");
    let tested_at = |register: u32| {
        let more = format!("[CommandListMore]\nif ps-t{register} == 7.5\n    ps-t2 = ResourceA\nendif\n");
        let program = Program::read(&format!("{tag}{format}{FEWER}{more}")).seeing(shifted(1));
        entry_sets_in(&program, &Scene::drawing(&LOADER, &program), &program)[0][0]
    };
    assert_eq!([0, 1].map(tested_at), [Value::Unknown, Value::Num(0.0)], "a register is in doubt by what it is compared with itself");
    let open = |test: &str| {
        let program = Program::read(&format!("{tag}{format}{FEWER}[CommandListMore]\nif {test}\n    ps-t2 = ResourceA\nendif\n")).seeing(shifted(1));
        entry_sets_in(&program, &Scene::drawing(&LOADER, &program), &program)[0][0]
    };
    assert_eq!(["ps-t0", "ps-t0 > 1", "ps-t0 == $want", "ps-t1 > 1"].map(open), [Value::Unknown, Value::Unknown, Value::Unknown, Value::Num(0.0)], "a tag read by more than a number it equals is in doubt");
    assert_eq!(read(&format!("{tag}[TextureOverrideH]
hash = 11111111
filter_index = 4.5
"), here(true)), Value::Unknown);
    assert_eq!(hash_tags(&format!("{tag}{format}{FEWER}")), [0x9f72_2603].into());
}

#[test]
fn a_tag_by_hash_is_tested_at_each_texture_register_read_by_its_value_where_a_condition_compares_one_with_it() {
    let tested = |filter: &str, condition: &str| Program::read(&format!("[TextureOverrideF]\nhash = 9f722603\nfilter_index = {filter}\n[TextureOverrideComponent0]\nhash = 12345678\nmatch_first_index = 0\nmatch_index_count = 100\nif {condition}\ndrawindexed = 100, 0, 0\nendif\n")).tags_tested();
    assert_eq!(tested("4.5", "ps-t6 == 4.5 || ps-t7 == 7.5"), [(0x9f72_2603, 6), (0x9f72_2603, 7)].into());
    assert_eq!(tested("4.5", "ps-t6 == 4.5 && ps-t7->format == DXGI_FORMAT_BC7_UNORM"), [(0x9f72_2603, 6)].into());
    assert!(tested("5.5", "ps-t6 == 4.5").is_empty() && Program::read(MARKED).tags_tested().is_empty());
}

const MARKED: &str = "
[Constants]
global $a = 1
global $b = 1
global $c = 1

[TextureOverrideMark]
hash = f02baf77
filter_index = 3381.7777

[TextureOverrideComponent0]
hash = 12345678
match_first_index = 0
match_index_count = 100
vb0 = ResourceOther
ResourceGame = ref vs-cb4
if vs-cb4 == 3381.7777
    drawindexed = 100, 0, 0
else
    drawindexed = 50, 0, 0
endif
[ResourceGame]
[ResourceMerged]
[ResourceOther]
";

#[test]
fn the_bone_mark_holds_while_the_games_bones_are_bound_where_it_is_tested() {
    let never = |source: &str| {
        let found = crate::conditions::run(&[source]).remove(0);
        ["drawindexed = 100, 0, 0", "drawindexed = 50, 0, 0"].map(|line| found.at("TextureOverrideComponent0", crate::conditions::line_of(source, line)).is_never())
    };
    assert_eq!(never(MARKED), [false, true]);
    assert_eq!(never(&MARKED.replace("ResourceGame = ref vs-cb4", "vs-cb4 = ResourceMerged")), [false, false]);
    assert_eq!(never(&MARKED.replace("ResourceGame = ref vs-cb4", "ResourceGame = ref vs-cb4\nvs-cb4 = ResourceMerged\nvs-cb4 = ref ResourceGame")), [false, true]);
    assert_eq!(never(&MARKED.replace("f02baf77", "d14bed8b")), [false, false]);
    assert_eq!(never(&format!("[TextureOverrideAgain]\nhash = f02baf77\nfilter_index = 1.5\n{MARKED}")), [false, false]);
}

fn slotted(registers: u32) -> String {
    let found = [("$tn", "4.5", "Normal"), ("$td", "5.5", "Diffuse")];
    let mut out = String::from("[Constants]\nglobal $tn = 99\nglobal $td = 99\n[TextureOverrideN]\nhash = 9f722603\nfilter_index = 4.5\n[TextureOverrideD]\nhash = 11112222\nfilter_index = 5.5\n[CommandListFind]\n$tn = 99\n$td = 99\n");
    for at in 0..registers {
        out += &format!("if ps-t{at} == 4.5\n    $tn = {at}\nelif ps-t{at} == 5.5\n    $td = {at}\nendif\n");
    }
    out += "[CommandListBind]\n";
    for (slot, _, sheet) in found {
        for at in 0..registers {
            out += &format!("{} {slot} == {at}\n    ps-t{at} = Resource{sheet}\n", if at == 0 { "if" } else { "elif" });
        }
        out += "endif\n";
    }
    out + "[TextureOverrideComponent0]\nhash = 12345678\nmatch_first_index = 0\nmatch_index_count = 100\nrun = CommandListFind\nrun = CommandListBind\ndrawindexed = 100, 0, 0\n[ResourceNormal]\n[ResourceDiffuse]\n"
}

#[test]
fn a_sheet_bound_at_the_slot_found_by_the_hash_it_holds_is_bound_there_alone() {
    let seen = Seen::default().with(0, 100, [(0, 98), (1, 0), (2, 98), (3, 98)]).textured((0, 100), 0, 0x9f72_2603, true).textured((0, 100), 2, 0x1111_2222, true);
    let sheets: Vec<_> = told_runs(&LOADER, &slotted(6), seen).into_iter().map(|(_, bound)| bound).collect();
    assert_eq!(sheets, bound(&[("ps-t0", "resourcenormal"), ("ps-t2", "resourcediffuse")]));
}
