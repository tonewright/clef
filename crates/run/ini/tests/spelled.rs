// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_frameworks::WWMI;
use xxmi_ini::draws;

const OWN: &str = r"namespace = Mine
[TextureOverrideComponent0]
hash = 8d8097bc
ib = Resource\Mine\IndexBuffer
vb0 = Resource\mine\PositionBuffer
drawindexed = 3, 0, 0
[ResourceIndexBuffer]
type = Buffer
format = DXGI_FORMAT_R32_UINT
filename = Index.buf
[ResourcePositionBuffer]
type = Buffer
stride = 12
filename = Position.buf
";

#[test]
fn a_resource_an_ini_spells_in_its_own_namespace_is_the_section_it_declares_and_one_in_another_is_not() {
    let own = draws(&WWMI, OWN).buffers;
    assert_eq!((own.index.unwrap().file.as_str(), own.vertex[&0].file.as_str()), ("Index.buf", "Position.buf"));
    assert_eq!(draws(&WWMI, &OWN.replace(r"namespace = Mine", r"namespace = Other")).buffers.index, None);
    let filled = OWN.replace("vb0 = Resource\\mine\\PositionBuffer", "Resource\\Mine\\Filled = copy Resource\\Mine\\PositionBuffer\nvb0 = Resource\\Mine\\Filled");
    assert_eq!(draws(&WWMI, &filled).buffers.vertex[&0].file, "Position.buf");
}
