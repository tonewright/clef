// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::{Does, Library, List};

use crate::roles::{DIFFUSE, GLOW, GLOWGRADIENT, LIGHTMAP, MATERIALMAP, NORMALMAP, WENGINEFX};

pub(crate) const LIBRARY: Library = Library {
    namespace: "zzmi",
    slot: None,
    spellings: &[
        ("diffuse", DIFFUSE),
        ("normalmap", NORMALMAP),
        ("lightmap", LIGHTMAP),
        ("materialmap", MATERIALMAP),
        ("glowgradient", GLOWGRADIENT),
        ("glowmap", GLOW),
        ("glowmap2", GLOW),
        ("glowmap3", GLOW),
        ("wenginefx", WENGINEFX),
        ("wenginefx2", WENGINEFX),
        ("wenginefx3", WENGINEFX),
    ],
    lists: &[List { name: "settextures", sets: &[DIFFUSE, NORMALMAP, LIGHTMAP, MATERIALMAP, GLOWGRADIENT, GLOW, WENGINEFX], at: &[], reads: &[], numbers: &[], does: Does::Binds }],
};
