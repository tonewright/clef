// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::fixture::draws;

fn position(lines: &str) -> Option<String> {
    let ini = format!(
        "namespace = Mine\n[Constants]\nglobal $once = 1\nglobal $x = 0\n[Present]\nif $once\n    run = CustomShaderShape\n    $once = 0\nendif\n\
         [TextureOverrideBlend]\nhash = 15935e48\nhandling = skip\nvb0 = ResourcePos\ndraw = 900, 0\n\
         [TextureOverrideComponent0]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 900\nhandling = skip\ndrawindexed = 3, 0, 0\n\
         [CustomShaderShape]\ncs = S.hlsl\n{lines}\nDispatch = 1, 1, 1\n\
         [ResourcePos]\n[ResourceFile]\nformat = DXGI_FORMAT_R32G32B32_FLOAT\nstride = 12\nfilename = P.buf\n\
         [ResourceOther]\nformat = DXGI_FORMAT_R32G32B32_FLOAT\nstride = 12\nfilename = O.buf\n"
    );
    draws(&ini).buffers.vertex.get(&0).map(|buffer| buffer.file.clone())
}

#[test]
fn a_resource_read_back_from_a_compute_slot_holds_what_the_slot_was_handed() {
    assert_eq!(position("cs-u5 = copy ResourceFile\nResourcePos = ref cs-u5"), Some("P.buf".into()));
    assert_eq!(position("cs-u5 = copy Resource\\Mine\\File\npost Resource\\Mine\\Pos = copy ref cs-u5"), Some("P.buf".into()));
    assert_eq!(position("ResourcePos = copy ResourceFile\ncs-u5 = copy ResourcePos\nResourcePos = ref cs-u5"), Some("P.buf".into()));
    assert_eq!(position("ResourcePos = ref ResourceFile\ncs-u5 = copy ResourceOther\ncs-u5 = null\nResourcePos = ref cs-u5"), Some("P.buf".into()));
}

#[test]
fn a_pass_fills_what_it_writes_from_what_it_reads_at_the_same_register_as_they_stand_when_it_runs() {
    assert_eq!(position("cs-t5 = ResourceFile\ncs-u5 = ResourcePos"), Some("P.buf".into()));
    assert_eq!(position("cs-t5 = ResourceFile\ncs-u5 = ResourcePos\ncs-cb0 = ResourceOther\ncs-u5 = null"), None);
}

#[test]
fn a_resource_is_filled_by_a_ref_or_a_bare_source_but_not_by_its_description_or_null() {
    assert_eq!(position("ResourcePos = ref ResourceFile"), Some("P.buf".into()));
    assert_eq!(position("ResourcePos = ResourceFile\nResourcePos = null"), Some("P.buf".into()));
    assert_eq!(position("ResourcePos = copy_desc ResourceFile"), None);
}

#[test]
fn a_resource_two_sources_fill_is_filled_by_neither_unless_both_come_to_one() {
    assert_eq!(position("ResourcePos = ref ResourceFile\nResourcePos = ref ResourceFile\nResourceFile = ref ResourcePos"), Some("P.buf".into()));
    assert_eq!(position("if $x == 1\nResourcePos = ref ResourceFile\nelse\nResourcePos = ref ResourceOther\nendif"), None);
    assert_eq!(position("if $x == 1\nResourcePos = ref ResourceMid\nelse\nResourcePos = ref ResourceFile\nendif\nResourceMid = ref ResourceFile"), Some("P.buf".into()));
    assert_eq!(position("if $x == 1\nResourcePos = ref ResourceMid\nelse\nResourcePos = ref ResourceFile\nendif\nResourceMid = ref ResourceOther"), None);
    assert_eq!(position("ResourcePos = ref ResourceOther\ncs-t5 = ResourceFile\ncs-u5 = ResourcePos\nrun = CustomShaderNone"), None);
}
