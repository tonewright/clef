// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn rabbitfx_cuts_only_the_draws_between_its_run_and_its_clear_in_that_section() {
    let parsed = draws(
        r"[TextureOverrideComponent4]
hash = aa
drawindexed = 10, 0, 0
Resource\RabbitFX\FXMap = ref ResourceMask
post run = CommandList\RabbitFX\Clear
run = CommandList\RabbitFX\Run
drawindexed = 20, 10, 0
run = CustomShaderTransparency
if $bare == 1
    run = CommandList\RabbitFX\Clear
endif
drawindexed = 25, 200, 0
run = CommandList\RabbitFX\Clear
drawindexed = 50, 300, 0

[TextureOverrideComponent5]
hash = bb
drawindexed = 40, 60, 0

[CustomShaderTransparency]
blend = ADD BLEND_FACTOR INV_BLEND_FACTOR
drawindexed = 30, 30, 0
",
    );
    let cut_of = |first: u32| parsed.calls.iter().find(|c| c.first_index == first).expect("drawn").cut.clone();
    assert_eq!(cut_of(0), None);
    assert!(cut_of(10).is_some_and(|c| c.is_always()));
    assert!(cut_of(30).is_some_and(|c| c.is_always()));
    assert_eq!([0, 1].map(|bare| cut_of(200).is_some_and(|c| c.holds(&state(&[("bare", bare)])))), [true, false]);
    assert_eq!(cut_of(300), None);
    assert_eq!(cut_of(60), None);
}

#[test]
fn a_rabbitfx_run_in_a_command_list_cuts_the_draws_after_the_run_that_reaches_it() {
    let parsed = draws(
        r"[TextureOverrideComponent3]
hash = aa
drawindexed = 10, 0, 0
if $top == 1
    run = CommandListHandleComponent3
endif
drawindexed = 20, 10, 0

[TextureOverrideComponent4]
hash = aa
drawindexed = 40, 60, 0

[CommandListHandleComponent3]
Resource\RabbitFX\FXMap = ref ResourceMask
run = CommandList\RabbitFX\Run
",
    );
    let cut_of = |first: u32| parsed.calls.iter().find(|c| c.first_index == first).expect("drawn").cut.clone();
    assert_eq!(cut_of(0), None);
    let cut = cut_of(10).expect("cut after the list ran");
    assert!(cut.holds(&state(&[("top", 1)])));
    assert!(!cut.holds(&state(&[("top", 0)])));
    assert_eq!(cut_of(60), None);
}

#[test]
fn a_rabbitfx_run_under_a_switch_cuts_only_while_the_switch_holds() {
    let parsed = draws(
        r"[TextureOverrideComponent4]
hash = aa
if $trans == 1
    Resource\RabbitFX\FXMap = ref ResourceMask
    run = CommandList\RabbitFX\Run
endif
drawindexed = 20, 10, 0
",
    );
    let call = parsed.calls.iter().find(|c| c.first_index == 10).expect("drawn");
    assert!(call.condition.is_always());
    let cut = call.cut.as_ref().expect("cut under the switch");
    assert!(cut.holds(&state(&[("trans", 1)])));
    assert!(!cut.holds(&state(&[("trans", 0)])));
}
