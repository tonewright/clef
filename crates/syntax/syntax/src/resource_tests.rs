// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Document, Origin, Resource};

#[test]
fn a_resource_s_keys_are_read_trimmed_its_counts_where_they_are_numbers_and_what_it_leaves_out_or_empty_none() {
    let source = "[ResourceArms]\ntype = RWTexture2D \nformat = R8G8B8A8_UNORM\nfilename =\nwidth = 1024\nheight = many\nstride = wide\n[ResourceBones]\ntype = Buffer\nstride = 8\narray = 4\nfilename = Bones.buf\ndata = 1 2 3 4\n";
    let document = Document::parse(source.as_bytes(), Origin::Main);
    let arms = Resource::named(&document, "resourcearms").unwrap();
    assert_eq!((arms.kind.as_deref(), arms.format.as_deref(), arms.width.as_deref(), arms.height.as_deref()), (Some("RWTexture2D"), Some("R8G8B8A8_UNORM"), Some("1024"), Some("many")));
    assert_eq!((arms.file.as_deref(), arms.stride(), arms.array(), arms.data.as_deref()), (None, 0, None, None));
    let bones = Resource::named(&document, "ResourceBones").unwrap();
    assert_eq!((bones.file.as_deref(), bones.stride(), bones.array(), bones.data.as_deref()), (Some("Bones.buf"), 8, Some(4), Some("1 2 3 4")));
    assert_eq!(Resource::named(&document, "ResourceLegs"), None);
}

#[test]
fn a_key_a_resource_states_twice_is_its_first_as_the_loader_reads_it() {
    let document = Document::parse(b"[ResourceCapture]\nformat = R16G16B16A16_FLOAT\nwidth = 256\nformat = R8G8B8A8_UNORM\nwidth = 512\n", Origin::Main);
    let capture = Resource::named(&document, "ResourceCapture").unwrap();
    assert_eq!((capture.format.as_deref(), capture.width.as_deref()), (Some("R16G16B16A16_FLOAT"), Some("256")));
}

#[test]
fn a_texture_a_pass_writes_is_a_texture2d_of_no_file_and_one_element_with_a_size_a_format_and_unordered_access_or_no_bind_flags() {
    let source = "[ResourceBaked]\ntype = Texture2D\nformat = R16G16B16A16_FLOAT\nwidth = 1024\nheight = 512\narray = 1\nbind_flags = shader_resource unordered_access\n";
    let read = |extra: &str| Resource::declared(&Document::parse(format!("{source}{extra}").as_bytes(), Origin::Main), 0).texture();
    assert_eq!(read(""), Some(crate::Texture { width: 1024, height: 512, format: String::from("R16G16B16A16_FLOAT") }));
    for (extra, why) in [("filename = Baked.dds\n", "a file"), ("width = 0\n", "no size"), ("array = 2\n", "an array")] {
        let shadowed = format!("{}{extra}", source.replace(extra.split(" = ").next().unwrap(), "unread"));
        assert_eq!(Resource::declared(&Document::parse(shadowed.as_bytes(), Origin::Main), 0).texture(), None, "{why}");
    }
    let flags = |text: String| Resource::declared(&Document::parse(text.as_bytes(), Origin::Main), 0).texture().is_some();
    assert_eq!((flags(source.replace(" unordered_access", "")), flags(source.replace("bind_flags = shader_resource unordered_access\n", ""))), (false, true));
}

#[test]
fn rows_a_pass_writes_are_an_rwbuffer_or_a_buffer_unordered_or_of_no_bind_flags_of_no_file_with_an_array_and_a_format() {
    let source = "[ResourceMasked]\ntype = RWBuffer\nformat = R32G32B32A32_FLOAT\narray = 256\n";
    let read = |text: &str| Resource::declared(&Document::parse(text.as_bytes(), Origin::Main), 0).rows();
    assert_eq!(read(source), Some(crate::Rows { rows: 256, format: String::from("R32G32B32A32_FLOAT") }));
    assert_eq!(read(&source.replace("RWBuffer", "Buffer\nbind_flags = unordered_access")).map(|rows| rows.rows), Some(256));
    assert_eq!(read(&source.replace("RWBuffer", "Buffer")).map(|rows| rows.rows), Some(256));
    for (text, why) in [
        (source.replace("RWBuffer", "Buffer\nbind_flags = shader_resource"), "not bound for unordered access"),
        (format!("{source}filename = Masked.buf\n"), "a file"),
        (source.replace("array = 256\n", ""), "no array"),
        (source.replace("format = R32G32B32A32_FLOAT\n", ""), "no format"),
        (source.replace("RWBuffer", "RWTexture2D"), "a texture"),
    ] {
        assert_eq!(read(&text), None, "{why}");
    }
}
