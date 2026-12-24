// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use dxgi_family::ColourSpace;

#[test]
fn each_kept_resource_names_its_file_and_the_space_its_word_says_in_any_case() {
    let ini = "[ResourceA]
color_space = sRGB
filename = a.png
[ResourceB]
filename = b.png
color_space = Linear
[ResourceC]
filename = c.png
color_space = gamma
[ResourceD]
filename = d.png
[ResourceE]
color_space = srgb
[TextureOverrideF]
color_space = srgb
filename = f.png
";
    let document = xxmi_syntax::Document::parse(ini.as_bytes(), xxmi_syntax::Origin::Included);
    let read = super::read(&document);
    let file = |name: &str, space| (String::from(name), space);
    assert_eq!(read, [file("a.png", Some(ColourSpace::Srgb)), file("b.png", Some(ColourSpace::Linear)), file("c.png", None), file("d.png", None)]);
}
