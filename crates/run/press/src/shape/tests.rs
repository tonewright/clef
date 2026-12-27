// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_program::{Program, DEPTH};

use super::{entered, key_shapes};

#[test]
fn two_inis_alike_but_for_their_names_shape_alike_and_a_chord_reads_in_any_order_and_case() {
    let one = Program::read("[KeyHair]\nkey = no_alt VK_UP\ntype = cycle\ncondition = $object_detected == 1\n$hair = 0,1\n$hat = 1,0\n");
    let two = Program::read("[KeyHair]\nkey = UP NO_ALT\ntype = cycle\ncondition = $object_detected == 1\n$hair = 0,1\n$hat = 1,0\n");
    let three = Program::read("[KeyHair]\nkey = no_alt VK_UP\ntype = cycle\ncondition = $object_detected == 1\n$hair = 0,1\n$hat = 1,1\n");
    let four = Program::read("[KeyHair]\nkey = no_alt VK_DOWN\ntype = cycle\ncondition = $object_detected == 1\n$hair = 0,1\n$hat = 1,0\n");
    assert_eq!(key_shapes(&one), key_shapes(&two));
    assert_ne!(key_shapes(&one)[0].text, key_shapes(&three)[0].text);
    assert_ne!(key_shapes(&one)[0].text, key_shapes(&four)[0].text);
}

#[test]
fn a_key_running_a_list_another_ini_holds_is_spelled_with_the_list_it_names() {
    let runs = |list: &str| key_shapes(&Program::read(&format!("[KeyHair]\nkey = 1\nrun = CommandList\\Theirs\\{list}\n")))[0].text.clone();
    assert_ne!(runs("Hair"), runs("Hat"));
}

#[test]
fn a_section_the_frame_enters_is_spelled_with_the_match_it_runs_at() {
    let source = "[TextureOverrideA]\nhash = AAAA000\nmatch_first_index = 0\n$object_detected = 1\n\n[TextureOverrideB]\nhash = bbbb0000\nhash = cccc0000\n$object_detected = 1\n\n[Present]\npost $object_detected = 0\n";
    let entered = entered(&Program::read(source), &|_| true);
    let events: Vec<&str> = entered.iter().map(|e| e.event.as_str()).collect();
    assert_eq!(events, ["hash=0aaaa000;match_first_index=0", "hash=bbbb0000", "present"]);
    assert_eq!(entered[0].whole, "hash=0aaaa000");
    assert_eq!((entered[0].shape.vars.as_slice(), entered[0].shape.writes.as_slice()), (&[String::from("object_detected")][..], &[0][..]));
    assert_eq!(entered[0].shape, entered[1].shape);
}

#[test]
fn a_shader_regex_the_frame_enters_is_spelled_with_its_model_and_pattern_and_one_without_is_never_entered() {
    let events = |model: &str, pattern: &str| {
        let source = format!("[ShaderRegexTint]\nshader_model = {model}\n$tint = 1\n{pattern}");
        entered(&Program::read(&source), &|_| true).into_iter().map(|e| e.event).collect::<Vec<_>>()
    };
    let one = events("ps_5_0", "[ShaderRegexTint.Pattern]\ndcl_resource_texture2d t0\n");
    assert_eq!(one.len(), 1);
    assert_ne!(one, events("ps_5_0", "[ShaderRegexTint.Pattern]\ndcl_resource_texture2d t1\n"));
    assert_ne!(one, events("vs_5_0", "[ShaderRegexTint.Pattern]\ndcl_resource_texture2d t0\n"));
    assert_eq!(one, events("ps_5_0", "[ShaderRegexTint.Pattern]\n; the sheet\n\ndcl_resource_texture2d t0\n"));
    assert!(events("ps_5_0", "").is_empty());
}

fn spelled(source: &str, variable: &str) -> Vec<String> {
    entered(&Program::read(source), &|name| name == variable).into_iter().map(|e| e.shape.text).collect()
}

fn chain(depth: usize, value: &str) -> String {
    let lists: String = (1..depth).map(|n| format!("[CommandList{n}]\nrun = CommandList{}\n\n", n + 1)).collect();
    format!("[TextureOverrideA]\nhash = aaaa0000\nrun = CommandList1\n\n{lists}[CommandList{depth}]\n$x = {value}\n")
}

#[test]
fn a_variable_a_section_writes_through_its_lists_is_entered_once_and_spelled_with_what_they_write_of_it() {
    let source = |value: &str| format!("[TextureOverrideA]\nhash = aaaa0000\n$x = 1\nrun = CommandListSet\n\n[CommandListSet]\n$x = {value}\n$y = 3\n$z = 4\n");
    assert_eq!(spelled(&source("2"), "x").len(), 1);
    assert_ne!(spelled(&source("2"), "x"), spelled(&source("5"), "x"));
    assert_eq!(spelled(&source("2"), "z").len(), 1);
    assert_eq!(entered(&Program::read(&source("2")), &|name| name == "x")[0].shape.vars, ["x"]);
}

#[test]
fn a_list_that_runs_itself_is_spelled_to_an_end() {
    let source = "[TextureOverrideA]\nhash = aaaa0000\nrun = CommandListLoop\n\n[CommandListLoop]\n$x = 1\nrun = CommandListLoop\n\n[KeyLoop]\nkey = 1\nrun = CommandListLoop\n";
    assert_eq!(spelled(source, "x").len(), 1);
    assert_eq!(key_shapes(&Program::read(source)).len(), 1);
}

#[test]
fn a_write_as_many_lists_deep_as_a_run_follows_is_spelled_and_one_deeper_is_not() {
    assert_ne!(spelled(&chain(DEPTH, "1"), "x"), spelled(&chain(DEPTH, "2"), "x"));
    assert!(spelled(&chain(DEPTH + 1, "1"), "x").is_empty());
}

#[test]
fn a_negated_value_is_spelled_with_its_operator() {
    let source = |value: &str| format!("[TextureOverrideA]\nhash = aaaa0000\n$x = {value}\n");
    assert_ne!(spelled(&source("-$y"), "x"), spelled(&source("!$y"), "x"));
}

#[test]
fn a_list_that_writes_nothing_of_a_variable_is_left_out_of_its_spelling_however_deep_or_looping() {
    let alone = spelled("[TextureOverrideA]\nhash = aaaa0000\n$x = 0\n", "x");
    let other = "[TextureOverrideA]\nhash = aaaa0000\n$x = 0\nrun = CommandListOther\n\n[CommandListOther]\n$y = 1\n";
    let looping = "[TextureOverrideA]\nhash = aaaa0000\n$x = 0\nrun = CommandListLoop\n\n[CommandListLoop]\n$y = 1\nrun = CommandListLoop\n";
    let deep = chain(DEPTH + 1, "1").replacen("run = CommandList1", "$x = 0\nrun = CommandList1", 1);
    assert_eq!(spelled(other, "x"), alone);
    assert_eq!(spelled(looping, "x"), alone);
    assert_eq!(spelled(&deep, "x"), alone);
}
