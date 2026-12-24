// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

const INI: &str = r"
[TextureOverrideComponent0]
hash = 0a0b0c0d
match_first_index = 0
match_index_count = 6
vb0 = ResourcePosition
vb4 = ResourceBlend
ib = ResourceIndex
drawindexed = 6, 0, 0
ib = ResourceTailIndex
drawindexed = 3, 0, 0
ib = ResourceIndex
drawindexed = 6, 6, 0
vb0 = ResourceSkirtPosition
vb4 = ResourceSkinBlend
ib = ResourceSkinIndex
drawindexed = 3, 0, 0
vb0 = ResourceShoePosition
drawindexed = 3, 0, 0
vb0 = ResourceHatPosition
drawindexed = 3, 0, 0
vb0 = ResourceBagPosition
drawindexed = 3, 0, 0

[ResourcePosition]
stride = 12
filename = Position.buf
[ResourceBlend]
stride = 16
filename = Blend.buf
[ResourceIndex]
format = R32_UINT
filename = Index.buf
[ResourceTailIndex]
format = R32_UINT
filename = Tail.buf
[ResourceSkirtPosition]
stride = 12
filename = Skirt.buf
[ResourceShoePosition]
stride = 12
filename = Shoe.buf
[ResourceHatPosition]
stride = 12
filename = Hat.buf
[ResourceBagPosition]
stride = 12
filename = Bag.buf
[ResourceSkinBlend]
stride = 16
filename = Skin.buf
[ResourceSkinIndex]
format = R32_UINT
filename = SkinIndex.buf
";

fn own(ini: &str) -> [Option<String>; 3] {
    let own = crate::fixture::draws(ini).buffers;
    let file = |buffer: Option<&super::Buffer>| buffer.map(|b| b.file.clone());
    [file(own.vertex.get(&0)), file(own.vertex.get(&4)), file(own.index.as_ref())]
}

fn files(named: [&str; 3]) -> [Option<String>; 3] {
    named.map(|file| Some(String::from(file)))
}

#[test]
fn a_meshs_own_buffers_are_those_its_most_drawn_positions_are_drawn_with() {
    assert_eq!(own(INI), files(["Position.buf", "Blend.buf", "Index.buf"]));
    assert_eq!(own(&INI.replace("vb4 = ResourceBlend\n", "")), files(["Position.buf", "Skin.buf", "Index.buf"]));
}
