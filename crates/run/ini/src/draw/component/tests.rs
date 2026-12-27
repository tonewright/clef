// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

fn mapped(second: &str, first_body: &str) -> Vec<(Option<u32>, Option<u32>, Option<String>)> {
    tabled(&format!("format = R32G32_UINT\ndata = {second}"), first_body)
}

fn tabled(second: &str, first_body: &str) -> Vec<(Option<u32>, Option<u32>, Option<String>)> {
    let component = |n: u32, body: &str| format!("[TextureOverrideComponent{n}]\nhash = 0a0b0c0d\nmatch_first_index = {}\nmatch_index_count = 3\n{body}drawindexed = 3, {}, 0\n\n", n * 3, n * 3);
    let text = format!("[ResourceMergedSkeleton]\n\n{}{}[ResourceDrawBoneMapComponent0]\nformat = DXGI_FORMAT_R32G32_UINT\ndata = 0 0 1 1 2 2\n\n[ResourceDrawBoneMapComponent1]\n{second}\n", component(0, first_body), component(1, ""));
    crate::fixture::draws(&text).components.into_iter().map(|c| (c.vg_offset, c.vg_count, c.unread_bones)).collect()
}

fn unread(second: &str) -> String {
    tabled(second, "").remove(1).2.unwrap_or_default()
}

#[test]
fn a_components_range_is_its_bone_tables_place_after_the_tables_before_it_where_it_states_none() {
    assert_eq!(mapped("0 3 1 0", ""), [(Some(0), Some(3), None), (Some(3), Some(2), None)]);
    assert_eq!(mapped("0 3 1 0", "vg_offset = 0\nvg_count = 7\n"), [(Some(0), Some(7), None), (None, None, None)]);
}

#[test]
fn bone_tables_that_place_a_bone_past_its_own_slot_give_no_component_a_range() {
    let why = Some(String::from("[ResourceDrawBoneMapComponent1] places bone 1 at 5, neither its own slot 4 nor an earlier component's"));
    assert_eq!(mapped("0 3 1 5", ""), [(None, None, why.clone()), (None, None, why)]);
    assert!(unread("format = r32g32_uint\ndata = 0 3 0 4").ends_with("does not place each of its bones once"));
    assert!(unread("format = R32G32_UINT\ndata = 0 3 1").ends_with("holds no whole pairs of numbers"));
    assert!(unread("format = R32G32_UINT").ends_with("holds no whole pairs of numbers"));
    assert!(unread("format = R16_UINT\ndata = 0 3 1 0").ends_with("is not a table of R32G32_UINT pairs"));
    assert!(unread("format = R32G32_UINT\ndata = 0 3 1 0\n\n[ResourceDrawBoneMapComponent2]\nformat = R32G32_UINT\ndata = 0 5").ends_with("names a component no section draws"));
}
