// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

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
fn a_bom_does_not_hide_the_first_section() {
    let ini = "\u{feff}[TextureOverrideComponent0]\ndrawindexed = 10, 0, 0\n";
    assert_eq!(draws(ini).calls.len(), 1);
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
#[ignore = "walks a real mod library from TIMBRE_LIBRARY"]
fn every_draw_names_the_line_it_was_read_from() {
    let root = std::env::var("TIMBRE_LIBRARY").expect("set TIMBRE_LIBRARY");

    let mut files = 0;
    let mut calls = 0;
    let mut shared = 0;
    let mut unaddressable = Vec::new();
    let mut mismatched = Vec::new();

    for path in xxmi_syntax::link::fixture::inis_under(std::path::Path::new(&root)) {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let source = String::from_utf8_lossy(&bytes);
        let read = draws(&source);
        let addressable = xxmi_syntax::draw_line_numbers(&source);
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
