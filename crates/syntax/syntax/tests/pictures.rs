// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::given;

use given::{statements_with, Declared};
use xxmi_syntax::statement::Statement;
use xxmi_syntax::Referent;

const FILTERS: Declared = Declared {
    variables: &["$x"],
    locked: &[],
    sections: &[(Referent::Resource, "ResourceFoo"), (Referent::Filter, "FilterA"), (Referent::Filter, "FilterB")],
};

fn read(line: &str) -> (String, Statement) {
    let source = format!("[Present]\n{line}\n");
    let statement = statements_with(&source, &FILTERS)[0];
    (source, statement)
}

fn unrecognised(line: &str) -> bool {
    read(line).1 == Statement::Unrecognised
}

#[test]
fn a_picture_bind_puts_a_resource_at_the_pixel_shaders_textures_a_declared_filter_names() {
    let (source, statement) = read("ps-t[FilterA] = ref ResourceFoo");
    let Statement::Picture { filter, source: Some(resource), .. } = statement else { panic!("{statement:?}") };
    assert_eq!((&source[filter.from as usize..filter.to as usize], &source[resource.from as usize..resource.to as usize]), ("FilterA", "ResourceFoo"));
    assert!(matches!(read("ps-t[FilterA] = null").1, Statement::Picture { source: None, .. }));
    for line in ["vs-t[FilterA] = ref ResourceFoo", "ps-t[FilterC] = ref ResourceFoo", "ps-t[FilterA] = ps-t0", "ps-t[FilterC] = null"] {
        assert!(unrecognised(line), "{line}");
    }
    assert!(unrecognised("ResourceFoo = ref ps-t[FilterA]"));
}

#[test]
fn a_filter_stands_for_another_filter_or_for_itself_again() {
    assert!(matches!(read("FilterA = ref FilterB").1, Statement::CopyFilter { source: Some(_), .. }));
    assert!(matches!(read("FilterA = null").1, Statement::CopyFilter { source: None, .. }));
    for line in ["FilterA = ref ResourceFoo", "FilterC = null", "FilterA = ref FilterC"] {
        assert!(unrecognised(line), "{line}");
    }
}

#[test]
fn a_filter_is_read_by_its_identity_format_and_confidence_and_nothing_else() {
    for line in ["$x = @FilterA", "$x = FilterA->Format", "$x = filtera->CONFIDENCE", "$x = ResourceFoo->HammingDistance(FilterA)", "$x = ps-t0->FingerprintDistance(FilterA)"] {
        assert!(matches!(read(line).1, Statement::Assign { .. }), "{line}");
    }
    for line in ["$x = FilterA", "$x = @FilterA->Format", "$x = FilterA->HammingDistance(FilterB)", "$x = @FilterC", "ResourceFoo = @FilterA"] {
        assert!(unrecognised(line), "{line}");
    }
}

#[test]
fn run_saves_and_restores_the_pixel_shaders_textures_in_any_case() {
    assert_eq!(read("run = SnapshotInitialTextures").1, Statement::SnapshotTextures);
    assert_eq!(read("run = restoreinitialtextures").1, Statement::RestoreTextures);
    assert!(unrecognised("run = SnapshotInitialTexture"));
}
