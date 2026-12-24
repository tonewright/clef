// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_framework_table::{Extracted, Extraction};

#[test]
fn an_extraction_is_each_components_range_and_the_merged_number_of_each_bone_of_its_palette() {
    let text = r#"{"vb0_hash": "7748c1d8", "vertex_count": 9, "components": [
        {"vertex_offset": 0, "index_offset": 0, "index_count": 6, "vg_offset": 0, "vg_count": 2, "vg_map": {"0": 0, "1": 1}},
        {"vertex_offset": 5, "index_offset": 6, "index_count": 3, "vg_offset": 2, "vg_count": 2, "vg_map": {"0": 1, "1": 3}}]}"#;
    let part = |first, count, groups: [(u32, u32); 2]| Extracted { first, count, groups: BTreeMap::from(groups) };
    assert_eq!((super::read)(text), Ok(Extraction { vertices: 9, parts: vec![part(0, 6, [(0, 0), (1, 1)]), part(6, 3, [(0, 1), (1, 3)])] }));
    assert!((super::read)(r#"{"vertex_count": 9}"#).is_err());
}

#[test]
fn a_piece_is_named_by_its_component_alone_keeps_the_rest_of_its_name_and_is_read_back_by_the_last() {
    let named = |piece| (super::object)(3, piece);
    assert_eq!([named("Skirt"), named("Component 5 Skirt"), named("old component_-12"), named("Component 3")], ["Component 3 Skirt", "Component 3 Skirt", "Component 3 old", "Component 3"]);
    assert_eq!([named("components"), named("Jupe été"), named("a Component 1 b COMPONENT2c")], ["Component 3 components", "Component 3 Jupe été", "Component 3 a  b c"]);
    assert_eq!(["Component 3 Skirt", "a component_-12.001", "Component 1 b COMPONENT2c", "Components", "Skirt 3"].map(super::part), [Some(3), Some(12), Some(2), None, None]);
}
