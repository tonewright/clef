// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

// WWMI Core's declarations (WWMI-Package 1.1.0), names only: a Core release that declares others changes these, and
// DERIVE with them.
pub(super) const MAIN: &str = "[CommandListUnbindAllRenderTargets]\n";

pub(super) const CORE: &str = r"namespace = WWMIv1
[Constants]
global $wwmi_version = 1.10
global $enable_ib_callbacks = 0
global $enable_mods = 1
global persist $first_run = 1
global $show_compatibility_mode_notification = 0
global $compatibility_mode_switch_time = 0
global $show_user_guide = 0
global $show_hunting_mode_guide = 0
global $mods_display_switch_time = 0
global $object_guid = 0
global $mod_id = 0
global $required_wwmi_version = 0
global $shapekey_vertex_count = 0
global $shapekey_checksum = 0
global $shapekey_checksum_batch0 = 0
global $shapekey_vertex_offset_original_batch0 = 0
global $shapekey_vertex_offset_custom_batch0 = 0
global $shapekey_checksum_batch1 = 0
global $shapekey_vertex_offset_original_batch1 = 0
global $shapekey_vertex_offset_custom_batch1 = 0
global $shapekey_vertex_count_batch0 = 0
global $shapekey_dispatch_size_y_original_batch0 = 0
global $shapekey_vertex_count_batch1 = 0
global $shapekey_dispatch_size_y_original_batch1 = 0
global $shapekey_mode = 0
global $shapekey_id = 0
global $shapekey_value = 0
global $vg_offset = 0
global $vg_count = 0
global $custom_vertex_offset = 0
global $custom_vertex_count = 0
global $custom_mesh_scale = 1.0
global $blend_remap_id = 0
global $weights_per_vertex_count = 0
global $blend_remap_bone_count = 512
global $window_width = 3840
global $window_height = 1600
global persist $enable_compatibility_mode = 0
global $enable_vb0_callbacks = 1
global $component_draw_calls_count = 25
global $in_character_menu = 0
global $in_dressing_room = 0
[CommandListSetShapeKey]
[CommandListDisableShapeKeyOverride]
[CommandListPrintText]
[ResourceTextExample]
[ResourceTextFileExample]
[ResourceTextParamsExample]
[ResourceModName]
[ResourceModAuthor]
[ResourceModDesc]
[ResourceModLink]
[ResourceModLogo]
[ResourceDebugRW]
[ResourceVersionNotification]
[CommandListToggleMods]
[CommandListToggleCompatibilityMode]
[CommandListHideNotification]
[CommandListRegisterMod]
[CommandListFireCallbacks]
[CustomShaderShapeKeySetter]
[CustomShaderShapeKeyOverrider]
[CustomShaderShapeKeyBatchOverrider]
[CustomShaderShapeKeyLoader]
[CommandListLoadShapeKeysBatch]
[CustomShaderShapeKeyMultiplier]
[CustomShaderShapeKeyApplier]
[CustomShaderSkeletonMerger]
[CustomShaderMeshSkinner]
[CustomShaderBlendRemapper]
[CustomShaderSkeletonRemapper]
[CommandListPassWindowInfo]
[CommandListRenderText]
[CustomShaderFormatText]
[CustomShaderRenderText]
[ResourceText]
[ResourceTextParams]
[ResourceFont]
[ResourceTextPosition]
[CommandListRenderGUI]
[ResourceModsDisplayEnabled]
[ResourceModsDisplayDisabled]
[ResourceCompatibilityModeEnabled]
[ResourceCompatibilityModeDisabled]
[ResourceUserGuide]
[ResourceHuntingModeGuide]
[ResourceErrorOldVersionMod]
[ResourceErrorCompatibilityModeDisabled]
[ResourceErrorOldVersionWWMI]
[ResourceErrorIncompatibleVersionRef]
[ResourceErrorIncompatibleVersionModNameRef]
[ResourceUnnamedModName]
[ResourceTopNotificationParams]
[ResourceUserNotificationParams]
[ResourceErrorIncompatibleVersionModNameParams]
[ResourceVersionNotificationParams]
[ResourceUserGuideParams]
[CommandListBackupRestoreVertexTextureSlots]
";
