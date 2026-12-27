// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_component_that_runs_a_blending_shader_is_translucent() {
    let parsed = draws(
        "[TextureOverrideComponent3]\nhash = aa\nrun = CustomShaderTransparency_Glass\n\n\
         [CustomShaderTransparency_Glass]\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\n",
    );
    let three = parsed
        .components
        .iter()
        .find(|c| c.id == 3)
        .expect("component 3");
    assert!(three.translucent);
}

#[test]
fn the_shader_may_be_declared_after_the_component_that_runs_it() {
    let parsed = draws(
        "[CustomShaderTransparency]\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\n\n\
         [TextureOverrideComponent1]\nhash = aa\nrun = CustomShaderTransparency\n",
    );
    assert!(
        parsed
            .components
            .iter()
            .find(|c| c.id == 1)
            .unwrap()
            .translucent
    );
}

#[test]
fn a_blending_shader_that_is_not_named_transparency_still_counts() {
    let parsed = draws(
        "[TextureOverrideComponent2]\nhash = aa\nrun = CustomShaderDraw\n\n\
         [CustomShaderDraw]\nblend = ADD BLEND_FACTOR INV_BLEND_FACTOR\n",
    );
    assert!(
        parsed
            .components
            .iter()
            .find(|c| c.id == 2)
            .unwrap()
            .translucent
    );
}

#[test]
fn a_section_named_transparency_that_sets_no_blend_is_not_translucent() {
    let parsed = draws(
        "[TextureOverrideComponent4]\nhash = aa\nrun = CustomShaderTransparency\n\n\
         [CustomShaderTransparency]\nps-t0 = ResourceTexture0\n",
    );
    assert!(
        !parsed
            .components
            .iter()
            .find(|c| c.id == 4)
            .unwrap()
            .translucent
    );
}

#[test]
fn the_opaque_blend_written_longhand_is_not_transparency() {
    let parsed = draws(
        "[TextureOverrideComponent5]\nhash = aa\nrun = CustomShaderDraw\n\n\
         [CustomShaderDraw]\nblend = ADD ONE ZERO\n",
    );
    assert!(
        !parsed
            .components
            .iter()
            .find(|c| c.id == 5)
            .unwrap()
            .translucent
    );
}

#[test]
fn a_component_that_runs_nothing_is_opaque() {
    let parsed = draws("[TextureOverrideComponent0]\nhash = aa\ndrawindexed = 30, 0, 0\n");
    assert!(
        !parsed
            .components
            .iter()
            .find(|c| c.id == 0)
            .unwrap()
            .translucent
    );
}

#[test]
fn a_draw_moved_into_a_blending_section_comes_back_with_its_opacity() {
    let parsed = draws(
        "[TextureOverrideComponent3]
hash = aa
         drawindexed = 100, 0, 0
         run = CustomShaderTSTransparencyC3_0

         [CustomShaderTSTransparencyC3_0]
         blend = ADD BLEND_FACTOR INV_BLEND_FACTOR
         blend_factor[0] = 0.4
blend_factor[1] = 0.4
blend_factor[2] = 0.4
         blend_factor[3] = 1
handling = skip
drawindexed = 30, 500, 0
",
    );
    assert_eq!(parsed.calls.len(), 2, "the moved draw is rendered too");
    let solid = parsed
        .calls
        .iter()
        .find(|c| c.count == 100)
        .expect("the ordinary draw");
    assert_eq!(solid.opacity, None);
    let fade = parsed
        .calls
        .iter()
        .find(|c| c.count == 30)
        .expect("the moved draw");
    assert_eq!(fade.first_index, 500);
    assert_eq!(fade.opacity, Some(0.4));
    assert_eq!(
        fade.component, 3,
        "it belongs to the component that ran it"
    );
}

#[test]
fn the_other_draws_of_the_same_component_stay_solid() {
    let parsed = draws(
        "[TextureOverrideComponent4]
hash = aa
         ; Draw Component 4 lg b
drawindexed = 75474, 255213, 0
         ; Draw Component 4 shoe
drawindexed = 3840, 438507, 0
         ; Draw Component 4 Z
run = CustomShaderTransparency

         [CustomShaderTransparency]
         blend = ADD BLEND_FACTOR INV_BLEND_FACTOR
         blend_factor[0] = 0.5
blend_factor[1] = 0.5
blend_factor[2] = 0.5
         drawindexed = 774, 451275, 0
",
    );
    let fade: Vec<_> = parsed
        .calls
        .iter()
        .filter(|c| c.opacity.is_some())
        .collect();
    assert_eq!(fade.len(), 1, "one of the three, not all three");
    assert_eq!(fade[0].count, 774);
    for solid in parsed.calls.iter().filter(|c| c.opacity.is_none()) {
        assert!(matches!(solid.count, 75474 | 3840), "{} faded", solid.count);
    }
}

#[test]
fn a_moved_draw_keeps_the_condition_it_was_run_under() {
    let parsed = draws(
        "[TextureOverrideComponent4]
hash = aa
         if $leg == 0
run = CustomShaderTransparency
endif

         [CustomShaderTransparency]
         blend = ADD BLEND_FACTOR INV_BLEND_FACTOR
drawindexed = 774, 0, 0
",
    );
    let fade = parsed
        .calls
        .iter()
        .find(|c| c.opacity.is_some())
        .expect("drawn");
    assert!(!fade.condition.is_always(), "it is inside the toggle");
    assert!(fade.condition.holds(&state(&[("leg", 0)])));
    assert!(!fade.condition.holds(&state(&[("leg", 1)])));
}

#[test]
fn a_blend_factor_is_read_as_the_opacity_it_is() {
    let parsed = draws(
        "[TextureOverrideComponent3]\nhash = aa\nrun = CustomShaderTSTransparencyC3_0\n\n\
         [CustomShaderTSTransparencyC3_0]\n\
         blend = ADD BLEND_FACTOR INV_BLEND_FACTOR\n\
         blend_factor[0] = 0.4\nblend_factor[1] = 0.4\nblend_factor[2] = 0.4\n\
         blend_factor[3] = 1\nhandling = skip\ndrawindexed = 30, 0, 0\n",
    );
    assert!(
        parsed
            .components
            .iter()
            .find(|c| c.id == 3)
            .unwrap()
            .translucent
    );
}

#[test]
fn the_alpha_channel_of_a_blend_factor_is_not_part_of_the_opacity() {
    let parsed = draws(
        "[TextureOverrideComponent1]\nhash = aa\nrun = CS\n\n\
         [CS]\nblend = ADD BLEND_FACTOR INV_BLEND_FACTOR\n\
         blend_factor[0] = 0.2\nblend_factor[1] = 0.2\nblend_factor[2] = 0.2\n\
         blend_factor[3] = 1\n",
    );
    let fade = parsed.calls.iter().find(|c| c.opacity.is_some());
    assert_eq!(
        fade.map(|c| c.opacity),
        None,
        "no draw was moved, so nothing to fade"
    );
    assert!(
        parsed
            .components
            .iter()
            .find(|c| c.id == 1)
            .unwrap()
            .translucent
    );
}

#[test]
fn blending_by_source_alpha_states_no_constant_opacity() {
    let parsed = draws(
        "[TextureOverrideComponent2]\nhash = aa\nrun = CS\n\n\
         [CS]\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\n",
    );
    assert!(
        parsed
            .components
            .iter()
            .find(|c| c.id == 2)
            .unwrap()
            .translucent
    );
}

#[test]
fn a_moved_draw_states_which_blend_moved_it() {
    let by_alpha = draws(
        "[TextureOverrideComponent2]\nhash = aa\nrun = CS\n\n\
         [CS]\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\nhandling = skip\n\
         drawindexed = 30, 500, 0\n",
    );
    let fade = by_alpha.calls.first().expect("the moved draw");
    assert_eq!(fade.fade, Some(Fade::SourceAlpha));
    assert_eq!(fade.opacity, None, "the sheet decides, not a constant");

    let by_constant = draws(
        "[TextureOverrideComponent2]\nhash = aa\nrun = CS\n\n\
         [CS]\nblend = ADD BLEND_FACTOR INV_BLEND_FACTOR\n\
         blend_factor[0] = 0.4\nblend_factor[1] = 0.4\nblend_factor[2] = 0.4\n\
         blend_factor[3] = 1\ndrawindexed = 30, 500, 0\n",
    );
    let fade = by_constant.calls.first().expect("the moved draw");
    assert_eq!(fade.fade, Some(Fade::Constant(0.4)));
    assert_eq!(fade.opacity, Some(0.4));

    let ordinary = draws("[TextureOverrideComponent2]\nhash = aa\ndrawindexed = 30, 0, 0\n");
    assert_eq!(ordinary.calls.first().unwrap().fade, None, "solid");
}

#[test]
fn a_blend_by_the_destination_is_named_rather_than_guessed() {
    let parsed = draws(
        "[TextureOverrideComponent3]\nhash = aa\nrun = CS\n\n\
         [CS]\nblend = ADD INV_DEST_ALPHA DEST_ALPHA\nhandling = skip\n\
         drawindexed = 30, 500, 0\n",
    );
    let fade = parsed.calls.first().expect("the moved draw");
    assert_eq!(fade.fade, Some(Fade::Other));
    assert_eq!(fade.opacity, None);
}

#[test]
fn the_opaque_identity_written_longhand_is_not_a_blend() {
    let parsed = draws(
        "[TextureOverrideComponent1]\nhash = aa\ndrawindexed = 10, 0, 0\nrun = CS\n\n\
         [CS]\nblend = ADD ONE ZERO\ndrawindexed = 30, 500, 0\n",
    );
    assert_eq!(parsed.calls.iter().map(|c| (c.first_index, c.fade)).collect::<Vec<_>>(), [(0, None), (500, None)]);
}

#[test]
fn a_constant_beside_a_source_alpha_is_not_its_opacity() {
    let parsed = draws(
        "[TextureOverrideComponent1]\nhash = aa\nrun = CS\n\n\
         [CS]\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\n\
         blend_factor[0] = 0.3\nblend_factor[1] = 0.3\nblend_factor[2] = 0.3\n\
         drawindexed = 30, 0, 0\n",
    );
    assert_eq!(parsed.calls[0].fade, Some(Fade::SourceAlpha));
    assert_eq!(parsed.calls[0].opacity, None);
}

#[test]
fn a_blend_factor_without_a_blend_is_ignored() {
    let parsed = draws(
        "[TextureOverrideComponent4]\nhash = aa\nrun = CS\n\n\
         [CS]\nblend_factor[0] = 0.3\nblend_factor[1] = 0.3\nblend_factor[2] = 0.3\n",
    );
    assert!(
        !parsed
            .components
            .iter()
            .find(|c| c.id == 4)
            .unwrap()
            .translucent
    );
}
