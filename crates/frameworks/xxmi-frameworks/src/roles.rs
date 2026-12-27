// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The role words the frameworks' libraries and their games' sheets are named by.

use texture_words::TextureWord;
use xxmi_answer::role::Role;

/// The base colour.
pub const DIFFUSE: Role = Role::new(TextureWord::Diffuse.key());
/// The light map: shading bands, metal and areas in its channels.
pub const LIGHTMAP: Role = Role::new(TextureWord::Lightmap.key());
/// The normal map.
pub const NORMALMAP: Role = Role::new(TextureWord::Normalmap.key());
/// The material map, which WuWa reads as an ID map of areas.
pub const MATERIALMAP: Role = Role::new(TextureWord::Materialmap.key());
/// The cutout map: where a part is cut away.
pub const CUTOUTMAP: Role = Role::new(TextureWord::Cutoutmap.key());
/// The special map a library binds beside the others.
pub const SPECIALMAP: Role = Role::new(TextureWord::Specialmap.key());
/// The glow, or emission, map.
pub const GLOW: Role = Role::new(TextureWord::Glow.key());
/// The FX map: where a part is cut, its base colour is kept only where the map keeps it.
pub const FX: Role = Role::new(TextureWord::Fx.key());
/// The hair's painted highlight, `MaskTex`, which WuWa names.
pub const HIGHLIGHT: Role = Role::new(TextureWord::Highlight.key());
/// The mask of a body material's second glow layer, `R_Noise_A_Mask`, which WuWa names.
pub const GLOWMASK: Role = Role::new(TextureWord::Glowmask.key());
/// ZZZ's glow gradient.
pub const GLOWGRADIENT: Role = Role::new(TextureWord::Glowgradient.key());
/// ZZZ's W-Engine effect map.
pub const WENGINEFX: Role = Role::new(TextureWord::Wenginefx.key());
