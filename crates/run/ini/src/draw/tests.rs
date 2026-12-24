// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use {super::*, crate::fixture::{draws, WWMI}};
use std::collections::BTreeMap;

fn wrapped(component: u32, body: &str) -> String {
    let indented: String = body.lines().map(|l| format!("        {l}\n")).collect();
    format!(
        "[Constants]\n\
         global $managed_slot_id = 1\n\
         global $object_detected = 0\n\
         global $mod_enabled = 1\n\
         [TextureOverrideComponent{component}]\n\
         hash = 8d8097bc\n\
         if $managed_slot_id == $\\modmanageragl\\group_1\\active_slot\n\
         \x20   $object_detected = 1\n\
         \x20   if $mod_enabled\n\
         \x20       handling = skip\n\
         {indented}\
         \x20   endif\n\
         endif\n"
    )
}

type Clause<'a> = Vec<(&'a str, Compare, i32)>;

fn conditions(calls: &[DrawCall]) -> Vec<Vec<Clause<'_>>> {
    calls
        .iter()
        .map(|call| {
            call.condition
                .clauses()
                .iter()
                .map(|c| {
                    c.iter()
                        .map(|t| (t.variable.as_str(), t.compare, t.value))
                        .collect()
                })
                .collect()
        })
        .collect()
}

pub(super) fn state(pairs: &[(&str, i32)]) -> BTreeMap<String, i32> {
    pairs.iter().map(|(k, v)| ((*k).into(), *v)).collect()
}

#[test]
fn a_buffer_a_draw_binds_keeps_its_file_format_and_stride() {
    let ini = "\
[TextureOverrideComponent0]
hash = 8d8097bc
vb0 = ResourceMesh
drawindexed = 3, 0, 0

[ResourceMesh]
type = Buffer
format = DXGI_FORMAT_R32G32B32_FLOAT
stride = 12
filename = 3f198ec6-7032-456b-8e13-8e2207ca9529.assets
";
    let position = draws(ini).buffers.vertex[&0].clone();
    assert_eq!(position.file, "3f198ec6-7032-456b-8e13-8e2207ca9529.assets");
    assert_eq!(position.format, "DXGI_FORMAT_R32G32B32_FLOAT");
    assert_eq!(position.stride, 12);
}

#[test]
fn a_missing_stride_is_reported_as_zero_rather_than_guessed() {
    let ini = "\
[TextureOverrideComponent0]
hash = 8d8097bc
ib = ResourceIndexBuffer
drawindexed = 3, 0, 0

[ResourceIndexBuffer]
type = Buffer
format = DXGI_FORMAT_R32_UINT
filename = Meshes/Index.buf
";
    assert_eq!(draws(ini).buffers.index.unwrap().stride, 0);
}

#[test]
fn every_slot_a_draw_binds_is_the_buffer_of_its_role_whatever_the_section_is_called() {
    let ini = "\
[TextureOverrideComponent0]
hash = 8d8097bc
ib = ResourceB
vb0 = ResourceA
vb1 = ResourceC
vb2 = ResourceD
vb12 = ResourceF
vb4 = ResourceE
drawindexed = 3, 0, 0

[ResourceA]
filename = a
[ResourceB]
filename = b
[ResourceC]
filename = c
[ResourceD]
filename = d
[ResourceE]
filename = e
[ResourceF]
filename = f
";
    let buffers = draws(ini).buffers;
    assert_eq!(buffers.vertex.get(&0).unwrap().file, "a");
    assert_eq!(buffers.index.unwrap().file, "b");
    assert_eq!(buffers.vertex.get(&1).unwrap().file, "c");
    assert_eq!(buffers.vertex.get(&2).unwrap().file, "d");
    assert_eq!(buffers.vertex.get(&12).unwrap().file, "f");
    assert_eq!(buffers.vertex.get(&4).unwrap().file, "e");
}

#[test]
fn a_buffer_nothing_binds_is_not_the_meshes_whatever_it_is_called() {
    let ini = "\
[TextureOverrideComponent0]
hash = 8d8097bc
vb4 = ResourceBlendBuffer
drawindexed = 3, 0, 0

[ResourceBlendBuffer]
format = DXGI_FORMAT_R8_UINT
stride = 16
filename = Meshes/Blend.buf
[ResourceBlendBufferNoStride]
format = DXGI_FORMAT_R8_UINT
filename = Meshes/Blend.buf
[ResourceIndexBuffer]
type = Buffer
stride = 12
filename = Meshes/Index.buf
";
    let buffers = draws(ini).buffers;
    assert_eq!(buffers.vertex.get(&4).unwrap().stride, 16);
    assert!(buffers.index.is_none());
}

#[test]
fn a_draw_between_a_rebind_and_its_restore_is_its_own_call_with_its_own_buffers() {
    let ini = "\
[Constants]
global persist $skirt = 0

[KeySkirt]
key = 1
$skirt = 0,1

[TextureOverrideComponent0]
hash = 8d8097bc
match_first_index = 0
match_index_count = 100
run = CommandListShared
if $skirt == 0
    drawindexed = 5, 0, 0
else
    vb0 = ResourceMiniPosition
    ib = ResourceMiniIndex
    drawindexed = 3, 0, 0
    vb0 = ResourcePosition
    ib = ResourceIndex
endif
drawindexed = 4, 5, 0

[CommandListShared]
ib = ResourceIndex
vb0 = ResourcePosition

[ResourceIndex]
filename = Meshes/Index.buf
[ResourcePosition]
filename = Meshes/Position.buf
[ResourceMiniIndex]
filename = Meshes/MiniIndex.buf
[ResourceMiniPosition]
filename = Meshes/MiniPosition.buf
";
    let found = draws(ini);
    let file = |buffer: &Option<Buffer>| buffer.as_ref().map(|b| b.file.clone());
    let calls: Vec<(u32, u32, Option<String>, Option<String>)> =
        found.calls.iter().map(|c| (c.count, c.first_index, file(&c.source.index), file(&c.source.vertex[0]))).collect();
    assert_eq!(
        calls,
        [
            (5, 0, Some("Meshes/Index.buf".into()), Some("Meshes/Position.buf".into())),
            (3, 0, Some("Meshes/MiniIndex.buf".into()), Some("Meshes/MiniPosition.buf".into())),
            (4, 5, Some("Meshes/Index.buf".into()), Some("Meshes/Position.buf".into())),
        ]
    );
    assert_eq!(found.buffers.index.unwrap().file, "Meshes/Index.buf");
    assert_eq!(found.buffers.vertex.get(&0).unwrap().file, "Meshes/Position.buf");
}

#[test]
fn one_line_whose_runs_bind_two_buffers_is_two_calls_each_under_its_own_condition() {
    let ini = "\
[Constants]
global persist $lod = 0

[KeyLod]
key = 1
$lod = 0,1

[TextureOverrideComponent0]
hash = 8d8097bc
if $lod == 0
    ib = ResourceHigh
else
    ib = ResourceLow
endif
drawindexed = 3, 0, 0

[ResourceHigh]
filename = Meshes/High.buf
[ResourceLow]
filename = Meshes/Low.buf
";
    let found = draws(ini);
    let mut calls: Vec<(String, Condition)> = found
        .calls
        .iter()
        .map(|c| (c.source.index.as_ref().unwrap().file.clone(), c.condition.clone()))
        .collect();
    calls.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(calls, [("Meshes/High.buf".to_string(), Condition::term("lod", Compare::Eq, 0)), ("Meshes/Low.buf".to_string(), Condition::term("lod", Compare::Ne, 0))]);
}

#[test]
fn a_resource_section_with_no_filename_declares_nothing() {
    let ini = "[ResourcePositionBuffer]\ntype = Buffer\nstride = 12\n";
    assert!(!draws(ini).buffers.vertex.contains_key(&0));
}

#[test]
fn a_draw_keeps_its_component_range_and_count() {
    let ini = wrapped(1, "drawindexed = 24876, 25920, 0");
    let calls = draws(&ini).calls;

    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].component, 1);
    assert_eq!(calls[0].count, 24876);
    assert_eq!(calls[0].first_index, 25920);
}

#[test]
fn a_draw_under_no_condition_of_its_own_is_always_visible() {
    let ini = wrapped(0, "drawindexed = 25920, 0, 0");
    let calls = draws(&ini).calls;

    assert!(calls[0].condition.is_always());
    assert!(calls[0].condition.holds(&state(&[])));
}

#[test]
fn a_draw_inside_an_if_carries_that_condition() {
    let ini = wrapped(1, "if $skirt == 0\n    drawindexed = 100, 0, 0\nendif");
    assert_eq!(
        conditions(&draws(&ini).calls),
        [[[("skirt", Compare::Eq, 0)]]]
    );
}

#[test]
fn two_draws_in_one_branch_both_keep_the_condition() {
    let ini = wrapped(
        1,
        "if $skirt == 0\n    drawindexed = 100, 0, 0\n    drawindexed = 200, 100, 0\nendif",
    );
    let calls = draws(&ini).calls;

    assert_eq!(calls.len(), 2);
    assert_eq!(
        conditions(&calls),
        [[[("skirt", Compare::Eq, 0)]], [[("skirt", Compare::Eq, 0)]]]
    );
}

#[test]
fn an_else_branch_negates_its_prior_siblings() {
    let ini = wrapped(
        0,
        "if $top == 0\n    drawindexed = 10, 0, 0\nelse\n    drawindexed = 20, 10, 0\nendif",
    );
    assert_eq!(
        conditions(&draws(&ini).calls),
        [[[("top", Compare::Eq, 0)]], [[("top", Compare::Ne, 0)]]]
    );
}

#[test]
fn an_elif_negates_every_branch_above_it() {
    let ini = wrapped(
        0,
        "if $top == 0\n    drawindexed = 10, 0, 0\n\
         elif $top == 1\n    drawindexed = 20, 10, 0\n\
         else\n    drawindexed = 30, 30, 0\nendif",
    );
    let parsed = draws(&ini);
    let got = conditions(&parsed.calls);

    assert_eq!(got[0], [[("top", Compare::Eq, 0)]]);
    assert_eq!(got[1], [[("top", Compare::Eq, 1)]]);
    assert_eq!(got[2], [[("top", Compare::Ne, 0), ("top", Compare::Ne, 1)]]);
}

#[test]
fn an_else_if_is_an_elif_and_keeps_its_condition() {
    let ini = wrapped(
        0,
        "if $top == 0\n    drawindexed = 10, 0, 0\n\
         else if $top == 1\n    drawindexed = 20, 10, 0\n\
         else\n    drawindexed = 30, 30, 0\nendif",
    );
    let parsed = draws(&ini);
    let got = conditions(&parsed.calls);

    assert_eq!(got[0], [[("top", Compare::Eq, 0)]]);
    assert_eq!(got[1], [[("top", Compare::Eq, 1)]]);
    assert_eq!(got[2], [[("top", Compare::Ne, 0), ("top", Compare::Ne, 1)]]);
}

#[test]
fn an_else_if_with_no_space_before_its_parenthesis_is_refused_and_its_body_stays_in_the_branch_above() {
    let ini = wrapped(
        0,
        "if $top == 0\n    drawindexed = 10, 0, 0\n\
         else if($top == 1)\n    drawindexed = 20, 10, 0\nendif",
    );
    let parsed = draws(&ini);
    let got = conditions(&parsed.calls);

    assert_eq!(got[1], [[("top", Compare::Eq, 0)]]);
}

#[test]
fn a_bare_else_is_still_an_else() {
    let ini = wrapped(
        0,
        "if $top == 0\n    drawindexed = 10, 0, 0\n\
         else\n    drawindexed = 20, 10, 0\nendif",
    );
    let parsed = draws(&ini);
    let got = conditions(&parsed.calls);

    assert_eq!(got[1], [[("top", Compare::Ne, 0)]]);
}

#[test]
fn nested_conditions_are_and_combined() {
    let ini = wrapped(
        0,
        "if $top == 0\n\
         \x20   if $skirt == 2\n        drawindexed = 10, 0, 0\n\
         \x20   else\n        drawindexed = 20, 10, 0\n    endif\n\
         endif",
    );
    assert_eq!(
        conditions(&draws(&ini).calls),
        [
            [[("skirt", Compare::Eq, 2), ("top", Compare::Eq, 0)]],
            [[("skirt", Compare::Ne, 2), ("top", Compare::Eq, 0)]]
        ]
    );
}

#[test]
fn the_negation_of_an_or_group_becomes_one_clause_of_two_inequalities() {
    let ini = wrapped(
        0,
        "if ($skirt == 2 || $skirt == 3)\n    drawindexed = 10, 0, 0\n\
         else\n    drawindexed = 20, 10, 0\nendif",
    );
    let parsed = draws(&ini);
    let got = conditions(&parsed.calls);

    assert_eq!(
        got[0],
        [[("skirt", Compare::Eq, 2)], [("skirt", Compare::Eq, 3)]]
    );
    assert_eq!(
        got[1],
        [[("skirt", Compare::Ne, 2), ("skirt", Compare::Ne, 3)]]
    );
}

#[test]
fn an_endif_closes_only_the_branch_it_belongs_to() {
    let ini = wrapped(
        0,
        "if $a == 1\n\
         \x20   if $b == 1\n        drawindexed = 10, 0, 0\n    endif\n\
         \x20   drawindexed = 20, 10, 0\n\
         endif\n\
         drawindexed = 30, 30, 0",
    );
    let parsed = draws(&ini);
    let got = conditions(&parsed.calls);

    assert_eq!(got[0], [[("a", Compare::Eq, 1), ("b", Compare::Eq, 1)]]);
    assert_eq!(got[1], [[("a", Compare::Eq, 1)]]);
    assert!(parsed.calls[2].condition.is_always());
}

#[test]
fn an_if_never_closed_conditions_nothing_in_its_section_or_the_next() {
    let ini = "\
[TextureOverrideComponent0]
if $a == 1
    drawindexed = 10, 0, 0
[TextureOverrideComponent1]
drawindexed = 20, 10, 0
";
    let calls = draws(ini).calls;

    assert_eq!(calls[0].component, 0);
    assert!(calls[0].condition.is_always());
    assert_eq!(calls[1].component, 1);
    assert!(calls[1].condition.is_always());
}

#[test]
fn a_stray_endif_does_not_underflow() {
    let ini = "[TextureOverrideComponent0]\nendif\nendif\ndrawindexed = 10, 0, 0\n";
    assert!(draws(ini).calls[0].condition.is_always());
}

#[test]
fn a_draw_outside_a_component_section_is_not_collected() {
    let ini = "\
[CustomShaderTransparency]
drawindexed = 100, 0, 0
[TextureOverrideComponent2]
drawindexed = 200, 100, 0
[CustomShaderTransparency1]
drawindexed = 300, 300, 0
";
    let calls = draws(ini).calls;

    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].component, 2);
}

#[test]
fn an_override_is_a_part_by_what_it_draws_rather_than_by_what_it_is_called() {
    let ini = "[TextureOverrideComponentBlend]\ndrawindexed = 100, 0, 0\n";
    let calls = draws(ini).calls;

    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].component, 0);
}

#[test]
fn a_part_the_mod_did_not_number_is_numbered_by_the_range_it_claims() {
    let ini = "\
[TextureOverrideHair]
hash = 8d8097bc
match_first_index = 9000
match_index_count = 300
drawindexed = 300, 9000, 0

[TextureOverrideBody]
hash = 8d8097bc
match_first_index = 300
match_index_count = 300
drawindexed = 300, 300, 0

[TextureOverrideComponent1]
hash = 8d8097bc
match_first_index = 600
match_index_count = 300
drawindexed = 300, 600, 0
";
    let found = draws(ini);
    let claims: Vec<(u32, u32)> = found.components.iter().map(|c| (c.id, c.match_first_index)).collect();
    assert_eq!(claims, vec![(0, 300), (1, 600), (2, 9000)]);
    let drawn: Vec<(u32, u32)> = found.calls.iter().map(|c| (c.component, c.first_index)).collect();
    assert_eq!(drawn, vec![(2, 9000), (0, 300), (1, 600)]);
}

#[test]
fn a_texture_override_is_not_a_part() {
    let ini = "[ResourceA]\nfilename = a.dds\n\n[TextureOverrideFace]\nhash = abc123\nthis = ResourceA\n";
    assert!(draws(ini).components.is_empty());
}

#[test]
fn a_draw_with_too_few_numbers_is_skipped_rather_than_guessed() {
    let ini = "[TextureOverrideComponent0]\ndrawindexed = 100\ndrawindexed = 1, 2, 0\n";
    let calls = draws(ini).calls;

    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].count, 1);
}

#[test]
fn the_part_label_is_the_object_s_name_after_the_component_number() {
    let label = |comment: &str| draws(&wrapped(1, &format!("; Draw Component{comment}\ndrawindexed = 10, 0, 0"))).calls[0].label.clone();
    assert_eq!(label(" 1.后脑勺.大长发").as_deref(), Some("后脑勺.大长发"));
    assert_eq!(label(" 1").as_deref(), Some("1"));
    assert_eq!(label(""), None);
    assert_eq!(label(" 1.002").as_deref(), Some("1.002"));
    assert_eq!(label(" 1_leg_string").as_deref(), Some("1_leg_string"));
    assert_eq!(label(" 10 gears").as_deref(), Some("10 gears"));
    assert_eq!(label(" 7. 左").as_deref(), Some("左"));
}

#[test]
fn a_label_above_a_branch_names_the_draw_inside_it() {
    let ini = wrapped(
        4,
        "; Draw Component 4.002\nif $draw_component_4_002\n    drawindexed = 10, 0, 0\nendif\n; Draw Component 4.003\nif $x\n    drawindexed = 10, 10, 0\nelse\n    drawindexed = 10, 20, 0\nendif",
    );
    let calls = draws(&ini).calls;
    let labels: Vec<Option<&str>> = calls.iter().map(|c| c.label.as_deref()).collect();
    assert_eq!(labels, [Some("4.002"), Some("4.003"), None]);
}

#[test]
fn a_label_belongs_to_one_draw_only() {
    let ini = wrapped(
        1,
        "; Draw Component 1.hat\ndrawindexed = 10, 0, 0\ndrawindexed = 20, 10, 0",
    );
    let calls = draws(&ini).calls;

    assert_eq!(calls[0].label.as_deref(), Some("hat"));
    assert_eq!(calls[1].label, None);
}

#[test]
fn a_comment_that_is_not_a_draw_label_is_ignored() {
    let ini = wrapped(1, "; just a note\ndrawindexed = 10, 0, 0");
    assert_eq!(draws(&ini).calls[0].label, None);
}

#[test]
fn a_persistent_global_is_told_apart_from_a_plain_one() {
    let ini = "\
[Constants]
global $mod_id = -1000
global $merge_status_id_0 = 0
global persist $hair = 2
global persis $skirt = 0
";
    let constants = draws(ini).constants;
    let by_name: BTreeMap<&str, &Constant> =
        constants.iter().map(|c| (c.name.as_str(), c)).collect();

    assert!(!by_name["mod_id"].persistent);
    assert!(!by_name["merge_status_id_0"].persistent);
    assert!(by_name["hair"].persistent);
    assert!(by_name["skirt"].persistent);
}

#[test]
fn a_declaration_with_no_value_starts_where_the_loader_starts_it() {
    let constants = draws("[Constants]\nglobal persist $ActiveCharacter\n").constants;

    assert_eq!(constants.len(), 1);
    assert_eq!(constants[0].name, "activecharacter");
    assert_eq!(constants[0].value, 0);
    assert!(constants[0].persistent);
}

#[test]
fn a_declaration_whose_value_is_not_an_integer_is_still_refused() {
    let constants = draws("[Constants]\nglobal persist $slot = $\\mm\\active\n").constants;

    assert!(constants.is_empty());
}

#[test]
fn a_declared_default_is_kept_so_a_state_can_be_seeded_from_it() {
    let ini = "[Constants]\nglobal persist $hair = 2\nglobal persist $shoes = 0\n";
    let constants = draws(ini).constants;

    assert_eq!(constants[0].value, 2);
    assert_eq!(constants[1].value, 0);
}

#[test]
fn a_constant_that_is_not_a_number_is_not_a_constant() {
    let ini = "[Constants]\nglobal $slot = $\\mm\\active\nglobal persist $hair = 1\n";
    let constants = draws(ini).constants;

    assert_eq!(constants.len(), 1);
    assert_eq!(constants[0].name, "hair");
}

#[test]
fn only_one_branch_of_a_chain_is_visible_at_a_time() {
    let ini = wrapped(
        1,
        "if $skirt == 0\n    drawindexed = 10, 0, 0\n\
         elif $skirt == 1\n    drawindexed = 20, 10, 0\n\
         else\n    drawindexed = 30, 30, 0\nendif",
    );
    let calls = draws(&ini).calls;

    for (value, expect) in [(0, 0), (1, 1), (2, 2), (7, 2)] {
        let visible: Vec<usize> = calls
            .iter()
            .enumerate()
            .filter(|(_, c)| c.condition.holds(&state(&[("skirt", value)])))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(visible, [expect], "$skirt == {value}");
    }
}

#[test]
fn a_bom_does_not_hide_the_first_section() {
    let ini = "\u{feff}[TextureOverrideComponent0]\ndrawindexed = 10, 0, 0\n";
    assert_eq!(draws(ini).calls.len(), 1);
}

#[test]
fn a_draws_variables_are_the_ones_its_condition_names() {
    let ini = wrapped(
        1,
        "if $top == 0\n    if $skirt != 1\n        drawindexed = 10, 0, 0\n    endif\nendif",
    );
    assert_eq!(draws(&ini).calls[0].condition.variables(), ["skirt", "top"]);
}

#[test]
#[ignore = "walks a real mod library from TIMBRE_LIBRARY"]
fn no_two_visible_draws_in_a_real_library_overlap() {
    let Ok(root) = std::env::var("TIMBRE_LIBRARY") else {
        panic!("set TIMBRE_LIBRARY to a mods folder");
    };

    let (mut inis, mut declared_overlap, mut visible_overlap) = (0usize, 0usize, 0usize);
    let (mut calls, mut widest, mut labelled) = (0usize, 0usize, 0usize);
    let mut offenders: Vec<String> = Vec::new();

    walk(std::path::Path::new(&root), &mut |path| {
        if !path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("ini"))
        {
            return;
        }
        let Ok(bytes) = std::fs::read(path) else {
            return;
        };
        let parsed = draws(&String::from_utf8_lossy(&bytes));
        if parsed.calls.is_empty() {
            return;
        }
        inis += 1;
        calls += parsed.calls.len();
        labelled += parsed.calls.iter().filter(|c| c.label.is_some()).count();
        widest = widest.max(
            parsed
                .calls
                .iter()
                .map(|c| c.condition.clauses().len())
                .max()
                .unwrap_or(0),
        );

        let state: BTreeMap<String, i32> = parsed
            .constants
            .iter()
            .map(|c| (c.name.clone(), c.value))
            .collect();

        let overlapping = |a: &DrawCall, b: &DrawCall| {
            a.first_index < b.first_index + b.count && b.first_index < a.first_index + a.count
        };

        if parsed
            .calls
            .iter()
            .enumerate()
            .any(|(i, a)| parsed.calls[..i].iter().any(|b| overlapping(a, b)))
        {
            declared_overlap += 1;
        }

        let shown: Vec<&DrawCall> = parsed
            .calls
            .iter()
            .filter(|c| c.condition.holds(&state))
            .collect();

        let mut clashed = false;
        for (i, a) in shown.iter().enumerate() {
            for b in &shown[..i] {
                if !overlapping(a, b) {
                    continue;
                }
                clashed = true;
                assert!(
                    !a.condition.and(&b.condition).is_never(),
                    "{}: two mutually exclusive draws are both visible\n  {:?}\n  {:?}",
                    path.display(),
                    a.condition,
                    b.condition
                );
            }
        }
        if clashed {
            visible_overlap += 1;
            if offenders.len() < 8 {
                let conditional = shown.iter().filter(|c| !c.condition.is_always()).count();
                offenders.push(format!(
                    "{} — {} of {} draws visible, {conditional} of them conditional",
                    path.display(),
                    shown.len(),
                    parsed.calls.len()
                ));
            }
        }
    });

    println!("{inis} inis, {calls} draws, {labelled} of them labelled");
    println!("{declared_overlap} declare overlapping ranges");
    println!("{visible_overlap} still overlap once the conditions are evaluated");
    println!("widest condition: {widest} clauses");
    for o in &offenders {
        println!("  {o}");
    }

    assert!(inis > 0, "found no draws under {root}");
    assert!(widest < 64, "a condition reached {widest} clauses");
    assert!(
        visible_overlap * 10 < declared_overlap,
        "evaluating the conditions removed only {} of {declared_overlap} overlaps",
        declared_overlap - visible_overlap
    );
}

#[cfg(test)]
pub(super) fn walk(root: &std::path::Path, each: &mut impl FnMut(&std::path::Path)) {
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            match entry.file_type() {
                Ok(t) if t.is_dir() => pending.push(path),
                Ok(t) if t.is_file() => each(&path),
                _ => {}
            }
        }
    }
}

#[test]
fn a_component_reports_what_it_matches_on() {
    let ini = r"[TextureOverrideComponent1]
hash = 93BBBDC0
match_first_index = 33513
match_index_count = 10494
hash = 0266ab77
if $mod_enabled
	$\WWMIv1\vg_offset = 22
	$\WWMIv1\vg_count = 1
	drawindexed = 12288, 33513, 0
endif
";
    let [component] = &draws(ini).components[..] else {
        panic!("expected one component");
    };
    assert_eq!(component.id, 1);
    assert_eq!(component.hash.as_deref(), Some("93bbbdc0"));
    assert_eq!(component.match_first_index, 33513);
    assert_eq!(component.match_index_count, 10494);
    assert_eq!(component.vg_offset, Some(22));
    assert_eq!(component.vg_count, Some(1));
}

#[test]
fn a_component_that_declares_no_vg_says_so_rather_than_guessing_zero() {
    let ini = wrapped(0, "drawindexed = 3, 0, 0");
    let [component] = &draws(&ini).components[..] else {
        panic!("expected one component");
    };
    assert_eq!(component.vg_offset, None);
    assert_eq!(component.vg_count, None);
}

#[test]
fn the_importers_tables_are_the_ones_its_passes_read() {
    let ini = "\
[Resource_1f2e]
type = Buffer
format = DXGI_FORMAT_R16_UINT
filename = Meshes/a4b1.assets

[Resource_88aa]
type = Buffer
format = DXGI_FORMAT_R16_UINT
filename = Meshes/7c20.assets

[CommandListRemap]
cs-t34 = ref Resource_88aa
cs-t35 = ref Resource_1f2e
run = CustomShader\\WWMIv1\\BlendRemapper

[CommandListKeys]
cs-t0 = ResourceShapeKeyVertexIdBuffer
cs-t1 = ResourceShapeKeyVertexOffsetBuffer
run = CustomShader\\WWMIv1\\ShapeKeyLoader

[ResourceShapeKeyVertexIdBuffer]
type = Buffer
filename = Meshes/ids.buf

[ResourceShapeKeyVertexOffsetBuffer]
type = Buffer
filename = Meshes/deltas.buf
";
    let found = draws(ini).buffers;

    assert_eq!(found.blend_remap.map(|b| b.file), Some(String::from("Meshes/a4b1.assets")));
    assert_eq!(found.blend_reverse.map(|b| b.file), Some(String::from("Meshes/7c20.assets")));
    assert_eq!(found.shape_vertex_id.map(|b| b.file), Some(String::from("Meshes/ids.buf")));
    assert_eq!(found.shape_vertex_offset.map(|b| b.file), Some(String::from("Meshes/deltas.buf")));
    assert_eq!(found.blend_forward, None, "no pass reads a forward table here");
}

#[test]
fn a_table_no_pass_reads_is_not_carried() {
    let ini = "\
[ResourceBlendRemapVertexVGBuffer]
type = Buffer
format = DXGI_FORMAT_R16_UINT
filename = Meshes/BlendRemapVertexVG.buf
";
    assert_eq!(draws(ini).buffers.blend_remap, None);
}

#[test]
#[ignore = "walks a real mod library from TIMBRE_LIBRARY"]
fn renaming_every_section_a_library_declares_reads_the_same_mods() {
    let Ok(root) = std::env::var("TIMBRE_LIBRARY") else {
        panic!("set TIMBRE_LIBRARY to a mods folder");
    };
    let (mut files, mut renamed, mut apart) = (0usize, 0usize, Vec::new());
    let mut stack = vec![std::path::PathBuf::from(root)];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ini")) {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else { continue };
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let Some(other) = under_another_name(&text) else { continue };
            files += 1;
            renamed += 1;
            let (here, there) = (draws(&text), draws(&other));
            if said(&here) != said(&there) {
                apart.push(path.display().to_string());
            }
        }
    }
    println!("  {renamed} of {files} inis renamed");
    assert!(apart.is_empty(), "{} read differently renamed: {:#?}", apart.len(), &apart[..apart.len().min(20)]);
}

fn said(found: &Draws) -> String {
    let calls: Vec<String> = found
        .calls
        .iter()
        .map(|c| {
            format!(
                "{} {} {} {:?} {:?} {:?} {:?}",
                c.component, c.first_index, c.count, c.condition, c.fade, c.label, c.source
            )
        })
        .collect();
    let parts: Vec<String> = found
        .components
        .iter()
        .map(|c| format!("{} {} {} {:?} {:?} {}", c.id, c.match_first_index, c.match_index_count, c.vg_offset, c.vg_count, c.translucent))
        .collect();
    let sheets: Vec<String> = found
        .textures
        .iter()
        .map(|t| format!("{} {:?} {:?} {:?} {:?} {:?}", t.file, t.hash, t.role, t.slot, t.components, t.condition))
        .collect();
    format!("{calls:#?}\n{parts:#?}\n{sheets:#?}\n{:?}\n{:?}", found.buffers, found.constants)
}

fn under_another_name(text: &str) -> Option<String> {
    const KINDS: [&str; 6] =
        ["TextureOverride", "ShaderOverride", "ShaderRegex", "CustomShader", "CommandList", "Resource"];
    let document = xxmi_syntax::Document::parse(text.as_bytes(), xxmi_syntax::Origin::Included);
    let mut names: Vec<&str> = document
        .sections()
        .iter()
        .map(|section| &text[section.name.from as usize..section.name.to as usize])
        .filter(|name| !name.contains('\\'))
        .filter(|name| KINDS.iter().any(|kind| xxmi_syntax::ascii::strip_prefix_ci(name, kind).is_some_and(|rest| !rest.is_empty())))
        .filter(|name| xxmi_syntax::ascii::strip_prefix_ci(name, "textureoverridecomponent").is_none_or(|rest| rest.parse::<u32>().is_err()))
        .collect();
    names.sort_unstable_by_key(|name| std::cmp::Reverse(name.len()));
    names.dedup();
    let files: Vec<String> = text
        .lines()
        .filter_map(|line| line.split_once('='))
        .filter(|(key, _)| key.trim().eq_ignore_ascii_case("filename"))
        .map(|(_, value)| value.trim().to_ascii_lowercase())
        .collect();
    names.retain(|name| {
        let low = name.to_ascii_lowercase();
        !files.iter().any(|file| file.contains(&low))
    });
    if names.is_empty() {
        return None;
    }
    let mut out = text.to_string();
    for name in names {
        let kind = KINDS.iter().find(|kind| xxmi_syntax::ascii::starts_with_ci(name, kind))?;
        out = replaced_ci(&out, name, &format!("{}q7{}", &name[..kind.len()], &name[kind.len()..]));
    }
    Some(out)
}

fn replaced_ci(text: &str, from: &str, to: &str) -> String {
    let (lower, want) = (text.to_ascii_lowercase(), from.to_ascii_lowercase());
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(found) = lower[at..].find(&want) {
        let start = at + found;
        out.push_str(&text[at..start]);
        out.push_str(to);
        at = start + from.len();
    }
    out.push_str(&text[at..]);
    out
}

#[test]
fn a_component_is_reported_even_when_it_draws_nothing() {
    let ini = "[TextureOverrideComponent5]\nhash = abc\nmatch_index_count = 0\n";
    assert_eq!(draws(ini).components.len(), 1);
}

#[test]
fn components_come_back_in_ascending_order() {
    let ini = format!(
        "{}{}{}",
        wrapped(7, "drawindexed = 3, 0, 0"),
        wrapped(1, "drawindexed = 3, 3, 0"),
        wrapped(4, "drawindexed = 3, 6, 0")
    );
    let ids: Vec<u32> = draws(&ini).components.iter().map(|c| c.id).collect();
    assert_eq!(ids, vec![1, 4, 7]);
}

#[test]
fn every_override_section_reports_its_hash_by_name() {
    let ini = "\
[TextureOverrideMarkBoneDataCB]
hash = 4B0C4D91
[TextureOverrideShapeKeyOffsets]
hash = AABBCCDD
hash = 11223344
[TextureOverrideNoted]
hash = 55667788 ; the body
[ResourceSomething]
hash = not-an-override
";
    let hashes: Vec<(String, String)> = draws(ini).hashes.into_iter().collect();
    assert_eq!(hashes, [("textureoverridemarkbonedatacb".into(), "4b0c4d91".into()), ("textureoverrideshapekeyoffsets".into(), "aabbccdd".into())]);
}

#[test]
fn a_draw_under_a_flag_is_conditioned_on_what_the_flag_was_assigned() {
    let draws = draws(
        "[Constants]\n\
         global persist $swapvar_hair = 0\n\
         global $draw_component_1 = 1\n\
         \n\
         [Present]\n\
         run = CommandListProcessToggles\n\
         \n\
         [CommandListProcessToggles]\n\
         $draw_component_1 = ($swapvar_hair == 0)\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $draw_component_1\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(draws.calls.len(), 1);
    assert_eq!(draws.calls[0].condition, Condition::term("swapvar_hair", Compare::Eq, 0));
}

#[test]
fn a_flag_whose_name_prefixes_another_is_not_mistaken_for_it() {
    let draws = draws(
        "[Constants]\n\
         global persist $hair = 0\n\
         \n\
         [Present]\n\
         run = CommandListProcessToggles\n\
         \n\
         [CommandListProcessToggles]\n\
         $draw_component_1 = ($hair == 0)\n\
         $draw_component_1_002 = ($hair == 1)\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $draw_component_1_002\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(draws.calls[0].condition, Condition::term("hair", Compare::Eq, 1));
}

#[test]
fn a_flag_compared_against_a_number_is_the_switch_it_is_computed_from() {
    let draws = draws(
        "[Constants]\n\
         global persist $hair = 0\n\
         \n\
         [Present]\n\
         run = CommandListProcessToggles\n\
         \n\
         [CommandListProcessToggles]\n\
         $flag = ($hair == 0)\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $flag == 1\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(draws.calls[0].condition, Condition::term("hair", Compare::Eq, 0));
}

#[test]
fn a_flag_assigned_twice_in_one_section_takes_the_last() {
    let draws = draws(
        "[Constants]\n\
         global persist $hair = 0\n\
         \n\
         [Present]\n\
         run = CommandListProcessToggles\n\
         \n\
         [CommandListProcessToggles]\n\
         $flag = ($hair == 0)\n\
         $flag = ($hair == 1)\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $flag\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(draws.calls[0].condition, Condition::term("hair", Compare::Eq, 1));
}

#[test]
fn a_flag_assigned_in_two_sections_holds_what_the_one_run_last_left() {
    let draws = draws(
        "[Constants]\n\
         global persist $hair = 0\n\
         \n\
         [Present]\n\
         run = CommandListInitDrawVar\n\
         run = CommandListProcessToggles\n\
         \n\
         [CommandListInitDrawVar]\n\
         $flag = ($hair == 0)\n\
         \n\
         [CommandListProcessToggles]\n\
         $flag = ($hair == 1)\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $flag\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(draws.calls[0].condition, Condition::term("hair", Compare::Eq, 1));
}

#[test]
fn a_flag_set_by_a_command_list_run_conditionally_carries_that_condition() {
    let draws = draws(
        "[Constants]\n\
         global persist $hair = 0\n\
         global persist $mode = 0\n\
         \n\
         [CommandListSetFlags]\n\
         $flag = ($hair == 1)\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $mode == 1\n\
         run = CommandListSetFlags\n\
         endif\n\
         if $flag\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(draws.calls[0].condition, Condition::term("hair", Compare::Eq, 1).and(&Condition::term("mode", Compare::Eq, 1)));
}

#[test]
fn a_flag_set_by_a_command_list_run_unconditionally_is_kept() {
    let draws = draws(
        "[Constants]\n\
         global persist $hair = 0\n\
         \n\
         [Present]\n\
         run = CommandListSetFlags\n\
         \n\
         [CommandListSetFlags]\n\
         $flag = ($hair == 1)\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $flag\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(draws.calls[0].condition, Condition::term("hair", Compare::Eq, 1));
}

#[test]
fn a_flag_assigned_inside_a_branch_carries_the_branch() {
    let draws = draws(
        "[Constants]\n\
         global persist $hair = 0\n\
         global persist $mode = 0\n\
         \n\
         [Present]\n\
         run = CommandListProcessToggles\n\
         \n\
         [CommandListProcessToggles]\n\
         if $mode == 1\n\
         $flag = ($hair == 0)\n\
         endif\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $flag\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(draws.calls[0].condition, Condition::term("hair", Compare::Eq, 0).and(&Condition::term("mode", Compare::Eq, 1)));
}

#[test]
fn a_namespaced_file_declares_its_variables_into_the_namespace() {
    let draws = draws(
        "namespace = by_KanouSakura\n\
         \n\
         [Constants]\n\
         global persist $shoulder = 0\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $shoulder == 1\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(
        draws.calls[0].condition,
        Condition::term(r"\by_kanousakura\shoulder", Compare::Eq, 1)
    );
    assert_eq!(draws.constants[0].name, "\\by_kanousakura\\shoulder");
}

#[test]
fn a_namespace_qualifies_only_the_names_its_own_file_declares() {
    let draws = draws(
        "namespace = mine\n\
         \n\
         [Constants]\n\
         global persist $ours = 0\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $\\theirs\\swapvar == 1\n\
         drawindexed = 3, 0, 0\n\
         endif\n\
         if $elsewhere == 1\n\
         drawindexed = 3, 3, 0\n\
         endif\n\
         if $ours == 1\n\
         drawindexed = 3, 6, 0\n\
         endif\n",
    );

    let said: Vec<&Condition> = draws.calls.iter().map(|c| &c.condition).collect();
    assert_eq!(
        said,
        [
            &Condition::term(r"\theirs\swapvar", Compare::Eq, 1),
            &Condition::term("elsewhere", Compare::Eq, 1),
            &Condition::term(r"\mine\ours", Compare::Eq, 1)
        ]
    );
}

#[test]
fn a_file_with_no_namespace_keeps_every_bare_name() {
    let draws = draws(
        "[Constants]\n\
         global persist $hair = 0\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $hair == 1\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(draws.calls[0].condition, Condition::term("hair", Compare::Eq, 1));
    assert_eq!(draws.constants[0].name, "hair");
}

#[test]
fn a_flag_assigned_under_a_bookkeeping_guard_is_expanded() {
    let draws = draws(
        "[Constants]\n\
         global persist $swapvar_horns = 0\n\
         global $managed_slot_id = 1\n\
         \n\
         [Present]\n\
         run = CommandListProcessToggles\n\
         \n\
         [CommandListProcessToggles]\n\
         if $managed_slot_id == $\\modmanageragl\\group_23\\active_slot\n\
         $draw_component_3_052 = ($swapvar_horns == 0)\n\
         endif\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $draw_component_3_052\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(draws.calls[0].condition, Condition::term("swapvar_horns", Compare::Eq, 0));
}

#[test]
fn a_flag_only_an_arm_that_never_runs_sets_leaves_its_draw_never_drawn() {
    for arm in ["else if $mode == 1", "elif $mode == 1"] {
        let draws = draws(&format!(
            "[Constants]\n\
             global persist $hair = 0\n\
             global persist $mode = 0\n\
             global $managed_slot_id = 1\n\
             \n\
             [Present]\n\
             run = CommandListProcessToggles\n\
             \n\
             [CommandListProcessToggles]\n\
             if $managed_slot_id == 1\n\
             {arm}\n\
             $flag = ($hair == 0)\n\
             endif\n\
             \n\
             [TextureOverrideComponent1]\n\
             if $flag\n\
             drawindexed = 3, 0, 0\n\
             endif\n"
        ));

        assert!(draws.calls[0].condition.is_never(), "{arm}");
    }
}

#[test]
fn a_flag_named_outside_ascii_is_refused_as_the_loader_refuses_it() {
    let draws = draws(
        "[Constants]\n\
         global persist $hair = 0\n\
         \n\
         [Present]\n\
         run = CommandListProcessToggles\n\
         \n\
         [CommandListProcessToggles]\n\
         $draw_component_3_003_散件 = ($hair == 2)\n\
         \n\
         [TextureOverrideComponent1]\n\
         if $draw_component_3_003_散件\n\
         drawindexed = 3, 0, 0\n\
         endif\n",
    );

    assert_eq!(draws.calls[0].condition, Condition::always());
}

#[test]
fn a_component_that_runs_a_blending_shader_is_translucent() {
    let parsed = draws(
        "[TextureOverrideComponent3]\nhash = aa\nrun = CustomShaderTransparency_Glass\n\n\
         [CustomShaderTransparency_Glass]\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\n",
    );
    let three = parsed
        .components
        .iter()
        .find(|c| c.id == 3)
        .expect("component 3");
    assert!(three.translucent);
}

#[test]
fn the_shader_may_be_declared_after_the_component_that_runs_it() {
    let parsed = draws(
        "[CustomShaderTransparency]\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\n\n\
         [TextureOverrideComponent1]\nhash = aa\nrun = CustomShaderTransparency\n",
    );
    assert!(
        parsed
            .components
            .iter()
            .find(|c| c.id == 1)
            .unwrap()
            .translucent
    );
}

#[test]
fn a_blending_shader_that_is_not_named_transparency_still_counts() {
    let parsed = draws(
        "[TextureOverrideComponent2]\nhash = aa\nrun = CustomShaderDraw\n\n\
         [CustomShaderDraw]\nblend = ADD BLEND_FACTOR INV_BLEND_FACTOR\n",
    );
    assert!(
        parsed
            .components
            .iter()
            .find(|c| c.id == 2)
            .unwrap()
            .translucent
    );
}

#[test]
fn a_section_named_transparency_that_sets_no_blend_is_not_translucent() {
    let parsed = draws(
        "[TextureOverrideComponent4]\nhash = aa\nrun = CustomShaderTransparency\n\n\
         [CustomShaderTransparency]\nps-t0 = ResourceTexture0\n",
    );
    assert!(
        !parsed
            .components
            .iter()
            .find(|c| c.id == 4)
            .unwrap()
            .translucent
    );
}

#[test]
fn the_opaque_blend_written_longhand_is_not_transparency() {
    let parsed = draws(
        "[TextureOverrideComponent5]\nhash = aa\nrun = CustomShaderDraw\n\n\
         [CustomShaderDraw]\nblend = ADD ONE ZERO\n",
    );
    assert!(
        !parsed
            .components
            .iter()
            .find(|c| c.id == 5)
            .unwrap()
            .translucent
    );
}

#[test]
fn a_component_that_runs_nothing_is_opaque() {
    let parsed = draws("[TextureOverrideComponent0]\nhash = aa\ndrawindexed = 30, 0, 0\n");
    assert!(
        !parsed
            .components
            .iter()
            .find(|c| c.id == 0)
            .unwrap()
            .translucent
    );
}

#[test]
#[ignore = "needs a real mod in TIMBRE_MOD"]
fn what_a_real_mod_draws_see_through() {
    let Ok(root) = std::env::var("TIMBRE_MOD") else {
        panic!("set TIMBRE_MOD")
    };
    let mut stack = vec![std::path::PathBuf::from(root)];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if !path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("ini"))
            {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            let parsed = draws(&String::from_utf8_lossy(&bytes));
            if parsed.calls.is_empty() {
                continue;
            }
            println!(
                "
  {}",
                path.display()
            );
            println!(
                "  {} draws, {} see-through",
                parsed.calls.len(),
                parsed.calls.iter().filter(|c| c.opacity.is_some()).count()
            );
            for c in &parsed.calls {
                if let Some(o) = c.opacity {
                    println!(
                        "    cmp {} opacity {o:.2}  {:>8} indices  {}",
                        c.component,
                        c.count,
                        c.label.clone().unwrap_or_default()
                    );
                }
            }
        }
    }
}


#[test]
#[ignore = "needs a real library in TIMBRE_LIBRARY"]
fn how_many_components_a_real_library_draws_see_through() {
    let Ok(root) = std::env::var("TIMBRE_LIBRARY") else {
        panic!("set TIMBRE_LIBRARY");
    };
    let (mut inis, mut with, mut components, mut translucent) = (0, 0, 0, 0);
    let mut stack = vec![std::path::PathBuf::from(root)];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("ini"))
            {
                let Ok(bytes) = std::fs::read(&path) else {
                    continue;
                };
                let parsed = draws(&String::from_utf8_lossy(&bytes));
                if parsed.components.is_empty() {
                    continue;
                }
                inis += 1;
                components += parsed.calls.len();
                let n = parsed.calls.iter().filter(|c| c.opacity.is_some()).count();
                translucent += n;
                if n > 0 {
                    with += 1;
                }
            }
        }
    }
    println!("\n  {inis} inis with components, {components} components");
    println!(
        "  {with} inis have at least one see-through draw ({:.0}%)",
        100.0 * with as f64 / inis.max(1) as f64
    );
    println!(
        "  {translucent} draws are see-through ({:.1}%)",
        100.0 * translucent as f64 / components.max(1) as f64
    );
}

#[test]
fn a_draw_moved_into_a_blending_section_comes_back_with_its_opacity() {
    let parsed = draws(
        "[TextureOverrideComponent3]
hash = aa
         drawindexed = 100, 0, 0
         run = CustomShaderTSTransparencyC3_0

         [CustomShaderTSTransparencyC3_0]
         blend = ADD BLEND_FACTOR INV_BLEND_FACTOR
         blend_factor[0] = 0.4
blend_factor[1] = 0.4
blend_factor[2] = 0.4
         blend_factor[3] = 1
handling = skip
drawindexed = 30, 500, 0
",
    );
    assert_eq!(parsed.calls.len(), 2, "the moved draw is rendered too");
    let solid = parsed
        .calls
        .iter()
        .find(|c| c.count == 100)
        .expect("the ordinary draw");
    assert_eq!(solid.opacity, None);
    let fade = parsed
        .calls
        .iter()
        .find(|c| c.count == 30)
        .expect("the moved draw");
    assert_eq!(fade.first_index, 500);
    assert_eq!(fade.opacity, Some(0.4));
    assert_eq!(
        fade.component, 3,
        "it belongs to the component that ran it"
    );
}

#[test]
fn the_other_draws_of_the_same_component_stay_solid() {
    let parsed = draws(
        "[TextureOverrideComponent4]
hash = aa
         ; Draw Component 4 lg b
drawindexed = 75474, 255213, 0
         ; Draw Component 4 shoe
drawindexed = 3840, 438507, 0
         ; Draw Component 4 Z
run = CustomShaderTransparency

         [CustomShaderTransparency]
         blend = ADD BLEND_FACTOR INV_BLEND_FACTOR
         blend_factor[0] = 0.5
blend_factor[1] = 0.5
blend_factor[2] = 0.5
         drawindexed = 774, 451275, 0
",
    );
    let fade: Vec<_> = parsed
        .calls
        .iter()
        .filter(|c| c.opacity.is_some())
        .collect();
    assert_eq!(fade.len(), 1, "one of the three, not all three");
    assert_eq!(fade[0].count, 774);
    for solid in parsed.calls.iter().filter(|c| c.opacity.is_none()) {
        assert!(matches!(solid.count, 75474 | 3840), "{} faded", solid.count);
    }
}

#[test]
fn a_moved_draw_keeps_the_condition_it_was_run_under() {
    let parsed = draws(
        "[TextureOverrideComponent4]
hash = aa
         if $leg == 0
run = CustomShaderTransparency
endif

         [CustomShaderTransparency]
         blend = ADD BLEND_FACTOR INV_BLEND_FACTOR
drawindexed = 774, 0, 0
",
    );
    let fade = parsed
        .calls
        .iter()
        .find(|c| c.opacity.is_some())
        .expect("drawn");
    assert!(!fade.condition.is_always(), "it is inside the toggle");
    assert!(fade.condition.holds(&state(&[("leg", 0)])));
    assert!(!fade.condition.holds(&state(&[("leg", 1)])));
}

#[test]
fn rabbitfx_cuts_only_the_draws_between_its_run_and_its_clear_in_that_section() {
    let parsed = draws(
        r"[TextureOverrideComponent4]
hash = aa
drawindexed = 10, 0, 0
Resource\RabbitFX\FXMap = ref ResourceMask
post run = CommandList\RabbitFX\Clear
run = CommandList\RabbitFX\Run
drawindexed = 20, 10, 0
run = CustomShaderTransparency
if $bare == 1
    run = CommandList\RabbitFX\Clear
endif
drawindexed = 25, 200, 0
run = CommandList\RabbitFX\Clear
drawindexed = 50, 300, 0

[TextureOverrideComponent5]
hash = bb
drawindexed = 40, 60, 0

[CustomShaderTransparency]
blend = ADD BLEND_FACTOR INV_BLEND_FACTOR
drawindexed = 30, 30, 0
",
    );
    let cut_of = |first: u32| parsed.calls.iter().find(|c| c.first_index == first).expect("drawn").cut.clone();
    assert_eq!(cut_of(0), None);
    assert!(cut_of(10).is_some_and(|c| c.is_always()));
    assert!(cut_of(30).is_some_and(|c| c.is_always()));
    assert_eq!([0, 1].map(|bare| cut_of(200).is_some_and(|c| c.holds(&state(&[("bare", bare)])))), [true, false]);
    assert_eq!(cut_of(300), None);
    assert_eq!(cut_of(60), None);
}

#[test]
fn a_rabbitfx_run_in_a_command_list_cuts_the_draws_after_the_run_that_reaches_it() {
    let parsed = draws(
        r"[TextureOverrideComponent3]
hash = aa
drawindexed = 10, 0, 0
if $top == 1
    run = CommandListHandleComponent3
endif
drawindexed = 20, 10, 0

[TextureOverrideComponent4]
hash = aa
drawindexed = 40, 60, 0

[CommandListHandleComponent3]
Resource\RabbitFX\FXMap = ref ResourceMask
run = CommandList\RabbitFX\Run
",
    );
    let cut_of = |first: u32| parsed.calls.iter().find(|c| c.first_index == first).expect("drawn").cut.clone();
    assert_eq!(cut_of(0), None);
    let cut = cut_of(10).expect("cut after the list ran");
    assert!(cut.holds(&state(&[("top", 1)])));
    assert!(!cut.holds(&state(&[("top", 0)])));
    assert_eq!(cut_of(60), None);
}

#[test]
fn a_rabbitfx_run_under_a_switch_cuts_only_while_the_switch_holds() {
    let parsed = draws(
        r"[TextureOverrideComponent4]
hash = aa
if $trans == 1
    Resource\RabbitFX\FXMap = ref ResourceMask
    run = CommandList\RabbitFX\Run
endif
drawindexed = 20, 10, 0
",
    );
    let call = parsed.calls.iter().find(|c| c.first_index == 10).expect("drawn");
    assert!(call.condition.is_always());
    let cut = call.cut.as_ref().expect("cut under the switch");
    assert!(cut.holds(&state(&[("trans", 1)])));
    assert!(!cut.holds(&state(&[("trans", 0)])));
}

#[test]
fn a_blend_factor_is_read_as_the_opacity_it_is() {
    let parsed = draws(
        "[TextureOverrideComponent3]\nhash = aa\nrun = CustomShaderTSTransparencyC3_0\n\n\
         [CustomShaderTSTransparencyC3_0]\n\
         blend = ADD BLEND_FACTOR INV_BLEND_FACTOR\n\
         blend_factor[0] = 0.4\nblend_factor[1] = 0.4\nblend_factor[2] = 0.4\n\
         blend_factor[3] = 1\nhandling = skip\ndrawindexed = 30, 0, 0\n",
    );
    assert!(
        parsed
            .components
            .iter()
            .find(|c| c.id == 3)
            .unwrap()
            .translucent
    );
}

#[test]
fn the_alpha_channel_of_a_blend_factor_is_not_part_of_the_opacity() {
    let parsed = draws(
        "[TextureOverrideComponent1]\nhash = aa\nrun = CS\n\n\
         [CS]\nblend = ADD BLEND_FACTOR INV_BLEND_FACTOR\n\
         blend_factor[0] = 0.2\nblend_factor[1] = 0.2\nblend_factor[2] = 0.2\n\
         blend_factor[3] = 1\n",
    );
    let fade = parsed.calls.iter().find(|c| c.opacity.is_some());
    assert_eq!(
        fade.map(|c| c.opacity),
        None,
        "no draw was moved, so nothing to fade"
    );
    assert!(
        parsed
            .components
            .iter()
            .find(|c| c.id == 1)
            .unwrap()
            .translucent
    );
}

#[test]
fn blending_by_source_alpha_states_no_constant_opacity() {
    let parsed = draws(
        "[TextureOverrideComponent2]\nhash = aa\nrun = CS\n\n\
         [CS]\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\n",
    );
    assert!(
        parsed
            .components
            .iter()
            .find(|c| c.id == 2)
            .unwrap()
            .translucent
    );
}

#[test]
fn a_moved_draw_states_which_blend_moved_it() {
    let by_alpha = draws(
        "[TextureOverrideComponent2]\nhash = aa\nrun = CS\n\n\
         [CS]\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\nhandling = skip\n\
         drawindexed = 30, 500, 0\n",
    );
    let fade = by_alpha.calls.first().expect("the moved draw");
    assert_eq!(fade.fade, Some(Fade::SourceAlpha));
    assert_eq!(fade.opacity, None, "the sheet decides, not a constant");

    let by_constant = draws(
        "[TextureOverrideComponent2]\nhash = aa\nrun = CS\n\n\
         [CS]\nblend = ADD BLEND_FACTOR INV_BLEND_FACTOR\n\
         blend_factor[0] = 0.4\nblend_factor[1] = 0.4\nblend_factor[2] = 0.4\n\
         blend_factor[3] = 1\ndrawindexed = 30, 500, 0\n",
    );
    let fade = by_constant.calls.first().expect("the moved draw");
    assert_eq!(fade.fade, Some(Fade::Constant(0.4)));
    assert_eq!(fade.opacity, Some(0.4));

    let ordinary = draws("[TextureOverrideComponent2]\nhash = aa\ndrawindexed = 30, 0, 0\n");
    assert_eq!(ordinary.calls.first().unwrap().fade, None, "solid");
}

#[test]
fn a_blend_by_the_destination_is_named_rather_than_guessed() {
    let parsed = draws(
        "[TextureOverrideComponent3]\nhash = aa\nrun = CS\n\n\
         [CS]\nblend = ADD INV_DEST_ALPHA DEST_ALPHA\nhandling = skip\n\
         drawindexed = 30, 500, 0\n",
    );
    let fade = parsed.calls.first().expect("the moved draw");
    assert_eq!(fade.fade, Some(Fade::Other));
    assert_eq!(fade.opacity, None);
}

#[test]
fn the_opaque_identity_written_longhand_is_not_a_blend() {
    let parsed = draws(
        "[TextureOverrideComponent1]\nhash = aa\ndrawindexed = 10, 0, 0\nrun = CS\n\n\
         [CS]\nblend = ADD ONE ZERO\ndrawindexed = 30, 500, 0\n",
    );
    assert_eq!(parsed.calls.iter().map(|c| (c.first_index, c.fade)).collect::<Vec<_>>(), [(0, None), (500, None)]);
}

#[test]
fn a_constant_beside_a_source_alpha_is_not_its_opacity() {
    let parsed = draws(
        "[TextureOverrideComponent1]\nhash = aa\nrun = CS\n\n\
         [CS]\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\n\
         blend_factor[0] = 0.3\nblend_factor[1] = 0.3\nblend_factor[2] = 0.3\n\
         drawindexed = 30, 0, 0\n",
    );
    assert_eq!(parsed.calls[0].fade, Some(Fade::SourceAlpha));
    assert_eq!(parsed.calls[0].opacity, None);
}

#[test]
fn a_blend_factor_without_a_blend_is_ignored() {
    let parsed = draws(
        "[TextureOverrideComponent4]\nhash = aa\nrun = CS\n\n\
         [CS]\nblend_factor[0] = 0.3\nblend_factor[1] = 0.3\nblend_factor[2] = 0.3\n",
    );
    assert!(
        !parsed
            .components
            .iter()
            .find(|c| c.id == 4)
            .unwrap()
            .translucent
    );
}

#[test]
#[ignore = "walks a real mod library from TIMBRE_LIBRARY"]
fn every_draw_names_the_line_it_was_read_from() {
    let root = std::env::var("TIMBRE_LIBRARY").expect("set TIMBRE_LIBRARY");

    let mut files = 0;
    let mut calls = 0;
    let mut shared = 0;
    let mut unaddressable = Vec::new();
    let mut mismatched = Vec::new();

    for path in crate::tests::inis_under(std::path::Path::new(&root)) {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let source = String::from_utf8_lossy(&bytes);
        let read = draws(&source);
        let addressable = crate::draw_line_numbers(&source);
        let text: Vec<&str> = source.lines().collect();
        files += 1;

        let mut seen = std::collections::BTreeSet::new();
        for call in &read.calls {
            calls += 1;
            let Some(ordinal) = call.ordinal else {
                unaddressable.push((path.clone(), call.first_index));
                continue;
            };
            if !seen.insert(ordinal) {
                shared += 1;
            }
            let line = text[addressable[ordinal]];
            let numbers: Vec<u32> = line
                .split_once('=')
                .map(|(_, v)| v.split(',').filter_map(|n| n.trim().parse().ok()).collect())
                .unwrap_or_default();
            if numbers.first() != Some(&call.count) || numbers.get(1) != Some(&call.first_index) {
                mismatched.push((path.clone(), ordinal, line.trim().to_string()));
            }
        }
    }

    println!("{files} inis, {calls} calls, {shared} sharing a line with another");
    for (path, first) in unaddressable.iter().take(5) {
        println!("  no line for first_index {first} — {}", path.display());
    }
    for (path, ordinal, line) in mismatched.iter().take(5) {
        println!("  ordinal {ordinal} is {line:?} — {}", path.display());
    }

    assert!(files > 100, "only {files} inis read");
    assert!(
        unaddressable.is_empty(),
        "{} calls unaddressable",
        unaddressable.len()
    );
    assert!(
        mismatched.is_empty(),
        "{} calls name the wrong line",
        mismatched.len()
    );
}

#[test]
fn a_buffer_is_what_the_slot_binds_it_as() {
    let ini = "\
[TextureOverrideComponent0]
hash = c7aae00c
match_first_index = 0
match_index_count = 3
run = CommandListOverrideSharedResources
drawindexed = 3, 0, 0

[CommandListOverrideSharedResources]
ib = Resource_a8164aa08f
vb0 = Resource_52cda44115

[Resource_a8164aa08f]
type = Buffer
format = DXGI_FORMAT_R32_UINT
stride = 12
filename = Data/0f/d72ab396ae20.buf

[Resource_52cda44115]
type = Buffer
format = DXGI_FORMAT_R32G32B32_FLOAT
stride = 12
filename = Data/c9/ab4e61452fce.buf
";
    let buffers = draws(ini).buffers;
    assert_eq!(buffers.index.unwrap().file, "Data/0f/d72ab396ae20.buf");
    assert_eq!(buffers.vertex.get(&0).unwrap().file, "Data/c9/ab4e61452fce.buf");
}

#[test]
fn a_picture_named_like_a_colour_buffer_does_not_become_one() {
    let ini = "\
[CommandListOverrideSharedResources]
vb3 = ResourceColorBuffer

[ResourceColorBuffer]
type = Buffer
stride = 4
filename = Meshes/Color.buf

[ResourceBorderColor]
filename = res/Border.png
";
    assert_eq!(draws(ini).buffers.vertex.get(&3).unwrap().file, "Meshes/Color.buf");
}

#[test]
fn restoring_a_saved_slot_is_not_a_binding() {
    let ini = "\
[CommandListOverrideSharedResources]
ResourceBypassVB0 = ref vb0
vb0 = ResourcePositionBuffer

[CommandListCleanupSharedResources]
vb0 = ref ResourceBypassVB0

[ResourcePositionBuffer]
type = Buffer
stride = 12
filename = Meshes/Position.buf
";
    assert_eq!(draws(ini).buffers.vertex.get(&0).unwrap().file, "Meshes/Position.buf");
}

#[test]
fn a_slot_bound_twice_to_the_same_resource_is_one_answer() {
    let ini = "\
[CommandListOverrideSharedResources]
ib = Resource_a8164aa08f

[CommandListSomethingElse]
ib = Resource_a8164aa08f

[Resource_a8164aa08f]
type = Buffer
stride = 12
filename = Data/0f/d72ab396ae20.buf
";
    assert_eq!(draws(ini).buffers.index.unwrap().file, "Data/0f/d72ab396ae20.buf");
}

#[test]
fn a_draw_a_component_hands_to_a_shader_by_variables_is_the_components_under_its_condition() {
    let ini = "\
[Constants]
global persist $panties = 0

[TextureOverrideComponent4]
hash = afa1587c
drawindexed = 26217, 299307, 0
if $panties == 0
    $_1 = 1419
    $_2 = 297300
    run = CustomShaderCullNone
endif

[CustomShaderCullNone]
cull = none
drawindexed= $_1, $_2, 0
$_1 = 0
$_2 = 0
";
    let calls = draws(ini).calls;
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert_eq!((calls[1].component, calls[1].count, calls[1].first_index), (4, 1419, 297300));
    assert!(!calls[1].condition.is_always(), "{:?}", calls[1].condition);
    assert!(calls[1].fade.is_none());
}

#[test]
fn a_shader_handed_a_range_the_component_already_draws_draws_it_once() {
    let ini = "\
[TextureOverrideComponent4]
hash = 8d8097bc
drawindexed = 15021, 220992, 0
$_1 = 15021
$_2 = 220992
run = CustomShaderinvertcull

[CustomShaderinvertcull]
cull = front
drawindexed = $_1, $_2, 0
";
    let calls = draws(ini).calls;
    assert_eq!(calls.len(), 1, "{calls:?}");
}

#[test]
fn a_shader_handed_a_range_another_branch_draws_draws_it_cut_only_where_that_branch_bound_the_mask() {
    let run = "Resource\\RabbitFX\\FXMap = ref ResourceMask\nrun = CommandList\\RabbitFX\\Run\n";
    let shader = "$_1 = 20\n$_2 = 10\nrun = CustomShaderinvertcull\n";
    let cut = |bare: &str, culled: &str| {
        let calls = draws(&format!("[TextureOverrideComponent4]\nhash = aa\nif $cull == 0\n{bare}drawindexed = 20, 10, 0\nelse\n{culled}{shader}endif\n[CustomShaderinvertcull]\ncull = front\ndrawindexed = $_1, $_2, 0\n")).calls;
        [0, 1].map(|cull| calls.iter().filter(|c| c.condition.holds(&state(&[("cull", cull)]))).map(|c| c.cut.as_ref().is_some_and(|cut| cut.holds(&state(&[("cull", cull)])))).collect::<Vec<_>>())
    };
    let named = draws("[TextureOverrideComponent4]\nhash = aa\nif $cull == 1\n$_1 = 20\n$_2 = 10\nrun = CustomShaderinvertcull\nelse\n; Draw Component 4 Body\ndrawindexed = 20, 10, 0\nendif\n[CustomShaderinvertcull]\ncull = front\ndrawindexed = $_1, $_2, 0\n").calls;
    assert!(named.iter().any(|c| c.label.as_deref().is_some_and(|label| label.ends_with("Body"))));
    assert_eq!(cut("", run), [[false], [true]]);
    assert_eq!(cut(run, ""), [[true], [false]]);
}

#[test]
fn a_shader_handed_a_range_drawn_already_binds_its_own_only_where_nothing_drew_it() {
    let wears = |first: &str| {
        let calls = draws(&format!(
            "[Constants]\nglobal persist $a = 0\n[KeyA]\nkey = a\ntype = cycle\n$a = 0, 1\n\
             [TextureOverrideComponent4]\nhash = aa\n{first}ps-t0 = ResourceMask\n$_1 = 20\n$_2 = 10\nrun = CustomShaderinvertcull\n\
             [CustomShaderinvertcull]\ncull = front\ndrawindexed = $_1, $_2, 0\n[ResourceMask]\nfilename = a.dds\n[ResourceMask2]\nfilename = b.dds\n",
        ))
        .calls;
        [0, 1].map(|a| {
            let at = state(&[("a", a)]);
            let ways = calls.iter().filter(|c| c.condition.holds(&at)).flat_map(|c| c.bound.iter().flatten()).filter(|way| way.condition.holds(&at));
            ways.flat_map(|way| way.registers.iter().filter_map(|(_, bound)| bound.clone())).collect::<Vec<_>>()
        })
    };
    let drawn = "ps-t0 = ResourceMask2\ndrawindexed = 20, 10, 0\n";
    assert_eq!(wears(drawn), [["resourcemask2"], ["resourcemask2"]]);
    assert_eq!(wears(&format!("if $a == 0\n{drawn}endif\n")), [["resourcemask2"], ["resourcemask"]]);
}

#[test]
fn a_shader_handed_a_range_under_either_of_two_meshes_draws_each_apart() {
    let calls = draws(
        "[Constants]\nglobal persist $look = 0\n[KeyLook]\nkey = a\ntype = cycle\n$look = 0, 1\n\
         [TextureOverrideComponent4]\nhash = aa\nif $look == 0\nvb0 = ResourceA\nelse\nvb0 = ResourceB\nendif\n$_1 = 20\n$_2 = 10\nrun = CustomShaderinvertcull\n\
         [CustomShaderinvertcull]\ncull = front\ndrawindexed = $_1, $_2, 0\n[ResourceA]\nfilename = a.buf\n[ResourceB]\nfilename = b.buf\n",
    )
    .calls;
    let drawn = |look: i32| calls.iter().filter(|c| c.condition.holds(&state(&[("look", look)]))).count();
    assert_eq!((calls.len(), drawn(0), drawn(1)), (2, 1, 1));
}

#[test]
fn a_shader_handed_a_range_drawn_before_rabbitfx_s_run_draws_it_again_cut() {
    let ini = r"
[TextureOverrideComponent4]
hash = 8d8097bc
drawindexed = 20, 10, 0
Resource\RabbitFX\FXMap = ref ResourceMask
run = CommandList\RabbitFX\Run
$_1 = 20
$_2 = 10
if $cull == 1
    run = CustomShaderinvertcull
endif

[CustomShaderinvertcull]
cull = front
drawindexed = $_1, $_2, 0
";
    let calls = draws(ini).calls;
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert_eq!(calls[0].cut, None);
    assert_eq!([0, 1].map(|cull| calls[1].cut.as_ref().is_some_and(|c| c.holds(&state(&[("cull", cull)])))), [false, true]);
    assert!(calls[1].condition.holds(&state(&[("cull", 1)])));
}

#[test]
#[ignore = "walks a real mod library from TIMBRE_LIBRARY"]
fn every_draw_a_real_library_makes_is_replayed_with_its_buffers() {
    use xxmi_eval::{conditions, Binding, Scene};
    let Ok(root) = std::env::var("TIMBRE_LIBRARY") else {
        panic!("set TIMBRE_LIBRARY to a mods folder");
    };
    let mut paths = Vec::new();
    let mut stack = vec![std::path::PathBuf::from(&root)];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("ini")) {
                paths.push(path);
            }
        }
    }
    paths.sort();
    let mut tally: BTreeMap<String, usize> = BTreeMap::new();
    let mut shown: BTreeMap<String, usize> = BTreeMap::new();
    for path in &paths {
        let text = String::from_utf8_lossy(&std::fs::read(path).unwrap()).into_owned();
        let source = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let document = xxmi_syntax::Document::parse(source.as_bytes(), xxmi_syntax::Origin::Included);
        let program = xxmi_eval::read_document(source, &document, &xxmi_syntax::Optimistic);
        let inputs = xxmi_kinds::inputs(&xxmi_kinds::kinds(&WWMI, &[&program]), &Scene::drawing(&WWMI, &program));
        let found = conditions(&program, &Scene::drawing(&WWMI, &program), &inputs);
        let draws = draws_in(source, &document, &found, &Scene::drawing(&WWMI, &program), (&super::lists::Elsewhere::default(), 0), &Default::default());
        let lines = draw_lines(source, &document);
        let mut files: BTreeMap<String, String> = BTreeMap::new();
        let mut open: Option<String> = None;
        for line in document.lines() {
            match line.kind {
                xxmi_syntax::Kind::Header { name } => open = Some(source[name.from as usize..name.to as usize].to_ascii_lowercase()),
                xxmi_syntax::Kind::Entry { key, value } if source[key.from as usize..key.to as usize].eq_ignore_ascii_case("filename") => {
                    if let Some(section) = &open {
                        files.entry(section.clone()).or_insert_with(|| source[value.from as usize..value.to as usize].trim().to_string());
                    }
                }
                _ => {}
            }
        }
        for call in &draws.calls {
            let Some(line) = call.ordinal.and_then(|at| lines.get(at)).copied() else {
                *tally.entry("no ordinal".into()).or_default() += 1;
                continue;
            };
            let entry = found.entry(&format!("textureoverridecomponent{}", call.component));
            let runs = found.runs(entry, line);
            for (slot, today) in [("ib", draws.buffers.index.as_ref()), ("vb0", draws.buffers.vertex.get(&0))] {
                let at = found.slot(slot);
                let mut held: Vec<Binding> = Vec::new();
                for run in &runs {
                    let binding =
                        run.bound.iter().find(|(had, _)| Some(*had) == at).map_or(Binding::Game, |(_, b)| *b);
                    if !held.contains(&binding) {
                        held.push(binding);
                    }
                }
                let today = today.map(|b| b.file.clone());
                let verdict = match held.as_slice() {
                    [] => "not reached".to_string(),
                    [Binding::Resource(name)] => match (files.get(*name), &today) {
                        (Some(file), Some(was)) if file == was => "one resource, the file today's reader chose".into(),
                        (Some(_), Some(_)) => "one resource, another file than today's".into(),
                        (Some(_), None) => "one resource, today's reader chose none".into(),
                        (None, _) => "one resource that names no file".into(),
                    },
                    [Binding::Game] => "the game's own".into(),
                    [Binding::Null] => "null".into(),
                    [Binding::Unknown] => "unknown".into(),
                    many if many.iter().filter(|b| matches!(b, Binding::Resource(_))).count() > 1 => "several resources".into(),
                    _ => "a resource under some runs only".into(),
                };
                let key = format!("{slot}: {verdict}");
                *tally.entry(key.clone()).or_default() += 1;
                let count = shown.entry(key.clone()).or_default();
                if *count < 3 && !verdict.starts_with("one resource, the file") && !verdict.starts_with("the game") {
                    *count += 1;
                    println!("{key}: {held:?} today {today:?} in {} line {} within {:?}", path.strip_prefix(&root).unwrap().display(), line + 1, found.within(entry, line));
                }
            }
        }
    }
    for (verdict, n) in &tally {
        println!("{n:>7}  {verdict}");
    }
}
