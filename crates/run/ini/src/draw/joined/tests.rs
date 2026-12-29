// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use super::super::DrawCall;
use crate::fixture::draws;

fn wrapped(body: &str) -> String {
    format!("[Constants]\nglobal $mod_enabled = 1\nglobal persist $top = 0\nglobal persist $nip = 0\n[TextureOverrideComponent3]\nhash = 8d8097bc\n{body}\n")
}

fn at(top: i32, nip: i32) -> BTreeMap<String, i32> {
    BTreeMap::from([(String::from("top"), top), (String::from("nip"), nip)])
}

fn drawn(calls: &[DrawCall], top: i32, nip: i32) -> Vec<u32> {
    calls.iter().filter(|c| c.condition.holds(&at(top, nip))).map(|c| c.first_index).collect()
}

#[test]
fn an_object_drawn_in_several_branches_is_one_call_wherever_any_draws_it() {
    let ini = wrapped(
        "if $top == 0\n    ; Draw Component 3 Body\n    drawindexed = 100, 500, 0\n    ; Draw Component 3 Top\n    drawindexed = 20, 0, 0\n\
         elif $top == 1\n    ; Draw Component 3 Top\n    drawindexed = 20, 0, 0\n    ; Draw Component 3 Body\n    drawindexed = 100, 500, 0\n\
         else\n    if $nip == 0\n        ; Draw Component 3 Body\n        drawindexed = 100, 500, 0\n    endif\nendif",
    );
    let calls = draws(&ini).calls;
    assert_eq!(calls.iter().map(|c| (c.first_index, c.label.as_deref())).collect::<Vec<_>>(), [(500, Some("3 Body")), (0, Some("3 Top"))]);
    assert_eq!(drawn(&calls, 0, 0), [500, 0]);
    assert_eq!(drawn(&calls, 1, 0), [500, 0]);
    assert_eq!(drawn(&calls, 2, 0), [500]);
    assert_eq!(drawn(&calls, 2, 1), Vec::<u32>::new());
}

#[test]
fn an_object_first_drawn_in_one_branch_draws_where_another_branch_draws_it_among_the_rest() {
    let ini = wrapped(
        "if $nip == 0\n    drawindexed = 10, 0, 0\n    drawindexed = 10, 100, 0\n\
         else\n    drawindexed = 10, 200, 0\n    drawindexed = 10, 0, 0\n    drawindexed = 10, 100, 0\nendif",
    );
    let calls = draws(&ini).calls;
    assert_eq!((drawn(&calls, 0, 0), drawn(&calls, 0, 1)), (vec![0, 100], vec![200, 0, 100]));
}

#[test]
fn a_layer_taken_back_as_a_run_draws_where_the_ini_draws_it_among_the_runs() {
    let mut found = draws(&wrapped("if $nip == 0
    drawindexed = 10, 0, 0
    drawindexed = 10, 100, 0
else
    drawindexed = 10, 200, 0
    drawindexed = 10, 0, 0
    drawindexed = 10, 100, 0
endif"));
    let mut layer = found.calls.remove(1);
    layer.layer = Some(super::Over::Part);
    found.take_as_run(layer);
    assert_eq!(found.calls.iter().map(|c| (c.first_index, c.layer.is_none())).collect::<Vec<_>>(), [(200, true), (0, true), (100, true)]);
}

#[test]
fn objects_two_branches_draw_in_opposite_orders_keep_the_order_first_seen_and_what_draws_after_both_still_does() {
    let ini = wrapped(
        "if $nip == 0
    drawindexed = 10, 100, 0
    drawindexed = 10, 0, 0
    drawindexed = 10, 300, 0
             else
    drawindexed = 10, 200, 0
    drawindexed = 10, 0, 0
    drawindexed = 10, 100, 0
    drawindexed = 10, 300, 0
endif",
    );
    let calls = draws(&ini).calls;
    assert_eq!(calls.iter().map(|c| c.first_index).collect::<Vec<_>>(), [200, 100, 0, 300]);
}

#[test]
fn a_range_drawn_under_another_name_fade_or_cut_stays_its_own_call() {
    let ini = wrapped(
        "if $top == 0\n    ; Draw Component 3 Body\n    drawindexed = 100, 500, 0\n\
         else\n    ; Draw Component 3 Skin\n    drawindexed = 100, 500, 0\nendif",
    );
    let calls = draws(&ini).calls;
    assert_eq!(calls.iter().map(|c| c.label.as_deref()).collect::<Vec<_>>(), [Some("3 Body"), Some("3 Skin")]);

    let unnamed = wrapped("if $top == 0\n    drawindexed = 100, 500, 0\nelse\n    drawindexed = 100, 500, 0\nendif");
    let calls = draws(&unnamed).calls;
    assert_eq!(calls.len(), 1);
    assert!([0, 1, 5].iter().all(|&top| calls[0].condition.holds(&at(top, 0))));
}

#[test]
fn a_draw_under_a_shader_of_its_own_reading_other_bones_than_its_part_s_draw_is_no_layer_of_it() {
    let ini = |layer: &str| wrapped(&format!("match_first_index = 100\nmatch_index_count = 30\nvs-cb3 = ResourceA\ndrawindexed = 30, 100, 0\n{layer}run = CustomShaderOil\n[CustomShaderOil]\nps = Oil.hlsl\ndrawindexed = 30, 100, 0\n[ResourceA]\n[ResourceB]"));
    let layered = |layer: &str| draws(&ini(layer)).layers.len();
    assert_eq!((layered(""), layered("vs-cb3 = ResourceB\n")), (1, 0));
}

#[test]
fn an_object_drawn_in_several_branches_wears_what_each_branch_bound() {
    let ini = wrapped("if $top == 0\n    ps-t0 = ResourceA\n    drawindexed = 100, 500, 0\nelse\n    drawindexed = 100, 500, 0\nendif\n[ResourceA]\nfilename = a.dds");
    let calls = draws(&ini).calls;
    assert_eq!(calls.len(), 1);
    let worn = |top: i32| -> Vec<String> {
        let bound = calls[0].bound.as_ref().expect("its ways followed");
        bound.iter().filter(|b| b.condition.holds(&at(top, 0))).flat_map(|b| b.registers.iter().filter_map(|(_, r)| r.clone())).collect()
    };
    assert_eq!((worn(0), worn(1)), (vec![String::from("resourcea")], Vec::new()));
}

#[test]
fn an_object_cut_where_a_run_bound_the_mask_is_one_call_cut_there() {
    let ini = wrapped(
        "if $top == 0\n    Resource\\RabbitFX\\FXMap = ref ResourceMask\n    run = CommandList\\RabbitFX\\Run\n    ; Draw Component 3 Body\n    drawindexed = 100, 500, 0\n\
         else\n    ; Draw Component 3 Body\n    drawindexed = 100, 500, 0\nendif",
    );
    let calls = draws(&ini).calls;
    assert_eq!(calls.len(), 1);
    let cut = calls[0].cut.as_ref().expect("cut where the run ran");
    assert!(cut.holds(&at(0, 0)) && !cut.holds(&at(1, 0)));
    assert_eq!(drawn(&calls, 1, 0), [500]);
}

#[test]
fn an_object_an_ini_building_a_palette_draws_in_several_branches_draws_each_branchs_files_under_its_branch() {
    let theirs = "namespace = Theirs\n[CommandListBuild]\ncs-u0 = ResourceCurrent\nrun = CustomShaderB\n[CustomShaderB]\ncs = b.hlsl\ndispatch = 1, 1, 1\n[ResourceCurrent]\n\
         [ResourceI0]\nformat = DXGI_FORMAT_R32_UINT\nfilename = I0.buf\n[ResourceI1]\nformat = DXGI_FORMAT_R32_UINT\nfilename = I1.buf\n[ResourceP0]\nstride = 12\nfilename = P0.buf\n[ResourceP1]\nstride = 12\nfilename = P1.buf\n";
    let theirs_at = |n: u32| format!("    ib = Resource\\Theirs\\I{n}\n    vb0 = Resource\\Theirs\\P{n}\n    drawindexed = 3, 0, 0\n");
    let (own, bare) = (String::from("    drawindexed = 3, 0, 0\n"), String::from("    ib = null\n    drawindexed = 3, 0, 0\n"));
    let drawn = |[first, second, last]: [&String; 3]| -> [Vec<Option<String>>; 3] {
        let part = format!(
            "namespace = Mine\n[Constants]\nglobal persist $v = 0\n[KeyV]\nkey = VK_F1\ntype = cycle\n$v = 0,1,2\n[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandList\\Theirs\\Build\nvs-cb4 = ref Resource\\Theirs\\Current\n\
             if $v == 0\n{first}elif $v == 1\n{second}else\n{last}endif\n"
        );
        let read = crate::read_together_beside(&crate::fixture::WWMI, &[(crate::fixture::WWMI.names)()], &[(r"Mods\A\Part\part.ini", &part), (r"Mods\A\Rig\theirs.ini", theirs)], &[], &Default::default(), &Default::default());
        [0, 1, 2].map(|v| {
            let at = BTreeMap::from([(String::from(r"\mine\v"), v)]);
            read.draws[0].calls.iter().filter(|c| c.condition.holds(&at)).map(|c| c.source.index.as_ref().map(|i| i.file.clone())).collect()
        })
    };
    let (zero, one) = (theirs_at(0), theirs_at(1));
    let file = |name: &str| vec![Some(format!("../Rig/{name}.buf"))];
    assert_eq!(drawn([&zero, &one, &bare]), [file("I0"), file("I1"), vec![]]);
    assert_eq!(drawn([&zero, &one, &own]), [file("I0"), file("I1"), vec![None]]);
    assert_eq!(drawn([&own, &bare, &own]), [vec![None], vec![], vec![None]]);
}

#[test]
fn only_overlapping_ranges_cover_a_layer_and_a_gap_stays_open() {
    let layered = |next| {
        let ini = wrapped(&format!("match_first_index = 0
match_index_count = 60
drawindexed = 9, 0, 0
drawindexed = 6, 9, 0
drawindexed = 6, {next}, 0
drawindexed = 9, 21, 0
run = CustomShaderFilm
[CustomShaderFilm]
ps = Film.hlsl
drawindexed = 12, 9, 0"));
        draws(&ini).layers.len()
    };
    assert_eq!((layered(15), layered(18)), (1, 0));
}
