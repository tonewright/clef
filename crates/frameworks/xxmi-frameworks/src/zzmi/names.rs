// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

// ZZMI Core's declarations, names only: a Core release that declares others changes these.
pub(super) const MAIN: &str = r"namespace = ZZMIv1
[Constants]
global $version = 0
global $window_width = 3840
global $window_height = 1600
global persist $first_run = 1
global $show_user_guide = 0
global $show_hunting_mode_guide = 0
global $is_legacy = 1
global $check_textures = 2
[CommandListPrintText]
[ResourceTextExample]
[ResourceTextFileExample]
[ResourceTextParamsExample]
[ResourceVersionNotification]
[CommandListSkin]
[CommandListSkinTexture]
[ResourceDebugRW]
[CommandListPassWindowInfo]
[CommandListRenderText]
[CustomShaderFormatText]
[CustomShaderRenderText]
[ResourceText]
[ResourceTextParams]
[ResourceFont]
[ResourceTextPosition]
[CommandListRenderGUI]
[ResourceUserGuide]
[ResourceHuntingModeGuide]
[ResourceErrorOldVersionZZMI]
[ResourceTopNotificationParams]
[ResourceUserNotificationParams]
[ResourceErrorIncompatibleVersionModNameParams]
[ResourceVersionNotificationParams]
[ResourceUserGuideParams]
";

pub(super) const SLOTFIX: &str = r"namespace = ZZMI
[CommandListSetTextures]
[ResourceDiffuse]
[ResourceNormalMap]
[ResourceLightMap]
[ResourceMaterialMap]
[ResourceGlowGradient]
[ResourceGlowMap]
[ResourceGlowMap2]
[ResourceGlowMap3]
[ResourceWengineFx]
[ResourceWengineFx2]
[ResourceWengineFx3]
[CommandList.Clear.Main]
[ResourceFlatNormalMap]
[ResourceEmptyGlowMap]
";
