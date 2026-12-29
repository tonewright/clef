// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::given;

use given::{document, list_with, recognised, statements, statements_with, Declared};
use xxmi_syntax::statement::{run_phase, unphased, Phase, Refusal, Statement};
use xxmi_syntax::{Optimistic, Referent};

const NOTHING: Declared = Declared { variables: &[], locked: &[], sections: &[] };

#[test]
fn a_whitelisted_key_is_a_setting_and_not_a_command() {
    assert!(matches!(statements("[TextureOverrideA]\nhash = 1234abcd\n")[0], Statement::Setting { .. }));
    assert_eq!(statements("[CommandListA]\nhash = 1234abcd\n")[0], Statement::Unrecognised);
}

#[test]
fn post_and_pre_name_the_list_a_line_is_for() {
    let doc = document("[TextureOverrideA]\npost $a = 1\npre run = CommandListB\n");
    let list = list_with(&doc, &Optimistic);
    assert_eq!(list.lines[0].phase, Phase::Post);
    assert_eq!(list.lines[1].phase, Phase::Pre);
    assert!(matches!(list.lines[1].statement, Statement::Run { .. }));
    let keys: [&[u8]; 6] = [b"Post Run", b"pre run", b"RUN", b"post $a", b"postrun", b"post  run"];
    assert_eq!(keys.map(run_phase), [Some(Phase::Post), Some(Phase::Pre), Some(Phase::Default), None, None, None]);
    assert_eq!([unphased("POST $a"), unphased("pre run"), unphased("prerun")], ["$a", "run", "prerun"]);
}

#[test]
fn flow_control_cannot_be_given_a_phase() {
    assert_eq!(statements("[Present]\npost if $a == 1\n")[0], Statement::Unrecognised);
}

#[test]
fn an_assignment_needs_a_declared_variable() {
    let declared = Declared { variables: &["$a"], ..NOTHING };
    assert!(matches!(statements_with("[Present]\n$a = 1\n", &declared)[0], Statement::Assign { .. }));
    assert_eq!(statements_with("[Present]\n$b = 1\n", &declared)[0], Statement::Unrecognised);
}

#[test]
fn a_locked_variable_cannot_be_assigned() {
    let declared = Declared { locked: &["$a"], ..NOTHING };
    assert_eq!(statements_with("[Present]\n$a = 1\n", &declared)[0], Statement::Unrecognised);
}

#[test]
fn a_local_is_declared_then_assignable_below_it() {
    let found = statements_with("[Present]\nlocal $t\n$t = 2\n", &NOTHING);
    assert!(matches!(found[0], Statement::Local { value: None, .. }));
    assert!(matches!(found[1], Statement::Assign { .. }));
}

#[test]
fn any_word_that_starts_with_local_declares() {
    assert!(matches!(statements_with("[Present]\nlocalise $t\n", &NOTHING)[0], Statement::Local { .. }));
}

#[test]
fn a_local_cannot_shadow_one_in_an_enclosing_scope() {
    let found = statements_with("[Present]\nlocal $t\nif 1\nlocal $t\nendif\n", &NOTHING);
    assert_eq!(found[2], Statement::Unrecognised);
}

#[test]
fn a_local_needs_a_valid_name() {
    assert_eq!(statements_with("[Present]\nlocal $1t\n", &NOTHING)[0], Statement::Unrecognised);
}

#[test]
fn if_needs_a_space_and_else_and_endif_must_stand_alone() {
    assert_eq!(recognised("[Present]\nif(1)\n"), vec![false]);
    assert_eq!(recognised("[Present]\nif\t1\n"), vec![false]);
    assert_eq!(recognised("[Present]\nif 1\nendif ; done\n"), vec![true, false]);
    assert_eq!(recognised("[Present]\nIF 1\nELSE IF 0\nElse\nENDIF\n"), vec![true, true, true, true]);
}

#[test]
fn run_needs_its_section_prefix_and_an_existing_section() {
    let declared = Declared { sections: &[(Referent::CommandList, "CommandListB")], ..NOTHING };
    assert!(matches!(statements_with("[Present]\nrun = CommandListB\n", &declared)[0], Statement::Run { .. }));
    assert_eq!(statements_with("[Present]\nrun = CommandListC\n", &declared)[0], Statement::Unrecognised);
    assert_eq!(statements_with("[Present]\nrun = B\n", &declared)[0], Statement::Unrecognised);
    assert_eq!(statements_with("[Present]\nrun = CommandListB ; note\n", &declared)[0], Statement::Unrecognised);
}

#[test]
fn handling_takes_skip_or_abort_exactly() {
    assert_eq!(statements("[TextureOverrideA]\nhandling = skip\n")[0], Statement::Skip);
    assert_eq!(statements("[TextureOverrideA]\nhandling = skip ; x\n")[0], Statement::Unrecognised);
}

#[test]
fn a_draw_takes_exactly_its_number_of_arguments() {
    assert!(matches!(statements("[TextureOverrideA]\ndrawindexed = 100, 0, 0\n")[0], Statement::Draw { .. }));
    assert_eq!(statements("[TextureOverrideA]\ndrawindexed = 100, 0\n")[0], Statement::Unrecognised);
    assert_eq!(statements("[TextureOverrideA]\ndrawindexed = 100, 0, 0, 0\n")[0], Statement::Unrecognised);
    assert!(matches!(statements("[TextureOverrideA]\ndrawindexed = auto\n")[0], Statement::Draw { .. }));
    assert!(matches!(statements("[CustomShaderA]\ndraw = from_caller\n")[0], Statement::Draw { .. }));
}

#[test]
fn store_reads_a_variable_a_target_and_an_offset() {
    assert!(matches!(statements("[Present]\nstore = $a, vb0, 4\n")[0], Statement::Store { .. }));
    assert_eq!(statements("[Present]\nstore = $a, vb0\n")[0], Statement::Unrecognised);
}

#[test]
fn clear_keeps_its_values_with_a_hexadecimal_one_as_its_bits() {
    let Statement::Clear { values, count, .. } = statements("[Present]\nclear = 0.5 o0 0x3f800000 0 0x-1\n")[0] else { panic!() };
    assert_eq!((values[..3].to_vec(), values[3].to_bits(), count), (vec![0.5, 1.0, 0.0], u32::MAX, 4));
}

#[test]
fn clear_splits_at_single_spaces_so_two_spaces_refuse_it() {
    assert!(matches!(statements("[Present]\nclear = o0 0x0 depth\n")[0], Statement::Clear { count: 1, .. }));
    assert_eq!(statements("[Present]\nclear = o0  depth\n")[0], Statement::Unrecognised);
}

#[test]
fn copy_options_may_come_anywhere_and_one_unknown_word_is_tolerated() {
    assert!(matches!(statements("[TextureOverrideA]\nps-t0 = ResourceB copy\n")[0], Statement::Copy { options: 1, .. }));
    assert!(matches!(statements("[TextureOverrideA]\nthis = ResourceB ; the hair\n")[0], Statement::Copy { .. }));
}

#[test]
fn a_comma_after_an_unknown_copy_word_refuses_the_copy() {
    assert_eq!(statements("[TextureOverrideA]\nps-t0 = what, ResourceB\n")[0], Statement::Unrecognised);
}

#[test]
fn a_copy_needs_a_source() {
    let declared = Declared { sections: &[(Referent::Resource, "ResourceB")], ..NOTHING };
    assert_eq!(statements_with("[TextureOverrideA]\nps-t0 = ResourceC\n", &declared)[0], Statement::Unrecognised);
    assert!(matches!(statements_with("[TextureOverrideA]\nps-t0 = ResourceB\n", &declared)[0], Statement::Copy { .. }));
}

#[test]
fn null_is_a_source_and_not_a_destination() {
    assert!(matches!(statements("[TextureOverrideA]\nps-t0 = null\n")[0], Statement::Copy { .. }));
    assert_eq!(statements("[TextureOverrideA]\nnull = ps-t0\n")[0], Statement::Unrecognised);
}

#[test]
fn scanf_reads_an_ini_param_index_after_a_space() {
    assert!(matches!(statements("[Present]\nx 1 = 2\n")[0], Statement::IniParam { .. }));
}

#[test]
fn a_global_needs_the_global_word_and_a_valid_name() {
    let found = statements("[Constants]\nglobal persist $a = 1\npersist $b = 1\nglobal $1c\nlocked global $d\n");
    assert!(matches!(found[0], Statement::Global { persist: true, locked: false, .. }));
    assert_eq!(found[1], Statement::Unrecognised);
    assert_eq!(found[2], Statement::RefusedGlobal(Refusal::Name));
    assert!(matches!(found[3], Statement::Global { locked: true, .. }));
}

#[test]
fn global_words_are_separated_by_spaces_and_not_tabs() {
    assert_eq!(statements("[Constants]\nglobal\t$a = 1\n")[0], Statement::Unrecognised);
}

#[test]
fn a_global_initialiser_must_evaluate_at_load() {
    let found = statements("[Constants]\nglobal $a = 2 * 3\nglobal $b = rt_width\nglobal $c = time + sli\n");
    assert!(matches!(found[0], Statement::Global { .. }));
    assert_eq!(found[1], Statement::RefusedGlobal(Refusal::Initialiser));
    assert!(matches!(found[2], Statement::Global { .. }));
}

#[test]
fn a_global_word_matches_as_a_prefix_of_its_flag() {
    let found = statements("[Constants]\nglob $a = 1\ng p $b\n");
    assert!(matches!(found[0], Statement::Global { persist: false, .. }));
    assert!(matches!(found[1], Statement::Global { persist: true, .. }));
}

#[test]
fn a_global_with_no_name_crashes_the_loader() {
    assert_eq!(statements("[Constants]\nglobal persist = 1\n")[0], Statement::Crash);
}

#[test]
fn an_unterminated_bracket_in_a_store_target_crashes_the_loader() {
    assert_eq!(statements("[Present]\nstore = $a, resourcefoo([)], 0\n")[0], Statement::Crash);
}

const POOLS: Declared = Declared {
    variables: &["$x"],
    locked: &[],
    sections: &[
        (Referent::Resource, "ResourceFoo"),
        (Referent::Pool, "PoolFoo"),
        (Referent::Pool, "PoolBar"),
        (Referent::CommandList, "CommandListFoo"),
        (Referent::CommandList, "CommandListBar"),
    ],
};

fn pooled(line: &str) -> Statement {
    statements_with(&format!("[Present]\n{line}\n"), &POOLS)[0]
}

#[test]
fn a_whole_pool_takes_a_pool_null_or_a_resource() {
    assert!(matches!(pooled("PoolFoo = PoolBar"), Statement::Copy { .. }));
    assert!(matches!(pooled("PoolFoo = null"), Statement::Copy { .. }));
    assert!(matches!(pooled("PoolFoo = ResourceFoo"), Statement::Copy { .. }));
    assert_eq!(pooled("PoolFoo = copy PoolBar"), Statement::Unrecognised);
    assert_eq!(pooled("PoolFoo = 1"), Statement::Unrecognised);
}

#[test]
fn every_variable_of_a_pool_takes_an_expression_and_every_resource_a_resource() {
    assert!(matches!(pooled("$PoolFoo[*] = $x + 1"), Statement::PoolAssign { .. }));
    assert!(matches!(pooled("$PoolFoo[*] = NULL"), Statement::Copy { .. }));
    assert_eq!(pooled("PoolFoo[*] = $x + 1"), Statement::Unrecognised);
    assert!(matches!(pooled("PoolFoo[*] = ResourceFoo"), Statement::Copy { .. }));
    assert_eq!(pooled("ResourceFoo = $PoolFoo[0]"), Statement::Unrecognised);
}

#[test]
fn a_slot_numbered_by_an_expression_is_a_slot_of_its_kind() {
    assert!(matches!(pooled("ResourceFoo = vb[$x + 1]"), Statement::Copy { .. }));
    assert!(matches!(pooled("$x = ps-t[$x]->size"), Statement::Assign { .. }));
    assert!(matches!(pooled("o[$x] = ResourceFoo"), Statement::Copy { .. }));
    assert!(matches!(pooled("vs-t[$x] = ResourceFoo"), Statement::Copy { .. }));
    assert_eq!(pooled("vs-u[$x] = ResourceFoo"), Statement::Unrecognised);
    assert_eq!(pooled("xs-t[$x] = ResourceFoo"), Statement::Unrecognised);
    assert_eq!(pooled("o[12 = ResourceFoo"), Statement::Unrecognised);
    assert_eq!(pooled("ps-t[$x +] = ResourceFoo"), Statement::Unrecognised);
}

#[test]
fn a_pool_range_pairs_only_with_another_range_and_accepts_copy_as_well_as_ref() {
    for line in [
        "PoolFoo[0:3] = copy PoolBar[1:4]",
        "PoolFoo[-1:$x] = ref PoolFoo[0:3] unless_null",
    ] {
        assert!(matches!(pooled(line), Statement::Copy { .. }), "{line}");
    }
    for line in [
        "PoolFoo[0:3] = ref PoolBar", "PoolFoo = ref PoolBar[0:3]",
        "PoolFoo[0:3] = ref PoolBar[1]", "PoolFoo[0] = ref PoolBar[0:3]",
        "PoolFoo[0:3] = ResourceFoo", "PoolFoo[0:3] = null",
    ] {
        assert_eq!(pooled(line), Statement::Unrecognised, "{line}");
    }
}

#[test]
fn a_slot_range_binds_a_pool_range_a_resource_or_null_and_fills_a_pool_range() {
    assert!(matches!(pooled("ps-t[0:9] = ref PoolFoo[0:9]"), Statement::Copy { .. }));
    assert!(matches!(pooled("ps-t[0:3] = ref ResourceFoo"), Statement::Copy { .. }));
    assert!(matches!(pooled("ps-t[0:3] = null"), Statement::Copy { .. }));
    assert!(matches!(pooled("PoolFoo[0:9] = copy ps-t[0:9]"), Statement::Copy { .. }));
    assert_eq!(pooled("ps-t[0:3] = PoolFoo"), Statement::Unrecognised);
    assert_eq!(pooled("ps-t[0:3] = vb0"), Statement::Unrecognised);
    assert_eq!(pooled("ResourceFoo = ps-t[0:3]"), Statement::Unrecognised);
    assert_eq!(pooled("ResourceFoo = PoolFoo[0:3]"), Statement::Unrecognised);
    assert_eq!(pooled("vb[0:3] = null"), Statement::Unrecognised);
    assert_eq!(pooled("PoolFoo = ps-t[0:3]"), Statement::Unrecognised);
    assert_eq!(pooled("PoolFoo[0:3] = @ps-t[0:3]"), Statement::Unrecognised);
    assert_eq!(pooled("ps-t[0:3] = @PoolFoo[0:3]"), Statement::Unrecognised);
    assert_eq!(pooled("ps-t[0:$x +] = null"), Statement::Unrecognised);
    assert_eq!(pooled("ps-t[0:3] = PoolFoo[$x +:3]"), Statement::Unrecognised);
}

#[test]
fn of_the_commands_only_a_check_and_a_dump_take_a_range_and_neither_a_whole_pool() {
    assert!(matches!(pooled("checktextureoverride = ps-t[0:9]"), Statement::CheckTextureOverride { .. }));
    assert!(matches!(pooled("checktextureoverride = PoolFoo[0:3]"), Statement::CheckTextureOverride { .. }));
    assert_eq!(pooled("checktextureoverride = PoolFoo"), Statement::Unrecognised);
    assert!(matches!(pooled("dump = buf ps-t[0:3]"), Statement::Dump { .. }));
    assert_eq!(pooled("dump = PoolFoo"), Statement::Unrecognised);
    assert_eq!(pooled("store = $x, ps-t[0:3], 0"), Statement::Unrecognised);
}

#[test]
fn a_store_writes_a_pool_variable_named_with_an_index() {
    assert!(matches!(pooled("store = $PoolFoo[$x], ps-t0, 0"), Statement::Store { .. }));
    assert_eq!(pooled("store = $PoolFoo, ps-t0, 0"), Statement::Unrecognised);
}

#[test]
fn an_empty_pool_index_is_the_pool_itself() {
    assert!(matches!(pooled("PoolBar = PoolFoo[]"), Statement::Copy { .. }));
    assert_eq!(pooled("ps-t0 = PoolFoo[]"), Statement::Unrecognised);
}

#[test]
fn a_pool_variable_whose_index_fails_still_assigns() {
    assert!(matches!(pooled("$PoolFoo[1 +] = 1"), Statement::PoolAssign { .. }));
    assert_eq!(pooled("$PoolMissing[0] = 1"), Statement::Unrecognised);
}

#[test]
fn a_layout_override_needs_a_fixed_vertex_buffer_a_plain_semantic_and_a_known_format() {
    assert!(matches!(
        pooled("vb4->elementformat(attribute, 3) = R16G16B16A16_UINT"),
        Statement::Layout { slot: 4, offset: false, .. }
    ));
    assert!(matches!(pooled("vb2->elementoffset(attribute, 14) = 8"), Statement::Layout { slot: 2, offset: true, .. }));
    assert!(matches!(pooled("vb0->elementformat(position, 0) = 6"), Statement::Layout { .. }));
    assert!(matches!(pooled("@vb4->elementformat(attribute, 3) = R16G16B16A16_UINT"), Statement::Layout { slot: 4, .. }));
    assert_eq!(pooled("vb0->elementformat(pos-ition, 0) = R32_FLOAT"), Statement::Unrecognised);
    assert_eq!(pooled("vb0->elementformat(position, 0) = R16G16B16A16_UINTT"), Statement::Unrecognised);
    assert_eq!(pooled("vb[0]->elementformat(position, 0) = R32_FLOAT"), Statement::Unrecognised);
    assert_eq!(pooled("ps-t0->elementformat(position, 0) = R32_FLOAT"), Statement::Unrecognised);
    assert_eq!(pooled("vb0->elementoffset(texcoord, 0) = 4 bytes"), Statement::Unrecognised);
}

#[test]
fn a_target_nested_past_the_bound_is_refused_rather_than_parsed() {
    let deep = |depth: usize| format!("{}0{} = null", "ps-t[".repeat(depth), "]".repeat(depth));
    assert!(matches!(pooled(&deep(32)), Statement::Copy { .. }));
    assert_eq!(pooled(&deep(33)), Statement::Unrecognised);
    assert_eq!(pooled(&deep(5000)), Statement::Unrecognised);
    let side_by_side = format!("ps-t[{}] = null", vec!["ps-t[0]->size"; 40].join("+"));
    assert!(matches!(pooled(&side_by_side), Statement::Copy { .. }));
}

#[test]
fn last_frame_is_a_pool_member_and_no_resource_has_it() {
    assert_eq!(pooled("$x = resourcefoo->lastframe"), Statement::Unrecognised);
}

#[test]
fn a_failed_prefixed_word_leaves_its_mode_on_the_copy_source() {
    assert_eq!(pooled("ps-t0 = #junk ResourceFoo"), Statement::Unrecognised);
    assert!(matches!(pooled("ps-t0 = junk ResourceFoo"), Statement::Copy { .. }));
}

#[test]
fn a_command_list_copy_option_matches_as_a_prefix() {
    assert_eq!(pooled("CommandListFoo = c CommandListMissing"), Statement::Unrecognised);
    assert!(matches!(pooled("CommandListFoo = r CommandListBar"), Statement::CopyCommandList { source: Some(_), .. }));
}

#[test]
fn an_uppercase_binary_prefix_reads_as_binary() {
    assert!(matches!(statements("[Present]\nx = 0B11\n")[0], Statement::IniParam { .. }));
}

#[test]
fn globals_leave_constants_before_its_command_list_is_read() {
    let found = statements("[Constants]\n$a = 1\nglobal $a = 0\n");
    assert!(matches!(found[0], Statement::Assign { .. }));
    assert!(matches!(found[1], Statement::Global { .. }));
}

#[test]
fn a_global_declared_again_is_the_first_one_alone() {
    let source = "[Constants]\nglobal $x = 1\nglobal persist $X = 2\nglobal $y\n";
    let document = xxmi_syntax::Document::parse(source.as_bytes(), xxmi_syntax::Origin::Included);
    let read: Vec<_> = xxmi_syntax::statement::declarations(&document).into_iter().map(|(name, value, persist)| (document.text(name), value.map(|value| document.text(value)), persist)).collect();
    assert_eq!(read, [(&b"$x"[..], Some(&b"1"[..]), false), (&b"$y"[..], None, false)]);
}
