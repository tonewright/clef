// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{LayoutChange, LayoutOverride, Program};

#[test]
fn a_layout_override_counts_where_a_matched_section_runs_its_list() {
    let program = Program::read(
        "[TextureOverrideComponent0]\nhash = 46159a16\nrun = CommandListLayout\n\
         [CommandListLayout]\nvb4->ElementFormat(ATTRIBUTE, 3) = R16G16B16A16_UINT\nvb4->ElementOffset(ATTRIBUTE, $i) = 8.5\n\
         [CommandListUnused]\nvb4->ElementFormat(ATTRIBUTE, 4) = R16G16B16A16_UNORM\n",
    );
    let format = LayoutOverride {
        slot: 4,
        semantic: String::from("attribute"),
        index: Some(3),
        change: LayoutChange::Format(12),
        line: String::from("vb4->ElementFormat(ATTRIBUTE, 3) = R16G16B16A16_UINT"),
    };
    let offset = LayoutOverride {
        index: None,
        change: LayoutChange::Offset(None),
        line: String::from("vb4->ElementOffset(ATTRIBUTE, $i) = 8.5"),
        ..format.clone()
    };
    assert_eq!(program.layouts(), [&format, &offset]);
    let regex = Program::read("[ShaderRegexBlend]
shader_model = vs_5_0
if $x == 1
run = CommandListLayout
endif
[CommandListLayout]
vb4->ElementFormat(ATTRIBUTE, 3) = R16G16B16A16_UINT
");
    assert_eq!(regex.layouts(), [&format]);
    assert_eq!(regex.overrides().map(|(_, section)| section.name.as_str()).collect::<Vec<_>>(), ["shaderregexblend"]);
}

#[test]
fn a_namespaced_ini_reads_a_name_as_the_global_another_ini_of_its_namespace_declares() {
    let declares = "namespace = Mine\n[Constants]\nglobal persist $skin = 0\n";
    let reads = "namespace = Mine\n[TextureOverrideComponent0]\nif $skin == 1\n    drawindexed = 10, 0, 0\nendif\n";
    let programs = Program::read_beside(&[], &[("a.ini", declares), ("b.ini", reads)]);
    assert!(programs[1].index.slots.contains_key(r"\mine\skin"));
    assert_eq!(programs[1].declared_namespace(), Some("Mine"));
}

#[test]
fn a_sections_local_is_told_from_the_mods_variables() {
    let program = Program::read("[TextureOverrideSeen]\nhash = 01\nlocal $t\n$t = 1\n$g = $t\n");
    assert_eq!(program.index.names.iter().filter(|name| crate::is_local(name)).count(), 1);
}

#[test]
fn a_shader_parameter_set_around_a_filters_draw_is_sent_and_not_taken_for_the_filters_tag() {
    let program = Program::read("[Constants]\nx1 = 0\n[ShaderOverrideLit]\nhash = 9061d137d16120bc\nfilter_index = 1718.1\nx1 = 1\npost x1 = 0\n");
    let lit = program.sections.iter().find(|section| section.name == "shaderoverridelit").expect("the override");
    assert_eq!(lit.body.iter().filter(|stmt| matches!(stmt, crate::Stmt::Set { .. })).count(), 2);
}

#[test]
fn a_variable_starts_where_constants_leaves_it_after_its_first_declaration_and_is_told_by_its_name_in_any_namespace() {
    let program = Program::read("namespace = m
[Constants]
global $a = 2
global persist $b = 0.5
global $c
global $d = $a + 1
post $f = 5
$f = 3
global $f = 1
global $a = 9
[Present]
$e = 7
");
    assert_eq!(["a", "b", "c", "d", "e", "f"].map(|name| program.declared(name)), [Some(2.0), Some(0.5), Some(0.0), None, None, Some(5.0)]);
    assert_eq!((program.declared(r"\m\a"), program.declared(r"\n\a")), (Some(2.0), None));
    assert_eq!(program.starts().iter().map(|&(_, number)| number).collect::<Vec<_>>(), [2.0, 0.5, 0.0, 5.0]);
}

#[test]
fn a_draw_whose_count_or_first_index_a_variable_gives_keeps_it_as_an_expression() {
    let ranged = ["drawindexed = $n, 0, 0", "drawindexed = 30, 0, 0", "draw = $n, 0", "draw = 30, 0"].map(|line| Program::read(&format!("[Constants]\nglobal $n = 3\n[CommandListDraw]\n{line}\n")).index.ranged.len());
    assert_eq!(ranged, [1, 0, 1, 0]);
}

#[test]
fn an_ini_param_read_reads_the_slot_its_line_writes() {
    let program = Program::read("[Present]\nx87 = 1\nif x87 == 1 && y87 == 0\n    $a = 1\nendif\n");
    let atom = |name: &str| program.index.atoms.iter().position(|atom| atom == name).expect("read");
    let parameters = program.index.parameters();
    assert_eq!([parameters[atom("x87")], parameters[atom("y87")]], [program.index.slots.get("\u{2}x87").copied(), None]);
    assert_eq!(program.index.slots.keys().filter_map(|name| crate::parameter_of(name)).collect::<Vec<_>>(), ["x87"]);
}

#[test]
fn a_colour_target_s_format_is_a_sighting_and_no_other_register_read_is() {
    let program = Program::read("[TextureOverrideBody]\nhash = 01\nif o0->format == 10 && ps-t0->format == 10 && o0 == 1\n    drawindexed = 3, 0, 0\nendif\n");
    let sighted: Vec<&str> = program.index.atoms.iter().zip(&program.index.sighted).filter(|(_, sighted)| **sighted).map(|(atom, _)| atom.as_str()).collect();
    assert_eq!(sighted, ["o0->format"], "{:?}", program.index.atoms);
}

#[test]
fn a_target_past_the_first_is_bound_or_null_by_its_own_part_s_facts() {
    let program = Program::read("").seeing(xxmi_facts::Seen::default().targeted(0, 3, [(0, 10), (1, 24), (7, 0)]));
    let read = ["o1@0,3", "o7@0,3", "o4@0,3", "o7@3,6", "o7", "ps-t7@0,3"].map(|name| program.target_atom(name));
    assert_eq!(read, [Some(Program::BOUND_TARGET), Some(0.0), None, None, None, None]);
}

#[test]
fn a_shared_variable_starts_where_the_last_line_of_any_ini_leaves_it_and_a_post_one_runs_after_the_others() {
    let declared = |inis: [&str; 2]| {
        let programs = inis.map(Program::read);
        crate::declared(&programs.each_ref())[r"\p\x"]
    };
    let own = |lines: &str| format!("namespace = p\n[Constants]\nglobal $x = 1\n{lines}");
    let sets = "[Constants]\n$\\p\\x = 7\n";
    assert_eq!([declared([sets, &own("")]), declared([sets, &own("$x = 3\n")]), declared([&own("$x = 3\n"), sets]), declared([&own("post $x = 3\n"), sets])], [7.0, 3.0, 7.0, 3.0]);
}

#[test]
fn a_cycle_steps_as_many_positions_as_the_longest_list_it_states_whatever_the_list_holds() {
    let stepped = |lines: &str| {
        let program = Program::read(&format!("[KeyK]\nkey = K\ntype = cycle\n$b = 1,2\n{lines}\n"));
        (program.keys()[0].positions(), program.keys()[0].glides)
    };
    assert_eq!(["", "$a = 0,1,q,3", "transition = 0,0,0", "transition = 0,5", "transition = 0,0x64", "release_transition = 5"].map(stepped), [(2, false), (4, false), (3, false), (2, true), (2, true), (2, false)]);
}

#[test]
fn a_key_glides_by_the_whole_milliseconds_its_time_comes_to_and_as_it_is_let_go_only_where_it_is() {
    let glides = |kind: &str, line: &str| Program::read(&format!("[KeyK]\nkey = K\ntype = {kind}\n$a = 1\n{line}\n")).keys()[0].glides;
    assert_eq!(["transition = 2 * 100", "transition = 0.5", "release_transition = 5"].map(|line| glides("activate", line)), [true, false, false]);
    assert_eq!(["hold", "toggle"].map(|kind| glides(kind, "release_transition = 5")), [true, true]);
}

#[test]
fn of_two_spellings_of_what_a_key_sets_the_last_counts_and_of_two_lines_spelled_alike_the_first() {
    let set = |lines: &str| Program::read(&format!("namespace = n\n[Constants]\nglobal $a = 0\n[KeyK]\nkey = K\n{lines}\n")).keys()[0].lists.iter().map(|(_, values)| values[0]).collect::<Vec<_>>();
    assert_eq!(["x = 1\nx0 = 2", "$a = 1\n$\\n\\a = 2", "$a = 1\n$a = 2", "x = 1\nx0 = 2\nx = 3"].map(set), [[2.0], [2.0], [1.0], [1.0]]);
}

#[test]
fn a_key_s_condition_is_read_to_the_length_the_loader_holds_and_a_cycle_s_whole() {
    let read = |kind: &str| {
        let program = Program::read(&format!("[KeyK]\nkey = K\ntype = {kind}\n$a = 1\ncondition = $b == 1{} && $c == 5\n", " ".repeat(260)));
        program.index.names.iter().any(|name| name == "c")
    };
    assert_eq!([read("hold"), read("cycle")], [false, true]);
}

#[test]
fn a_draw_s_overrides_run_by_priority_then_by_name_and_only_those_after_the_part_follow_it() {
    let part = "[TextureOverrideM]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 30\nmatch_priority = 2\n";
    let followed = |name: &str, priority: &str| {
        let program = Program::read(&format!("{part}[TextureOverride{name}]\nhash = AA\n{priority}\ndrawindexed = auto\n"));
        !program.index.followed().is_empty()
    };
    assert_eq!([followed("A", "match_priority = 3"), followed("Z", "match_priority = 1"), followed("Z", "")], [true, false, false]);
    assert_eq!([followed("A", "match_priority = 2"), followed("Z", "match_priority = 2")], [false, true]);
}

#[test]
fn a_run_reaches_the_first_loaded_of_the_sections_registered_by_one_name() {
    let [part, list] = ["namespace = m\n[Present]\nrun = CommandListX\n", "namespace = m\n[CommandListX]\n$a = 1\n"].map(Program::read);
    let reached = |programs: [&Program; 3], from: usize| crate::reaching(&programs)[from].reached().collect::<Vec<_>>();
    assert_eq!([reached([&part, &list, &list], 0), reached([&list, &list, &part], 2)], [[1], [0]]);
}
