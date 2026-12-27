// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use crate::draw::{Bound, Input, Param};
use crate::fixture::draws_of;

#[test]
fn a_draw_whose_buffer_sheet_input_and_register_switch_apart_reads_each_of_their_combinations_as_its_own() {
    let switch = |name: &str| format!("[Constants]\nglobal persist ${name} = 0\n[Key{name}]\nkey = {name}\ntype = cycle\n${name} = 0,1\n");
    let either = |name: &str, register: &str| format!("if ${name} == 0\n    {register} = Resource{name}0\nelse\n    {register} = Resource{name}1\nendif\n");
    let held = |name: &str, more: &str| format!("[Resource{name}0]\n{more}filename = {name}0.x\n[Resource{name}1]\n{more}filename = {name}1.x\n");
    let ini = format!(
        "{}{}{}{}[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\n{}{}{}{}run = CustomShaderBody\n\
         [CustomShaderBody]\nps = Body.hlsl\ndrawindexed = 3, 100, 0\n{}{}{}{}",
        switch("i"), switch("s"), switch("b"), switch("n"),
        either("i", "ib"), either("s", "ps-t0"), either("b", "ps-t20"), either("n", "ps-cb4"),
        held("i", "format = DXGI_FORMAT_R32_UINT\n"), held("s", ""), held("b", "type = Buffer\nformat = R32_FLOAT\n"), held("n", ""),
    );
    let read = &draws_of(&[&ini])[0];
    for way in 0..16 {
        let at: BTreeMap<String, i32> = ["i", "s", "b", "n"].iter().enumerate().map(|(k, name)| (name.to_string(), way >> k & 1)).collect();
        let calls: Vec<_> = read.calls.iter().filter(|call| call.condition.holds(&at)).collect();
        let [call] = calls[..] else { panic!("{} calls at {at:?}", calls.len()) };
        let sheets: Vec<_> = call.bound.iter().flatten().filter(|bound| bound.condition.holds(&at)).flat_map(|bound| &bound.registers).cloned().collect();
        let inputs = &call.shaded.as_ref().expect("it is shaded").inputs;
        let input = |register: &str| inputs.iter().find(|(had, _)| had == register).and_then(|(_, input)| match input {
            Input::File(file) | Input::Buffer(file, _) => Some(file.clone()),
            _ => None,
        });
        assert_eq!(call.source.index.as_ref().map(|index| index.file.clone()), Some(format!("i{}.x", at["i"])));
        assert_eq!(sheets, [(0, Some(format!("resources{}", at["s"])))]);
        assert_eq!((input("ps-t20"), input("ps-cb4")), (Some(format!("b{}.x", at["b"])), Some(format!("n{}.x", at["n"]))));
    }
}

const SWITCH: &str = "[Constants]\nglobal persist $x = 0\nglobal $map = 0\n[KeyX]\nkey = x\ntype = cycle\n$x = 0,1\n";

fn worn(ini: &str, x: i32) -> Vec<Bound> {
    let at = BTreeMap::from([(String::from("x"), x)]);
    let calls = draws_of(&[ini]).remove(0).calls;
    calls.into_iter().filter(|call| call.condition.holds(&at)).flat_map(|call| call.bound.unwrap_or_default()).filter(|bound| bound.condition.holds(&at)).collect()
}

#[test]
fn ways_binding_one_buffer_two_passes_write_name_each_its_own_pass() {
    let pass = |name: &str| format!("[CustomShader{name}]\ncs = {name}.hlsl\ncs-u0 = ref ResourceScratch\ndispatch = 4, 1, 1\n");
    let ini = format!(
        "{SWITCH}[TextureOverrideComponent6]\nhash = aa\nmatch_first_index = 600\nhandling = skip\nif $x == 1\n    run = CustomShaderA\nelse\n    run = CustomShaderB\nendif\n\
         ps-cb4 = ref ResourceScratch\ndrawindexed = 3, 600, 0\n[ResourceScratch]\ntype = RWBuffer\nformat = R32G32B32A32_FLOAT\narray = 256\n{}{}",
        pass("A"), pass("B")
    );
    let passes = |x: i32| worn(&ini, x).into_iter().flat_map(|bound| bound.stood).map(|stood| stood.pass).collect::<Vec<_>>();
    assert_eq!((passes(0), passes(1)), (vec![String::from("customshaderb")], vec![String::from("customshadera")]));
}

#[test]
fn ways_a_hash_check_swaps_other_sheets_in_on_carry_each_its_own() {
    let ini = format!(
        "{SWITCH}[TextureOverrideComponent0]\nhash = 11111111\nmatch_first_index = 0\nmatch_index_count = 30\n$map = 0\nchecktextureoverride = ps-t0\n\
         if $map == 1\n    if $x == 1\n        ps-t0 = ref ResourceHair\n    else\n        ps-t0 = ref ResourceCap\n    endif\nendif\ndrawindexed = 30, 0, 0\n\
         [TextureOverrideDiffuse]\nhash = aaaaaaaa\n$map = 1\n[ResourceHair]\nfilename = hair.dds\n[ResourceCap]\nfilename = cap.dds\n"
    );
    let swaps = |x: i32| worn(&ini, x).into_iter().flat_map(|bound| bound.swaps).collect::<Vec<_>>();
    let sheet = |name: &str| vec![(0, vec![(0xaaaa_aaaa, String::from(name))])];
    assert_eq!((swaps(0), swaps(1)), (sheet("resourcecap"), sheet("resourcehair")));
}

#[test]
fn a_parameter_keeps_the_sign_of_its_zero_whatever_an_equal_one_on_another_buffer_has() {
    let ini = "[TextureOverrideComponent0]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 30\nhandling = skip\nvb0 = ResourceP\n\
               ib = ResourceI0\nx88 = 0\nrun = CustomShaderBody\nib = ResourceI1\nx88 = 0 * -1\nrun = CustomShaderBody\n\
               [CustomShaderBody]\nps = Body.hlsl\ndrawindexed = 30, 0, 0\n\
               [ResourceP]\nstride = 12\nfilename = p.buf\n[ResourceI0]\nformat = DXGI_FORMAT_R32_UINT\nfilename = i0.buf\n[ResourceI1]\nformat = DXGI_FORMAT_R32_UINT\nfilename = i1.buf\n";
    let read = draws_of(&[ini]).remove(0);
    let negative = |file: &str| {
        let shaded = read.calls.iter().chain(&read.layers).filter(|call| call.source.index.as_ref().is_some_and(|index| index.file == file)).find_map(|call| call.shaded.as_ref());
        match shaded.expect("it is shaded").params[0].1.rows() {
            [(_, Param::Number(n))] => n.is_sign_negative(),
            rows => panic!("{rows:?}"),
        }
    };
    assert_eq!((negative("i0.buf"), negative("i1.buf")), (false, true));
}
