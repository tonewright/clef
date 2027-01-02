// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::{Does, Library, List};
use xxmi_answer::role::Role;

use crate::build::Ini;
use crate::roles::{CUTOUTMAP, DIFFUSE, FX, GLOW, LIGHTMAP, MATERIALMAP, NORMALMAP, SPECIALMAP};

pub(crate) const LIBRARY: Library = Library {
    namespace: "rabbitfx",
    slot: None,
    spellings: &[
        ("diffuse", DIFFUSE),
        ("lightmap", LIGHTMAP),
        ("normalmap", NORMALMAP),
        ("materialmap", MATERIALMAP),
        ("cutoutmap", CUTOUTMAP),
        ("specialmap", SPECIALMAP),
        ("glowmap", GLOW),
        ("fxmap", FX),
    ],
    lists: &lists(&[60, 61, 62, 63, 64, 65], &[(17, GLOW), (18, CUTOUTMAP)]),
};

pub(crate) const WITHOUT_REGISTERS: Library = Library { lists: &lists(&[], &[]), ..LIBRARY };

const SHEETS: [Role; 6] = [DIFFUSE, LIGHTMAP, NORMALMAP, MATERIALMAP, CUTOUTMAP, SPECIALMAP];

const EFFECTS: [Role; 2] = [GLOW, FX];

// Hue in degrees, saturation and value in hundredths, brightness as the light's multiple, and how much of the three it
// shifts by. `Run` sets all but the last to 0 for the next glow.
const SHIFTS: [(&str, Option<f64>); 5] =
    [(r"\rabbitfx\brightness", Some(0.0)), (r"\rabbitfx\h", Some(0.0)), (r"\rabbitfx\s", Some(0.0)), (r"\rabbitfx\v", Some(0.0)), (r"\rabbitfx\interpolate", None)];

const fn lists(at: &'static [u32], reads: &'static [(u32, Role)]) -> [List; 4] {
    [
        List { name: "settextures", sets: &SHEETS, at, reads: &[], numbers: &[], does: Does::Binds },
        List { name: "run", sets: &EFFECTS, at: &[], reads, numbers: &SHIFTS, does: Does::Cuts(FX) },
        List { name: "clear", sets: &EFFECTS, at: &[], reads: &[], numbers: &[], does: Does::Ends },
        List { name: "cleartsr", sets: &SHEETS, at, reads: &[], numbers: &[], does: Does::Ends },
    ]
}

pub(crate) const INIS: [Ini; 2] = [Ini { path: "RabbitFX.ini", text: NAMES, main: false }, Ini { path: "deltaTime.ini", text: TIME, main: false }];

pub(crate) const WUWA_FILTERS: [Ini; 1] = [Ini { path: "RabbitFX.ini", text: WUWA_TAGS, main: false }];

// The names RabbitFX 8.4's own inis declare, and nothing they do. Where RabbitFX is not installed the loader
// registers none of them, and a mod that states its roles through it would be read without its textures and cuts.
const NAMES: &str = r"namespace = RabbitFX
[Constants]
persist global $censor = 0
global $menu = 1
global $menuCheck = 1
global $motorbike = 1
global $motorbikeCheck = 1
global $h = 0.0
global $s = 0.0
global $v = 0.0
global $brightness = 1.0
global $interpolate = 1.0
global $RabbitFXID = 1718.1
global $temp217x = 0
global $temp217y = 0
global $temp217z = 0
global $temp217w = 0
global $textureType = -1
global $isLightmap = 0
[ResourceGlowMap]
[ResourceFXMap]
[ResourceDiffuse]
[ResourceLightmap]
[ResourceNormalmap]
[ResourceMaterialmap]
[ResourceCutoutmap]
[ResourceSpecialmap]
[ResourceTempT9]
[ResourceTempT10]
[CommandListRun]
[CommandListSetTextures]
[CommandListClear]
[CommandListClearTSR]
";

const TIME: &str = r"namespace = time
[Constants]
global $deltaTime = 0
global $timeAtLastFrame = 0
";

// The sections of RabbitFX 8.4's Wuthering Waves ini that tag a shader or a texture, as it declares them and nothing it
// does: mods test these values, so a release that moves one is copied again.
const WUWA_TAGS: &str = r"namespace = RabbitFX
[TextureOverrideDiffuseNormalTexture]
match_type = Texture2D
match_format = BC7_TYPELESS
match_width = height
match_height = >1
match_mips = >10
match_bind_flags = shader_resource
filter_index = 1718.3
[TextureOverrideDiffuseNormalTextureLOD]
match_type = Texture2D
match_format = BC7_TYPELESS
match_width = height
match_height = <513
match_mips = <11
match_bind_flags = shader_resource
filter_index = 1718.6
[TextureOverrideChisaSpecialTexture]
match_type = Texture2D
match_format = B8G8R8A8_TYPELESS
match_width = height
match_height = <512
match_mips = >1
match_bind_flags = shader_resource
filter_index = 1718.3
[TextureOverrideMaterialmap]
match_type = Texture2D
match_format = R8_UNORM
match_width = height
match_height = >1
match_mips = >1
match_bind_flags = shader_resource
filter_index = 1718.4
[TextureOverrideMaterialmapHair]
match_type = Texture2D
match_format = BC7_TYPELESS
match_width = height
match_mips = 1
match_bind_flags = shader_resource
filter_index = 1718.4
[TextureOverrideMagicDot]
match_type = Texture2D
match_format = B8G8R8A8_TYPELESS
match_width = height
match_height = 1
match_mips = 1
match_bind_flags = shader_resource
filter_index = 1718.5
[ShaderRegexMain]
shader_model = ps_4_0 ps_5_0
filter_index = 1718.1
[ShaderRegexEye]
shader_model = ps_4_0 ps_5_0
filter_index = 1718.1
[ShaderRegexPrecise]
shader_model = ps_4_0 ps_5_0
filter_index = 1718.1
[ShaderRegexTransparent]
shader_model = ps_4_0 ps_5_0
filter_index = 1718.1
[ShaderRegexSingleOutput]
shader_model = ps_4_0 ps_5_0
filter_index = 1718.1
[ShaderRegexOutline]
shader_model = ps_4_0 ps_5_0
filter_index = 1718.1
[ShaderRegexTexturelessOutline]
shader_model = ps_4_0 ps_5_0
filter_index = 1718.1
";
