// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::fixture::draws;

#[test]
fn a_binding_names_its_source_past_ref_and_a_word_after_it() {
    let ini = "[CommandListA]\nib = ref ResourceIndex\nvb0 = ResourcePosition ; the position\n\
               [ResourceIndex]\nfilename = Meshes/Index.buf\n[ResourcePosition]\nstride = 12\nfilename = Meshes/Position.buf\n";
    let buffers = draws(ini).buffers;
    assert_eq!(buffers.index.map(|b| b.file).as_deref(), Some("Meshes/Index.buf"));
    assert_eq!(buffers.vertex.get(&0).map(|b| b.file.as_str()), Some("Meshes/Position.buf"));
}

#[test]
fn a_section_s_hash_is_its_first_line_s_as_a_number_and_none_where_that_one_is_no_hash() {
    let ini = "[TextureOverrideA]\nhash = 55667788 ; the body\nhash = 11112222\n[TextureOverrideB]\nhash = C62D648\nhash = 11112222\n";
    let hashes: Vec<(String, String)> = draws(ini).hashes.into_iter().collect();
    assert_eq!(hashes, [("textureoverrideb".into(), "0c62d648".into())]);
}
