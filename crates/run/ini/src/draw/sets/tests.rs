// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::fixture::draws;

const TWO_OBJECTS: &str = "\
[TextureOverrideBodyBlend]
hash = 9e4b673e
handling = skip
vb1 = ResourceBodyTexcoord
vb2 = ResourceBodyBlend
vb0 = ResourceBodyPosition
[TextureOverrideBodyTexcoord]
hash = 774b873a
vb1 = ResourceBodyTexcoord
[TextureOverrideLegBlend]
hash = 350e55b3
vb1 = ResourceLegTexcoord
vb2 = ResourceLegBlend
vb0 = ResourceLegPosition
[TextureOverrideBodyA]
hash = d942b3a7
match_first_index = 0
ib = ResourceBodyAIB
drawindexed = 30, 0, 0
[TextureOverrideLegA]
hash = 98ece166
match_first_index = 0
ib = ResourceLegAIB
drawindexed = 60, 0, 0
[ResourceBodyPosition]
stride = 40
filename = BodyPosition.buf
[ResourceBodyBlend]
stride = 32
filename = BodyBlend.buf
[ResourceBodyTexcoord]
stride = 24
filename = BodyTexcoord.buf
[ResourceBodyAIB]
format = DXGI_FORMAT_R32_UINT
filename = BodyA.ib
[ResourceLegPosition]
stride = 40
filename = LegPosition.buf
[ResourceLegBlend]
stride = 32
filename = LegBlend.buf
[ResourceLegTexcoord]
stride = 24
filename = LegTexcoord.buf
[ResourceLegAIB]
format = DXGI_FORMAT_R32_UINT
filename = LegA.ib
";

fn files(call: &crate::draw::DrawCall) -> Vec<Option<&str>> {
    call.source.vertex.iter().map(|b| b.as_ref().map(|b| b.file.as_str())).collect()
}

#[test]
fn an_index_buffer_is_paired_with_the_set_its_resource_is_named_after() {
    let found = draws(TWO_OBJECTS);
    let mut calls: Vec<_> = found.calls.iter().collect();
    calls.sort_by_key(|c| c.count);
    assert_eq!(files(calls[0]), [Some("BodyPosition.buf"), Some("BodyTexcoord.buf"), Some("BodyBlend.buf"), None, None]);
    assert_eq!(files(calls[1]), [Some("LegPosition.buf"), Some("LegTexcoord.buf"), Some("LegBlend.buf"), None, None]);
}

#[test]
fn a_set_another_holds_is_not_a_set_and_each_keeps_its_hash() {
    let found = draws(TWO_OBJECTS);
    let mut hashes: Vec<(&str, Option<&str>)> = found.vertex_sets.iter().map(|s| (s.section.as_str(), s.hash.as_deref())).collect();
    hashes.sort();
    assert_eq!(hashes, [("textureoverridebodyblend", Some("9e4b673e")), ("textureoverridelegblend", Some("350e55b3"))]);
    let body = found.vertex_sets.iter().find(|s| s.section == "textureoverridebodyblend").unwrap();
    assert_eq!((body.hashes[&0].as_str(), body.hashes[&2].as_str()), ("9e4b673e", "9e4b673e"));
}

#[test]
fn a_draw_that_binds_its_own_vertex_buffers_is_not_paired() {
    let own = TWO_OBJECTS.replace("ib = ResourceLegAIB\n", "ib = ResourceLegAIB\nvb0 = ResourceBodyPosition\n");
    let found = draws(&own);
    let leg = found.calls.iter().find(|c| c.count == 60).unwrap();
    assert_eq!(files(leg)[0], Some("BodyPosition.buf"));
    assert_eq!(files(leg)[1], None);
}

#[test]
fn numbered_resources_share_no_name_but_what_stands_before_their_numbers() {
    let named = |names: [&str; 2]| super::prefix(names.map(String::from).iter());
    assert_eq!(named(["resource005", "resource006"]), None);
    assert_eq!(named(["resourcehair105", "resourcehair12"]).as_deref(), Some("resourcehair"));
    assert_eq!(named(["resource11position", "resource11blend"]).as_deref(), Some("resource11"));
}

#[test]
fn a_slot_bound_in_an_override_of_its_own_is_paired_by_its_name_as_the_rest_are() {
    let apart = TWO_OBJECTS.replace("vb1 = ResourceBodyTexcoord
vb2 = ResourceBodyBlend
vb0 = ResourceBodyPosition", "vb2 = ResourceBodyBlend
vb0 = ResourceBodyPosition");
    let found = draws(&apart);
    let body = found.calls.iter().find(|c| c.count == 30).unwrap();
    assert_eq!(files(body), [Some("BodyPosition.buf"), Some("BodyTexcoord.buf"), Some("BodyBlend.buf"), None, None]);
}

fn lone(vb: &str, ib: &str) -> String {
    format!(
        "[TextureOverrideP]
hash = 1
vb0 = Resource{vb}Position
[TextureOverrideQ]
hash = 2
vb0 = Resource{vb}wbPosition
[TextureOverrideD]
hash = 3
match_first_index = 0
ib = Resource{ib}
drawindexed = 30, 0, 0
[Resource{vb}Position]
stride = 40
filename = P.buf
[Resource{vb}wbPosition]
stride = 40
filename = W.buf
[Resource{ib}]
format = DXGI_FORMAT_R32_UINT
filename = I.buf
"
    )
}

#[test]
fn of_resources_that_share_as_much_the_one_with_least_left_over_is_the_objects_own() {
    let found = draws(&lone("Yid11", "Yid11AIB"));
    assert_eq!(files(&found.calls[0])[0], Some("P.buf"));
}

#[test]
fn a_slot_two_resources_stand_equal_for_is_left_unbound() {
    let tied = lone("Yid11", "Yid11AIB").replace("Yid11Position", "Yid11xpPosition").replace("Yid11wbPosition", "Yid11ypPosition");
    assert_eq!(files(&draws(&tied).calls[0])[0], None);
}

#[test]
fn a_name_is_matched_with_its_punctuation_and_case_aside() {
    let found = draws(
        "\
[TextureOverrideHairPosition]
hash = 78043df0
vb0 = Resource340fc999Position
[TextureOverrideHairTexcoord]
hash = 97dde567
vb1 = Resource340fc999Texcoord
[TextureOverrideHairA]
hash = 340fc999
match_first_index = 0
ib = Resource_340FC999_Component1
drawindexed = 30, 0, 0
[Resource340fc999Position]
stride = 40
filename = P.buf
[Resource340fc999Texcoord]
stride = 20
filename = T.buf
[Resource_340FC999_Component1]
format = DXGI_FORMAT_R32_UINT
filename = I.buf
",
    );
    assert_eq!(files(&found.calls[0])[..2], [Some("P.buf"), Some("T.buf")]);
}

#[test]
fn an_index_buffer_rebound_inside_a_part_pairs_the_calls_after_it_with_its_own_set() {
    let rebound = TWO_OBJECTS.replace("drawindexed = 30, 0, 0", "drawindexed = 30, 0, 0\nib = ResourceLegAIB\ndrawindexed = 40, 0, 0");
    let found = draws(&rebound);
    let leg = found.calls.iter().find(|c| c.count == 40).unwrap();
    assert_eq!(files(leg)[0], Some("LegPosition.buf"));
    let body = found.calls.iter().find(|c| c.count == 30).unwrap();
    assert_eq!(files(body)[0], Some("BodyPosition.buf"));
}

#[test]
fn a_variants_index_buffer_is_paired_only_with_the_vertex_buffers_of_its_variant() {
    let found = draws(
        "\
[TextureOverrideP0]
hash = 1
vb0 = ResourceHeadPosition.0
[TextureOverrideP1]
hash = 2
vb0 = ResourceHeadPosition.1
[TextureOverrideD]
hash = 3
match_first_index = 0
ib = ResourceHeadIndex.1
drawindexed = 30, 0, 0
[ResourceHeadPosition.0]
stride = 40
filename = Zero.buf
[ResourceHeadPosition.1]
stride = 40
filename = One.buf
[ResourceHeadIndex.1]
format = DXGI_FORMAT_R32_UINT
filename = I.buf
",
    );
    assert_eq!(files(&found.calls[0])[0], Some("One.buf"));
}

#[test]
fn one_override_binding_a_slot_to_several_resources_offers_each() {
    let found = draws(
        "\
[TextureOverrideP]
hash = 1
vb0 = ResourceHeadPosition.0
vb0 = ResourceHeadPosition.1
[TextureOverrideD]
hash = 3
match_first_index = 0
ib = ResourceHeadIndex.0
drawindexed = 30, 0, 0
ib = ResourceHeadIndex.1
drawindexed = 40, 0, 0
[ResourceHeadPosition.0]
stride = 40
filename = Zero.buf
[ResourceHeadPosition.1]
stride = 40
filename = One.buf
[ResourceHeadIndex.0]
format = DXGI_FORMAT_R32_UINT
filename = I0.buf
[ResourceHeadIndex.1]
format = DXGI_FORMAT_R32_UINT
filename = I1.buf
",
    );
    let at = |count| found.calls.iter().find(|c| c.count == count).map(|c| files(c)[0]);
    assert_eq!((at(30), at(40)), (Some(Some("Zero.buf")), Some(Some("One.buf"))));
}

#[test]
fn buffers_a_command_list_binds_are_the_set_of_the_override_that_runs_it() {
    let found = draws(
        "\
[TextureOverrideHeadPosition]
hash = 7ff000de
run = CommandListHeadPosition
[CommandListHeadPosition]
vb0 = ResourceHeadPosition.0
vb0 = ResourceHeadPosition.1
[TextureOverrideHeadA]
hash = 3
match_first_index = 0
ib = ResourceHeadIndex.1
drawindexed = 30, 0, 0
[ResourceHeadPosition.0]
stride = 40
filename = Zero.buf
[ResourceHeadPosition.1]
stride = 40
filename = One.buf
[ResourceHeadIndex.1]
format = DXGI_FORMAT_R32_UINT
filename = I1.buf
",
    );
    assert_eq!(files(&found.calls[0])[0], Some("One.buf"));
    assert_eq!(found.vertex_sets[0].hash.as_deref(), Some("7ff000de"));
}

#[test]
fn an_index_buffer_a_command_list_binds_is_named_for_pairing_too() {
    let found = draws(
        "\
[TextureOverrideHeadPosition]
hash = 7ff000de
run = CommandListHeadPosition
[CommandListHeadPosition]
vb0 = ResourceHeadPosition.0
vb0 = ResourceHeadPosition.1
[TextureOverrideHeadA]
hash = 3
match_first_index = 0
run = CommandListHeadA
[CommandListHeadA]
ib = ResourceHeadIndex.1
drawindexed = 30, 0, 0
[ResourceHeadPosition.0]
stride = 40
filename = Zero.buf
[ResourceHeadPosition.1]
stride = 40
filename = One.buf
[ResourceHeadIndex.1]
format = DXGI_FORMAT_R32_UINT
filename = I1.buf
",
    );
    assert_eq!(files(&found.calls[0])[0], Some("One.buf"));
}

#[test]
fn a_slot_a_draw_leaves_unbound_is_paired_though_it_binds_others() {
    let partly = TWO_OBJECTS.replace("drawindexed = 30, 0, 0", "drawindexed = 30, 0, 0\nib = ResourceLegAIB\nvb1 = ResourceLegTexcoord\ndrawindexed = 40, 0, 0");
    let found = draws(&partly);
    let leg = found.calls.iter().find(|c| c.count == 40).unwrap();
    assert_eq!(files(leg), [Some("LegPosition.buf"), Some("LegTexcoord.buf"), Some("LegBlend.buf"), None, None]);
}

#[test]
fn each_slot_of_a_set_names_the_hash_of_the_override_that_binds_it() {
    let found = draws(
        "\
[TextureOverrideHeadBlend]
hash = aaaaaaaa
vb2 = ResourceHeadBlend
vb0 = ResourceHeadPosition
[TextureOverrideHeadTexcoord]
hash = bbbbbbbb
vb1 = ResourceHeadTexcoord
[TextureOverrideHeadA]
hash = cccccccc
match_first_index = 0
ib = ResourceHeadAIB
drawindexed = 30, 0, 0
[ResourceHeadPosition]
stride = 40
filename = P.buf
[ResourceHeadTexcoord]
stride = 20
filename = T.buf
[ResourceHeadBlend]
stride = 32
filename = B.buf
[ResourceHeadAIB]
format = DXGI_FORMAT_R32_UINT
filename = I.buf
",
    );
    let hashes: Vec<(u32, &str)> = found.vertex_sets[0].hashes.iter().map(|(slot, hash)| (*slot, hash.as_str())).collect();
    assert_eq!(hashes, [(0, "aaaaaaaa"), (1, "bbbbbbbb"), (2, "aaaaaaaa")]);
}

#[test]
fn the_branches_of_a_draw_type_bind_the_one_set_of_the_object() {
    let found = draws(
        "\
[TextureOverrideHeadBlend]
hash = aaaaaaaa
handling = skip
if DRAW_TYPE == 2 || DRAW_TYPE == 4
\tvb1 = ResourceHeadTexcoord
\tvb2 = ResourceHeadBlend
\tchecktextureoverride = ib
elif DRAW_TYPE == 1
\tvb0 = ResourceHeadPosition
\tvb2 = ResourceHeadBlend
\tDraw = 4, 0
endif
[TextureOverrideHeadA]
hash = cccccccc
match_first_index = 0
ib = ResourceHeadAIB
drawindexed = 30, 0, 0
[ResourceHeadPosition]
stride = 40
filename = P.buf
[ResourceHeadTexcoord]
stride = 20
filename = T.buf
[ResourceHeadBlend]
stride = 32
filename = B.buf
[ResourceHeadAIB]
format = DXGI_FORMAT_R32_UINT
filename = I.buf
",
    );
    assert_eq!(files(&found.calls[0]), [Some("P.buf"), Some("T.buf"), Some("B.buf"), None, None]);
    assert_eq!(found.vertex_sets.len(), 1);
}
