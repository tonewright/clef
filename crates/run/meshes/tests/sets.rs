// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::fixture::{draws, draws_of};
use xxmi_meshes::by_set;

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


#[test]
fn an_ini_that_draws_two_sets_is_two_draws_each_with_its_own_buffers_and_name() {
    let parts = by_set(&draws(TWO_OBJECTS));
    let names: Vec<&str> = parts.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["body", "leg"]);
    let long = by_set(&draws(&TWO_OBJECTS.replace("Body", "Xyzbody").replace("Leg", "Xyzleg")));
    assert_eq!(long.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["body", "leg"]);
    let (body, leg) = (&parts[0].1, &parts[1].1);
    assert_eq!((body.calls.len(), body.components.len(), body.buffers.vertex[&0].file.as_str()), (1, 1, "BodyPosition.buf"));
    assert_eq!((leg.calls.len(), leg.components.len(), leg.buffers.vertex[&2].file.as_str()), (1, 1, "LegBlend.buf"));
    assert_eq!(leg.buffers.index.as_ref().map(|b| b.file.as_str()), Some("LegA.ib"));
}

#[test]
fn a_draw_from_another_ini_s_buffers_is_no_set_of_its_own_and_lends_no_set_its_index_buffer() {
    let garter = "namespace = Other\n[ResourceFar]\nformat = DXGI_FORMAT_R32_UINT\nfilename = F.ib\n[ResourceFarPosition]\nstride = 40\nfilename = FarPosition.buf\n\
                  [CustomShaderGarter]\nps = G.hlsl\nvb0 = ResourceFarPosition\nib = ResourceFar\ndrawindexed = 3, 0, 0\ndrawindexed = 3, 3, 0\n";
    let body = TWO_OBJECTS.replace("drawindexed = 30, 0, 0", "drawindexed = 30, 0, 0\nrun = CustomShader\\Other\\Garter");
    let parts = by_set(&draws_of(&[&body, garter]).remove(0));
    let indexed: Vec<(&str, Option<&str>)> = parts.iter().map(|(name, set)| (name.as_str(), set.buffers.index.as_ref().map(|b| b.file.as_str()))).collect();
    assert_eq!(indexed, [("body", Some("BodyA.ib")), ("leg", Some("LegA.ib"))]);
}

#[test]
fn an_index_buffer_only_draws_of_no_state_read_is_not_its_set_s() {
    let off = "drawindexed = 30, 0, 0\nib = ResourceBodyBIB\nif 1 == 2\ndrawindexed = 3, 0, 0\ndrawindexed = 3, 3, 0\nendif\n";
    let text = format!("{}[ResourceBodyBIB]\nformat = DXGI_FORMAT_R32_UINT\nfilename = BodyB.ib\n", TWO_OBJECTS.replace("drawindexed = 30, 0, 0\n", off));
    let indexed = |text: &str| by_set(&draws(text))[0].1.buffers.index.as_ref().map(|b| b.file.clone());
    assert_eq!((indexed(&text).as_deref(), indexed(&text.replace("1 == 2", "1 == 1")).as_deref()), (Some("BodyA.ib"), Some("BodyB.ib")));
}

#[test]
fn an_ini_that_draws_one_set_is_itself() {
    let one = draws(&TWO_OBJECTS.replace("ib = ResourceLegAIB", "ib = ResourceBodyAIB"));
    let parts = by_set(&one);
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].0, "");
    assert_eq!(parts[0].1, one);
}

#[test]
fn a_draw_from_the_vertices_another_part_s_section_saved_is_a_mesh_of_its_own_over_that_part_after_every_other() {
    let saved = |from: &str, into: &str, lines: &str| {
        let claims = |part: &str, hash: &str, save: &str| TWO_OBJECTS.replace(&format!("hash = {hash}\nmatch_first_index = 0\n"), &format!("hash = {hash}\nmatch_first_index = 0\nmatch_index_count = {}\n{}", if part == "Body" { 900 } else { 600 }, if part == from { save } else { "" }));
        let hash = if from == "Body" { "d942b3a7" } else { "98ece166" };
        let drawn = if into == "Body" { "drawindexed = 30, 0, 0\n" } else { "drawindexed = 60, 0, 0\n" };
        by_set(&draws(&claims(from, hash, "ResourceSaved = copy vb0\n").replace(drawn, &format!("{drawn}{lines}"))))
    };
    type Read = (String, Vec<u32>, Option<(Option<String>, u32, u32)>);
    let of = |parts: &[(String, xxmi_ini::Draws)]| -> Vec<Read> {
        parts.iter().map(|(name, set)| (name.clone(), set.calls.iter().map(|c| c.count).collect(), set.components[0].copied.clone().map(|c| (c.hash, c.first, c.count)))).collect()
    };
    let copy = |hash: &str, count: u32| Some((Some(String::from(hash)), 0, count));
    let body = saved("Body", "Leg", "ib = ResourceBodyAIB\nvb0 = ResourceSaved\nvb1 = ResourceBodyTexcoord\ndrawindexed = 12, 30, 0\n[ResourceSaved]\n");
    assert_eq!(of(&body), [(String::from("body"), vec![30], None), (String::from("leg"), vec![60], None), (String::from("body3"), vec![12], copy("d942b3a7", 900))]);
    assert_eq!((body[2].1.buffers.index.as_ref().map(|b| b.file.as_str()), body[2].1.buffers.vertex[&0].file.as_str()), (Some("BodyA.ib"), "BodyPosition.buf"));
    let leg = saved("Leg", "Body", "ib = ResourceLegAIB\nvb0 = ResourceSaved\nvb1 = ResourceLegTexcoord\ndrawindexed = 12, 60, 0\n[ResourceSaved]\n");
    assert_eq!(of(&leg), [(String::from("body"), vec![30], None), (String::from("leg"), vec![60], None), (String::from("leg3"), vec![12], copy("98ece166", 600))]);
    let own = saved("Leg", "Leg", "vb0 = ResourceLegPosition\ndrawindexed = 6, 60, 0\nvb0 = ResourceSaved\ndrawindexed = 12, 66, 0\n[ResourceSaved]\n");
    assert_eq!(of(&own), [(String::from("body"), vec![30], None), (String::from("leg"), vec![60, 6, 12], None)]);
}
