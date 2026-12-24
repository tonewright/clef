// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use crate::draw::{Input, Param, ShaderBuffer};
use crate::fixture::{draws, draws_of};
use crate::DrawCall;

const SHADED: &str = r"
[Constants]
global persist $shoe = 0

[KeyShoe]
type = cycle
key = 1
$shoe = 0,1

[TextureOverrideComponent3]
hash = 12345678
match_first_index = 100
match_index_count = 30
handling = skip
ResourceSaved = ref ps-cb4
ps-t0 = ResourceDiffuse
ps-t3 = ResourceMask
ps-cb4 = ResourceWords
ps-cb13 = ref ResourceSaved
ps-t50 = null
vs-t3 = ResourceMoved
x200 = $shoe
x255 = time * 2
run = CustomShaderBody
if $shoe == 1
    run = CustomShaderWet
endif
ps-cb4 = ref ResourceSaved

[CustomShaderBody]
vs = Shaders/Body.hlsl
ps = Shaders/Body.hlsl
cull = none
drawindexed = 30, 100, 0

[CustomShaderWet]
ps = Shaders/Wet.hlsl
blend = ADD SRC_ALPHA INV_SRC_ALPHA
depth_write_mask = zero
depth_func = equal
mask[0] = 0x7
mask[1] = 0
mask[2] = 0
mask[3] = 0
mask[4] = 0
mask[5] = 0
mask[6] = 0
mask[7] = 0
alpha[0] = ADD ZERO ONE
ps-t11 = ResourceCube
ps-t13 = ResourceFlow
ps-t14 = ResourceDrops
ib = ResourceWetIndex
drawindexed = 12, 0, 0

[CustomShaderMove]
cs = Shaders/Move.hlsl
cs-u0 = ResourceMoved
dispatch = 1, 1, 1

[Present]
run = CustomShaderMove

[ResourceDiffuse]
filename = Textures/Body.dds
[ResourceMask]
filename = Textures/Mask.dds
[ResourceWords]
type = Buffer
stride = 16
filename = Material.buf
[ResourceWetIndex]
type = Buffer
format = DXGI_FORMAT_R32_UINT
filename = WetIndex.buf
[ResourceFlow]
type = Buffer
format = R32G32B32A32_FLOAT
filename = Flow.buf
[ResourceDrops]
type = StructuredBuffer
stride = 16
filename = Drops.buf
[ResourceCube]
type = TextureCube
filename = Shaders/Sky.dds
[ResourceSaved]
[ResourceMoved]
";

fn every(read: &crate::Draws) -> Vec<DrawCall> {
    read.calls.iter().chain(&read.layers).cloned().collect()
}

fn calls() -> Vec<DrawCall> {
    every(&draws(SHADED))
}

#[test]
fn a_draw_under_a_custom_shader_wears_it_with_the_files_its_resources_hold_and_a_sheet_its_reading_follows_is_bound_not_an_input() {
    let calls = calls();
    let body = calls.iter().find(|c| c.layer.is_none()).expect("the body");
    let shaded = body.shaded.as_ref().expect("the body is shaded");
    assert_eq!((shaded.pixel.as_deref(), shaded.inputs.iter().any(|(r, _)| r == "ps-t3")), (Some("Shaders/Body.hlsl"), false));
    assert!(shaded.inputs.contains(&(String::from("ps-cb4"), Input::File(String::from("Material.buf")))), "{:?}", shaded.inputs);
    assert!(body.bound.iter().flatten().any(|b| b.registers.contains(&(3, Some(String::from("resourcemask"))))), "{:?}", body.bound);
    let wet = calls.iter().find_map(|c| c.layer.and(c.shaded.as_ref())).expect("the wet layer");
    let read = |register: &str| wet.inputs.iter().find(|(r, _)| r == register).map(|(_, input)| input.clone());
    assert_eq!(read("ps-t13"), Some(Input::Buffer(String::from("Flow.buf"), ShaderBuffer::Typed(dxgi_family::Element::parse("R32G32B32A32_FLOAT").unwrap()))));
    assert_eq!(read("ps-t14"), Some(Input::Buffer(String::from("Drops.buf"), ShaderBuffer::Other { kind: String::from("StructuredBuffer"), format: String::new() })));
}

#[test]
fn a_resource_holding_a_copy_of_what_a_pass_writes_reads_as_that_pass_s_output() {
    let copied = SHADED.replace("vs-t3 = ResourceMoved\n", "vs-t3 = ref ResourceMovedRead\n").replace("run = CustomShaderMove\n", "run = CustomShaderMove\nif $shoe == 1\n    ResourceMovedRead = copy ResourceMoved\nendif\n").replace("[ResourceMoved]\n", "[ResourceMoved]\ntype = RWBuffer\nfilename = Zero.buf\n") + "[ResourceMovedRead]\n";
    let calls = every(&draws(&copied));
    let body = calls.iter().find(|c| c.layer.is_none()).and_then(|c| c.shaded.as_ref()).expect("the body is shaded");
    assert!(body.inputs.contains(&(String::from("vs-t3"), Input::Computed(String::from("resourcemoved")))), "{:?}", body.inputs);
}

#[test]
fn a_draw_whose_sheet_and_parameter_one_test_sets_is_one_call_wearing_the_parameter_s_rows() {
    let tested = SHADED.replace("ps-t3 = ResourceMask\n", "if $shoe == 0\n    ps-t3 = ResourceMask\n    w254 = 0.3\nelse\n    ps-t3 = ResourceDiffuse\n    w254 = 0.6\nendif\n");
    let calls = every(&draws(&tested));
    let bodies: Vec<&DrawCall> = calls.iter().filter(|c| c.layer.is_none()).collect();
    let [body] = bodies.as_slice() else { panic!("{} calls", bodies.len()) };
    let params = &body.shaded.as_ref().expect("the body is shaded").params;
    let rows = |key: &str| params.iter().find(|(k, _)| k == key).map(|(_, rows)| rows.clone()).unwrap_or_default();
    let Some(Param::Variable(shoe)) = rows("x200").at(&BTreeMap::new()).cloned() else { panic!("{params:?}") };
    let at = |n: i32| rows("w254").at(&BTreeMap::from([(shoe.clone(), n)])).cloned();
    assert_eq!((at(0), at(1)), (Some(Param::Number(0.3)), Some(Param::Number(0.6))));
}

#[test]
fn a_draw_under_a_shader_of_its_own_over_the_vertex_streams_an_earlier_draw_of_its_part_draws_wherever_it_draws_is_a_layer_of_the_last_or_of_the_part_its_draws_hold() {
    let calls = calls();
    let over = |c: &DrawCall| c.layer.map(|over| match over { crate::draw::Over::Run(first, count, _) => (first, count), crate::draw::Over::Part | crate::draw::Over::Placed(_) | crate::draw::Over::Own | crate::draw::Over::Apart => (0, 0) });
    let pixel = |c: &DrawCall| c.shaded.as_ref().and_then(|s| s.pixel.clone());
    assert_eq!(calls.iter().map(over).collect::<Vec<_>>(), [None, Some((100, 30))]);
    assert_eq!(calls.iter().map(pixel).collect::<Vec<_>>(), [Some(String::from("Shaders/Body.hlsl")), Some(String::from("Shaders/Wet.hlsl"))]);
    let nested = "[TextureOverrideComponent3]\nhash = 12345678\nmatch_first_index = 100\nmatch_index_count = 30\ndrawindexed = 30, 100, 0\ndrawindexed = 10, 110, 0\nrun = CustomShaderOil\n[CustomShaderOil]\nps = Oil.hlsl\ndrawindexed = 4, 112, 0\n";
    assert_eq!(every(&draws(nested)).iter().map(over).collect::<Vec<_>>(), [None, None, Some((110, 10))]);
    let pieces = nested.replace("drawindexed = 4, 112, 0", "drawindexed = 40, 100, 0").replace("drawindexed = 30, 100, 0\ndrawindexed = 10, 110, 0", "drawindexed = 20, 100, 0\ndrawindexed = 20, 120, 0");
    assert_eq!(every(&draws(&pieces)).iter().map(|c| c.layer).collect::<Vec<_>>(), [None, None, Some(crate::draw::Over::Part)]);
    let alternatives = "[Constants]
global persist $x = 0
[KeyX]
key = 1
type = cycle
$x = 0,1
".to_string() + &pieces.replace("drawindexed = 20, 120, 0", "if $x == 1
    drawindexed = 20, 120, 0
endif");
    assert!(draws(&alternatives).layers.is_empty());
    let switched = "[Constants]
global persist $x = 0
[KeyX]
key = 1
type = cycle
$x = 0,1
".to_string()
        + &nested.replace("drawindexed = 30, 100, 0
drawindexed = 10, 110, 0", "if $x == 1
    drawindexed = 30, 100, 0
endif").replace("ps = Oil.hlsl", "ps = Oil.hlsl
blend = ADD SRC_ALPHA INV_SRC_ALPHA
ib = ResourceOilIndex")
        + "[ResourceOilIndex]
format = DXGI_FORMAT_R32_UINT
filename = Oil.buf
";
    assert_eq!(every(&draws(&switched)).iter().map(|c| c.layer).collect::<Vec<_>>(), [None, Some(crate::draw::Over::Part)]);
    let alone = SHADED.replace("ib = ResourceWetIndex
drawindexed = 12, 0, 0", "drawindexed = 10, 200, 0");
    assert!(draws(&alone).layers.is_empty() && draws(&alone).calls.iter().any(|c| c.first_index == 200));
}

#[test]
fn a_draw_its_part_reaches_under_a_shader_of_its_own_in_one_pass_and_bare_in_another_is_one_call_wearing_it_unless_it_blends() {
    let ini = |shader: &str| format!("[ShaderOverrideMaterial]
hash = 9061d137d16120bc
filter_index = 1718.1
               [TextureOverrideComponent3]
hash = 12345678
match_first_index = 100
match_index_count = 30
handling = skip
               if ps == 1718.1
    run = CustomShaderBody
else
    run = CommandListDraw
endif
               [CustomShaderBody]
vs = Body.hlsl
ps = Body.hlsl
{shader}run = CommandListDraw
[CommandListDraw]
drawindexed = 30, 100, 0
");
    let worn = |ini: &str| draws(ini).calls.iter().map(|c| c.shaded.as_ref().and_then(|s| s.pixel.clone())).collect::<Vec<_>>();
    assert_eq!(worn(&ini("")), [Some(String::from("Body.hlsl"))]);
    assert_eq!(worn(&ini("blend = ADD ONE ONE
")).len(), 2);
    let switched = ini("").replace("if ps == 1718.1", "if $wet == 1").replace("[ShaderOverrideMaterial]", "[Constants]
global persist $wet = 0
[KeyWet]
key = 1
type = cycle
$wet = 0,1
[ShaderOverrideMaterial]");
    assert_eq!(worn(&switched).len(), 2);
    let dyed = ini("").replace("    run = CustomShaderBody", "    if $dye == 1\n        ps-t0 = ResourceDiffuse\n    endif\n    run = CustomShaderBody").replace("[ShaderOverrideMaterial]", "[Constants]
global persist $dye = 0
[KeyDye]
key = 1
type = cycle
$dye = 0,1
[ResourceDiffuse]
filename = Diffuse.dds
[ShaderOverrideMaterial]");
    assert_eq!(worn(&dyed), [Some(String::from("Body.hlsl"))]);
}

#[test]
fn a_range_drawn_both_sides_by_a_section_naming_no_shader_in_one_pass_and_bare_in_another_is_one_call_both_sides_in_either_order() {
    let ini = |first: &str, second: &str| format!("[ShaderOverrideMaterial]\nhash = 9061d137d16120bc\nfilter_index = 1718.1\n[TextureOverrideComponent3]\nhash = 12345678\nmatch_first_index = 100\nmatch_index_count = 30\nhandling = skip\nif ps == 1718.1\n    {first}\nelse\n    {second}\nendif\n[CustomShaderSides]\ncull = none\ndrawindexed = 30, 100, 0\n");
    let sided = |ini: &str| every(&draws(ini)).iter().map(|c| c.shaded.as_ref().map(|s| (s.two_sided, s.ships()))).collect::<Vec<_>>();
    assert_eq!(sided(&ini("run = CustomShaderSides", "drawindexed = 30, 100, 0")), [Some((true, false))]);
    assert_eq!(sided(&ini("drawindexed = 30, 100, 0", "run = CustomShaderSides")), [Some((true, false))]);
    let listed = ini("; Draw Component 3 Suckers\n    run = CommandListSuckers", "drawindexed = 30, 0, 0").replace("[CustomShaderSides]", "[CommandListSuckers]\nif ps == 1718.1\n    run = CustomShaderSides\nelse\n    drawindexed = 30, 100, 0\nendif\n[CustomShaderSides]");
    let calls = every(&draws(&listed));
    assert_eq!(calls.iter().filter(|c| c.first_index == 100).map(|c| (c.label.as_deref(), c.shaded.as_ref().map(|s| s.two_sided))).collect::<Vec<_>>(), [(Some("3 Suckers"), Some(true))]);
}

#[test]
fn a_range_cut_in_depth_by_a_shader_writing_no_colour_and_shaded_at_equal_depth_by_a_section_naming_none_is_one_call_wearing_the_cut_both_sides_where_either_is() {
    let ini = |cut: &str, shade: &str| format!("[TextureOverrideComponent3]\nhash = 12345678\nmatch_first_index = 100\nmatch_index_count = 30\nhandling = skip\nps-t0 = ResourceLace\nrun = CustomShaderCut\nrun = CustomShaderShade\n[CustomShaderCut]\nps = Cut.hlsl\nmask = 0\n{cut}depth_func = greater_equal\ndepth_write_mask = all\nrun = CommandListLace\n[CustomShaderShade]\n{shade}depth_func = equal\ndepth_write_mask = zero\nrun = CommandListLace\n[CommandListLace]\ndrawindexed = 30, 100, 0\n[ResourceLace]\nfilename = Lace.dds\n");
    let worn = |ini: &str| every(&draws(ini)).iter().map(|c| c.shaded.as_ref().map(|s| (s.pixel.clone(), s.two_sided))).collect::<Vec<_>>();
    let cut = |sides: bool| [Some((Some(String::from("Cut.hlsl")), sides))];
    assert_eq!(worn(&ini("", "")), cut(false));
    assert_eq!(worn(&ini("cull = none\n", "cull = none\n")), cut(true));
    assert_eq!(worn(&ini("", "cull = none\n")), cut(true));
}

#[test]
fn a_pass_with_every_target_null_writes_no_colour_and_one_into_a_depth_of_the_mod_s_own_lands_nowhere() {
    let nulls: String = (0..8).map(|n| format!("o{n} = null\n")).collect();
    let ini = |targets: &str| format!("[TextureOverrideComponent3]\nhash = 12345678\nmatch_first_index = 100\nmatch_index_count = 30\nhandling = skip\nrun = CustomShaderCut\nrun = CustomShaderShade\n[CustomShaderCut]\nps = Cut.hlsl\n{nulls}{targets}depth_write_mask = all\nrun = CommandListLace\n[CustomShaderShade]\ndepth_func = equal\nrun = CommandListLace\n[CommandListLace]\ndrawindexed = 30, 100, 0\n[ResourceLayerDepth]\n");
    let read = |targets: &str| every(&draws(&ini(targets))).iter().map(|c| c.shaded.as_ref().map(|s| (s.pixel.clone(), s.write, s.cuts_depth()))).collect::<Vec<_>>();
    assert_eq!(read(""), [Some((Some(String::from("Cut.hlsl")), Some([0; 8]), true))]);
    assert_eq!(read("od = ResourceLayerDepth\n"), [None]);
    let alone = draws(&ini("od = ResourceLayerDepth\n").replacen("run = CommandListLace", "drawindexed = 30, 100, 0", 1));
    assert!(alone.components.iter().all(|part| part.lost.is_none()) && every(&alone).iter().all(|call| call.shaded.is_none()));
    let field = |rest: &str| ini("").replace(&nulls, &format!("mask = 0\nmask[7] = 0x0f\n{rest}"));
    let masked = |rest: &str| every(&draws(&field(rest))).iter().map(|c| c.shaded.as_ref().is_some_and(|s| s.pixel.is_some())).collect::<Vec<_>>();
    assert_eq!(masked("o7 = ResourceField\nod = ResourceLayerDepth\n"), [false]);
    assert_eq!(masked("o7 = ResourceField\n"), masked("od = ResourceLayerDepth\n"));
    assert!(masked("od = ResourceLayerDepth\n").contains(&true));
    assert_eq!(read("o1 = ResourceLayerDepth\n"), [Some((Some(String::from("Cut.hlsl")), Some([0, 0xF, 0, 0, 0, 0, 0, 0]), false))]);
}


const INK: &str = r"
[Constants]
global $aux = 0
global $cloth = 0

[ShaderOverrideAux2]
hash = 0fbe7ebba08cd1b0
allow_duplicate_hash = overrule
$aux = 2
post $aux = 0

[TextureOverrideComponent3]
hash = 12345678
match_first_index = 100
match_index_count = 30
handling = skip
run = CommandListBegin
if $cloth == 2
    run = CustomShaderInk
endif

[CommandListBegin]
$cloth = $aux

[CustomShaderInk]
ps = Ink.hlsl
cull = none
run = CommandListDrawInk

[CommandListDrawInk]
drawindexed = 30, 100, 0
";

fn only(read: &crate::Draws) -> Vec<Option<(String, bool)>> {
    every(read).iter().map(|c| c.shaded.as_ref().map(|s| (s.pixel.clone().unwrap_or_default(), s.only))).collect()
}

#[test]
fn a_mesh_whose_every_way_lies_under_a_test_of_a_variable_given_what_a_shader_override_set_is_only_its_shaders_unless_it_is_reached_outside_one_too() {
    let ink = |only: bool| [Some((String::from("Ink.hlsl"), only))];
    assert_eq!(only(&draws(INK)), ink(true));
    assert_eq!(only(&draws(&INK.replace("endif", "endif\nrun = CustomShaderInk"))), ink(false));
    let beside = INK.replace("    run = CustomShaderInk\n", "    if ps == 1718.1\n        run = CustomShaderInk\n    else\n        run = CommandListDrawInk\n    endif\n");
    assert_eq!(only(&draws(&format!("[ShaderOverrideMaterial]\nhash = 9061d137d16120bc\nfilter_index = 1718.1\n{beside}"))), ink(false));
    let bare_first = beside.replace("        run = CustomShaderInk\n    else\n        run = CommandListDrawInk\n", "        run = CommandListDrawInk\n    else\n        run = CustomShaderInk\n");
    assert_eq!(only(&draws(&format!("[ShaderOverrideMaterial]\nhash = 9061d137d16120bc\nfilter_index = 1718.1\n{bare_first}"))), ink(false));
    let twice = format!("{}[CustomShaderInkToo]\nps = Ink.hlsl\ncull = none\nrun = CommandListDrawInk\n", INK.replace("endif", "endif\nrun = CustomShaderInkToo"));
    assert_eq!(only(&draws(&twice)), [Some((String::from("Ink.hlsl"), true)), Some((String::from("Ink.hlsl"), false))]);
}

#[test]
fn a_shader_another_ini_of_the_mod_declares_sets_its_parameters_and_its_clock_reads_what_the_part_saved_and_keeps_its_name_as_that_ini_spells_it() {
    let part = "namespace = Mine\n[Constants]\nglobal persist $speed = 1\n[KeySpeed]\nkey = VK_F1\ntype = cycle\n$speed = 1,2\n\
                [TextureOverrideComponent4]\nhash = aa\nmatch_first_index = 100\nmatch_index_count = 30\nhandling = skip\nResourceSaved = ref ps-cb4\ndrawindexed = 30, 100, 0\nrun = CustomShader\\Theirs\\WaterBody\n[ResourceSaved]\n";
    let water = "namespace = Theirs\n[CustomShaderWaterBody]\nps = Water/Water.hlsl\nx255 = time\ny255 = $\\Mine\\speed\nz255 = 0.5\nps-cb13 = ref Resource\\Mine\\Saved\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\ndrawindexed = 30, 100, 0\n";
    let read = draws_of(&[part, water]);
    let shaded = every(&read[0]).iter().find_map(|c| c.shaded.clone()).expect("the water draw");
    assert_eq!((shaded.section.as_str(), shaded.pixel.as_deref()), ("CustomShaderWaterBody", Some("Water/Water.hlsl")));
    let params: BTreeMap<&str, &Param> = shaded.params.iter().filter_map(|(p, v)| Some((p.as_str(), v.at(&BTreeMap::new())?))).collect();
    assert_eq!((params.get("x255"), params.get("z255")), (Some(&&Param::Time(1.0)), Some(&&Param::Number(0.5))));
    assert!(matches!(params.get("y255"), Some(Param::Variable(v)) if v.ends_with("speed")));
    assert_eq!(shaded.inputs, [(String::from("ps-cb13"), Input::Game(String::from("ps-cb4"), None))]);
}

#[test]
fn a_typed_buffer_another_ini_of_the_same_namespace_declares_is_read_by_its_own_name() {
    let part = "namespace = Mine\n[TextureOverrideComponent4]\nhash = aa\nmatch_first_index = 100\nmatch_index_count = 30\nhandling = skip\ndrawindexed = 30, 100, 0\nrun = CustomShaderWet\n\
                [CustomShaderWet]\nps = Wet.hlsl\nps-t13 = ResourceFlow\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\ndrawindexed = 30, 100, 0\n";
    let flows = "namespace = Mine\n[ResourceFlow]\ntype = Buffer\nformat = R32G32B32A32_FLOAT\nfilename = Flow.buf\n";
    let read = draws_of(&[part, flows]);
    let shaded = every(&read[0]).iter().find_map(|c| c.shaded.clone()).expect("the wet draw");
    let flow = Input::Buffer(String::from("Flow.buf"), ShaderBuffer::Typed(dxgi_family::Element::parse("R32G32B32A32_FLOAT").unwrap()));
    assert_eq!(shaded.inputs, [(String::from("ps-t13"), flow)]);
}



#[test]
fn a_variable_another_ini_of_the_mod_gives_what_its_shader_override_set_is_judged_by_its_namespace_as_in_that_ini() {
    let (sets, drawn) = INK.split_once("[TextureOverrideComponent3]").expect("the part");
    let port = format!("namespace = Port\n{sets}");
    let read = |body: String| only(&draws_of(&[&port, &body])[1]);
    let ink = [Some((String::from("Ink.hlsl"), true))];
    assert_eq!(read(format!("namespace = Body\n[TextureOverrideComponent3]{}", drawn.replace("$cloth = $aux", "").replace("$cloth", r"$\Port\aux"))), ink);
    assert_eq!(read(format!("namespace = Body\n[Constants]\nglobal $cloth = 0\n[TextureOverrideComponent3]{}", drawn.replace("$aux", r"$\Port\aux"))), ink);
}

#[test]
fn a_veil_over_a_range_its_part_draws_only_in_part_is_drawn_as_a_run() {
    let ini = "[TextureOverrideComponent3]\nhash = 12345678\nmatch_first_index = 0\nmatch_index_count = 150\ndrawindexed = 100, 0, 0\nrun = CustomShaderVeil\n\
               [CustomShaderVeil]\nps = Veil.hlsl\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\ndrawindexed = 100, 50, 0\n";
    let read = draws(ini);
    assert!(read.layers.is_empty() && read.calls.iter().any(|c| (c.first_index, c.count) == (50, 100)));
}


#[test]
fn a_texture_one_part_saves_and_another_parts_shader_binds_is_the_saving_parts_and_one_the_drawing_part_saves_its_own() {
    let saving = "[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 30\nhandling = skip\nrun = CommandListCapture\ndrawindexed = 30, 0, 0\n";
    let outfit = "[TextureOverrideComponent5]\nhash = aa\nmatch_first_index = 30\nmatch_index_count = 60\nhandling = skip\nps-t99 = ref ResourceSaved\nrun = CustomShaderOutfit\n[CustomShaderOutfit]\nps = Outfit.hlsl\ndrawindexed = 60, 30, 0\n[CommandListCapture]\nResourceSaved = ref ps-t5\n[ResourceSaved]\n";
    let held = |text: &str| every(&draws(text)).into_iter().find_map(|call| call.shaded).map(|shaded| shaded.inputs);
    assert_eq!(held(&format!("{saving}{outfit}")), Some(vec![(String::from("ps-t99"), Input::Game(String::from("ps-t5"), Some(3)))]));
    let unsaved = outfit.replace("ps-t99 = ref ResourceSaved", "ResourceSaved = ref ps-t5\nps-t99 = ref ResourceSaved");
    assert_eq!(held(&unsaved), Some(vec![(String::from("ps-t99"), Input::Game(String::from("ps-t5"), Some(5)))]));
}

#[test]
fn a_mesh_reached_both_under_its_shader_and_bare_wears_at_its_shader_only_what_the_shaded_way_bound() {
    let shaded = "    if ps == 1718.1\n        ps-t3 = ResourceLegs\n        run = CustomShaderInk\n    else\n        run = CommandListDrawInk\n    endif\n";
    let ini = INK.replace("    run = CustomShaderInk\n", shaded).replace("run = CommandListBegin\n", "run = CommandListBegin\nps-t3 = ResourceBody\n");
    let read = draws(&format!("[ShaderOverrideMaterial]\nhash = 9061d137d16120bc\nfilter_index = 1718.1\n{ini}[ResourceBody]\nfilename = Body.dds\n[ResourceLegs]\nfilename = Legs.dds\n"));
    let calls = every(&read);
    let worn: Vec<Vec<(u32, Option<String>)>> = calls.iter().flat_map(|c| c.bound.clone().unwrap_or_default()).map(|b| b.registers).collect();
    assert_eq!((calls.len(), worn), (1, vec![vec![(3, Some(String::from("resourcelegs")))]]));
}

#[test]
fn a_layer_binding_one_register_as_its_part_holds_another_in_every_way_reads_what_the_part_wears_there() {
    let ini = |binds: &str| format!("[Constants]\nglobal persist $colour = 0\n[KeyColour]\nkey = VK_F6\ntype = cycle\n$colour = 0,1\n\
         [TextureOverrideComponent4]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 30\nhandling = skip\n{binds}drawindexed = 30, 0, 0\nrun = CustomShaderFinish\n\
         [CustomShaderFinish]\nps = Finish.hlsl\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\ndepth_write_mask = zero\nps-t10 = ResourceMask\nps-t12 = ref ps-t1\ndrawindexed = 30, 0, 0\n\
         [ResourceMask]\nfilename = Mask.dds\n[ResourceBlack]\nfilename = Black.dds\n[ResourceWhite]\nfilename = White.dds\n");
    let worn_in = |text: &str| every(&draws(text)).into_iter().find_map(|c| c.layer.and(c.shaded)).map(|s| s.inputs.into_iter().filter(|(_, input)| matches!(input, Input::Worn(_))).collect::<Vec<_>>());
    let read = |binds: &str| worn_in(&ini(binds)).map(|worn| worn.into_iter().find(|(r, _)| r == "ps-t12").map(|(_, input)| input));
    let worn = |from: &[&str]| Some(Some(Input::Worn(from.iter().map(|r| r.to_string()).collect())));
    let switched = "if $colour == 0\n    ps-t1 = ResourceBlack\nelse\n    ps-t1 = ResourceWhite\nendif\n";
    assert_eq!(read(switched), worn(&["ps-t1"]));
    assert_eq!(read("if $colour == 1\n    ps-t1 = ResourceWhite\nendif\n"), worn(&["ps-t1"]));
    assert_eq!(read(""), worn(&["ps-t1"]));
    assert_eq!(read("if $colour == 0\n    ps-t1 = ResourceBlack\n    ps-t3 = ResourceBlack\nelse\n    ps-t1 = ResourceWhite\n    ps-t3 = ResourceWhite\nendif\n"), worn(&["ps-t1", "ps-t3"]));
    assert_eq!(read("ps-t1 = ref ps-t5\nps-t3 = ref ps-t6\n"), worn(&["ps-t1", "ps-t5"]));
    let agreed = worn_in(&ini(&format!("{switched}ps-t3 = ResourceWhite\nps-t4 = ResourceWhite\n")));
    assert_eq!(agreed, Some(vec![(String::from("ps-t1"), Input::Worn(vec![String::from("ps-t12")])), (String::from("ps-t12"), Input::Worn(vec![String::from("ps-t1")]))]));
    assert_eq!(worn_in(&ini(switched).replace("ps = Finish.hlsl", "vs = Finish.hlsl")), Some(Vec::new()));
}

#[test]
fn a_layer_whose_ways_bind_a_sheet_register_otherwise_by_switch_is_one_call_reading_it_by_rows_over_its_ways() {
    let ini = "[Constants]
global persist $duo = 0
[KeyDuo]
key = VK_F6
type = cycle
$duo = 0,1
         [TextureOverrideComponent4]
hash = aa
match_first_index = 0
match_index_count = 30
handling = skip
drawindexed = 30, 0, 0
         if $duo == 0
    ps-t108 = ResourceLace
else
    ps-t108 = null
endif
ps-t109 = ResourceLace
run = CustomShaderGray
         [CustomShaderGray]
ps = Gray.hlsl
blend = ADD ONE ONE
depth_write_mask = zero
drawindexed = 30, 0, 0
[ResourceLace]
filename = Lace.dds
";
    let layers: Vec<_> = every(&draws(ini)).into_iter().filter_map(|c| c.layer.and(c.shaded)).collect();
    let [layer] = &layers[..] else { panic!("{layers:?}") };
    let [(register, rows)] = &layer.rows[..] else { panic!("{:?}", layer.rows) };
    let at = |duo: i32| rows.at(&BTreeMap::from([(String::from("duo"), duo)])).cloned();
    assert_eq!((register.as_str(), at(0), at(1)), ("ps-t108", Some(Input::File(String::from("Lace.dds"))), Some(Input::Off)));
    assert!(layer.inputs.contains(&(String::from("ps-t109"), Input::File(String::from("Lace.dds")))) && layer.differs.is_empty(), "{layer:?}");
    let twice = ini.replace("if $duo == 0
    ps-t108", "run = CustomShaderGray
if $duo == 0
    ps-t108");
    let layers: Vec<_> = every(&draws(&twice)).into_iter().filter_map(|c| c.layer.and(c.shaded)).collect();
    let rows = layers.iter().flat_map(|layer| &layer.rows).find(|(register, _)| register == "ps-t108").map(|(_, rows)| rows.rows().iter().map(|(_, input)| input.clone()).collect::<Vec<_>>());
    assert_eq!(rows, Some(vec![Input::File(String::from("Lace.dds")), Input::Off]), "{layers:?}");
}

#[test]
fn a_buffer_bound_at_a_register_the_draw_s_reading_follows_is_an_input_and_each_a_switch_picks_is_its_own_call() {
    let ini = |binds: &str, layer: &str| format!("[Constants]\nglobal persist $skirt = 0\n[KeySkirt]\nkey = VK_F6\ntype = cycle\n$skirt = 0,1\n\
         [TextureOverrideComponent4]\nhash = aa\nmatch_first_index = 100\nmatch_index_count = 30\nhandling = skip\n{binds}run = CustomShaderStrapless\n\
         [CustomShaderStrapless]\nps = Strapless.hlsl\n{layer}run = CommandListDrawSelected\n[CommandListDrawSelected]\ndrawindexed = 30, 100, 0\n\
         [ResourceHem]\ntype = Buffer\nformat = R32G32B32A32_FLOAT\nfilename = Hem.buf\n[ResourceHemSkirt]\ntype = Buffer\nformat = R32G32B32A32_FLOAT\nfilename = HemSkirt.buf\n");
    let worn = |binds: &str, layer: &str| every(&draws(&ini(binds, layer))).into_iter().map(|c| (c.shaded.map(|s| s.inputs), c.bound.into_iter().flatten().flat_map(|b| b.registers).count())).collect::<Vec<_>>();
    let hem = |file: &str| Some(vec![(String::from("ps-t114"), Input::Buffer(file.to_string(), ShaderBuffer::Typed(dxgi_family::Element::parse("R32G32B32A32_FLOAT").unwrap())))]);
    for layer in ["cull = none\n", "depth_write_mask = zero\n"] {
        assert_eq!(worn("ps-t114 = ResourceHem\n", layer), [(hem("Hem.buf"), 0)], "{layer}");
        assert_eq!(worn("if $skirt >= 1\n    ps-t114 = ref ResourceHemSkirt\nelse\n    ps-t114 = ref ResourceHem\nendif\n", layer), [(hem("Hem.buf"), 0), (hem("HemSkirt.buf"), 0)], "{layer}");
    }
}

#[test]
fn a_draw_into_a_texture_of_the_mod_s_own_bound_as_the_colour_target_is_a_pass_of_its_own_not_a_call_and_one_after_its_shader_returns_is_a_call() {
    let capture = "[CustomShaderCapture]\nps = Shaders/Capture.hlsl\no1 = null\no0 = ResourcePrivate\ndrawindexed = 30, 100, 0\n[ResourcePrivate]\n";
    let ini = SHADED.replace("run = CustomShaderBody\n", "run = CustomShaderCapture\nrun = CustomShaderBody\n") + capture;
    let read = draws(&ini);
    let pixels: Vec<Option<String>> = every(&read).iter().filter(|c| c.layer.is_none()).map(|c| c.shaded.as_ref().and_then(|s| s.pixel.clone())).collect();
    let part = read.components.iter().find(|c| c.id == 3).expect("the part");
    assert_eq!((pixels, part.lost.as_deref(), &part.computed[..]), (vec![Some(String::from("Shaders/Body.hlsl"))], None, &[String::from("CustomShaderCapture")][..]));
}
