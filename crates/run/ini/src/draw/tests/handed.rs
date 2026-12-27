// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_draw_a_component_hands_to_a_shader_by_variables_is_the_components_under_its_condition() {
    let ini = "\
[Constants]
global persist $panties = 0

[TextureOverrideComponent4]
hash = afa1587c
drawindexed = 26217, 299307, 0
if $panties == 0
    $_1 = 1419
    $_2 = 297300
    run = CustomShaderCullNone
endif

[CustomShaderCullNone]
cull = none
drawindexed= $_1, $_2, 0
$_1 = 0
$_2 = 0
";
    let calls = draws(ini).calls;
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert_eq!((calls[1].component, calls[1].count, calls[1].first_index), (4, 1419, 297300));
    assert!(!calls[1].condition.is_always(), "{:?}", calls[1].condition);
    assert!(calls[1].fade.is_none());
}

#[test]
fn a_shader_handed_a_range_the_component_already_draws_draws_it_once() {
    let ini = "\
[TextureOverrideComponent4]
hash = 8d8097bc
drawindexed = 15021, 220992, 0
$_1 = 15021
$_2 = 220992
run = CustomShaderinvertcull

[CustomShaderinvertcull]
cull = front
drawindexed = $_1, $_2, 0
";
    let calls = draws(ini).calls;
    assert_eq!(calls.len(), 1, "{calls:?}");
}

#[test]
fn a_shader_handed_a_range_another_branch_draws_draws_it_cut_only_where_that_branch_bound_the_mask() {
    let run = "Resource\\RabbitFX\\FXMap = ref ResourceMask\nrun = CommandList\\RabbitFX\\Run\n";
    let shader = "$_1 = 20\n$_2 = 10\nrun = CustomShaderinvertcull\n";
    let cut = |bare: &str, culled: &str| {
        let calls = draws(&format!("[TextureOverrideComponent4]\nhash = aa\nif $cull == 0\n{bare}drawindexed = 20, 10, 0\nelse\n{culled}{shader}endif\n[CustomShaderinvertcull]\ncull = front\ndrawindexed = $_1, $_2, 0\n")).calls;
        [0, 1].map(|cull| calls.iter().filter(|c| c.condition.holds(&state(&[("cull", cull)]))).map(|c| c.cut.as_ref().is_some_and(|cut| cut.holds(&state(&[("cull", cull)])))).collect::<Vec<_>>())
    };
    let named = draws("[TextureOverrideComponent4]\nhash = aa\nif $cull == 1\n$_1 = 20\n$_2 = 10\nrun = CustomShaderinvertcull\nelse\n; Draw Component 4 Body\ndrawindexed = 20, 10, 0\nendif\n[CustomShaderinvertcull]\ncull = front\ndrawindexed = $_1, $_2, 0\n").calls;
    assert!(named.iter().any(|c| c.label.as_deref().is_some_and(|label| label.ends_with("Body"))));
    assert_eq!(cut("", run), [[false], [true]]);
    assert_eq!(cut(run, ""), [[true], [false]]);
}

#[test]
fn a_shader_handed_a_range_drawn_already_binds_its_own_only_where_nothing_drew_it() {
    let wears = |first: &str| {
        let calls = draws(&format!(
            "[Constants]\nglobal persist $a = 0\n[KeyA]\nkey = a\ntype = cycle\n$a = 0, 1\n\
             [TextureOverrideComponent4]\nhash = aa\n{first}ps-t0 = ResourceMask\n$_1 = 20\n$_2 = 10\nrun = CustomShaderinvertcull\n\
             [CustomShaderinvertcull]\ncull = front\ndrawindexed = $_1, $_2, 0\n[ResourceMask]\nfilename = a.dds\n[ResourceMask2]\nfilename = b.dds\n",
        ))
        .calls;
        [0, 1].map(|a| {
            let at = state(&[("a", a)]);
            let ways = calls.iter().filter(|c| c.condition.holds(&at)).flat_map(|c| c.bound.iter().flatten()).filter(|way| way.condition.holds(&at));
            ways.flat_map(|way| way.registers.iter().filter_map(|(_, bound)| bound.clone())).collect::<Vec<_>>()
        })
    };
    let drawn = "ps-t0 = ResourceMask2\ndrawindexed = 20, 10, 0\n";
    assert_eq!(wears(drawn), [["resourcemask2"], ["resourcemask2"]]);
    assert_eq!(wears(&format!("if $a == 0\n{drawn}endif\n")), [["resourcemask2"], ["resourcemask"]]);
}

#[test]
fn a_shader_handed_a_range_under_either_of_two_meshes_draws_each_apart() {
    let calls = draws(
        "[Constants]\nglobal persist $look = 0\n[KeyLook]\nkey = a\ntype = cycle\n$look = 0, 1\n\
         [TextureOverrideComponent4]\nhash = aa\nif $look == 0\nvb0 = ResourceA\nelse\nvb0 = ResourceB\nendif\n$_1 = 20\n$_2 = 10\nrun = CustomShaderinvertcull\n\
         [CustomShaderinvertcull]\ncull = front\ndrawindexed = $_1, $_2, 0\n[ResourceA]\nfilename = a.buf\n[ResourceB]\nfilename = b.buf\n",
    )
    .calls;
    let drawn = |look: i32| calls.iter().filter(|c| c.condition.holds(&state(&[("look", look)]))).count();
    assert_eq!((calls.len(), drawn(0), drawn(1)), (2, 1, 1));
}

#[test]
fn a_shader_handed_a_range_drawn_before_rabbitfx_s_run_draws_it_again_cut() {
    let ini = r"
[TextureOverrideComponent4]
hash = 8d8097bc
drawindexed = 20, 10, 0
Resource\RabbitFX\FXMap = ref ResourceMask
run = CommandList\RabbitFX\Run
$_1 = 20
$_2 = 10
if $cull == 1
    run = CustomShaderinvertcull
endif

[CustomShaderinvertcull]
cull = front
drawindexed = $_1, $_2, 0
";
    let calls = draws(ini).calls;
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert_eq!(calls[0].cut, None);
    assert_eq!([0, 1].map(|cull| calls[1].cut.as_ref().is_some_and(|c| c.holds(&state(&[("cull", cull)])))), [false, true]);
    assert!(calls[1].condition.holds(&state(&[("cull", 1)])));
}
