// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::fixture::draws;

fn lost(ini: &str) -> Option<String> {
    draws(ini).components[0].lost.clone()
}

fn computed(ini: &str) -> Vec<String> {
    draws(ini).components[0].computed.clone()
}

const PART: &str = r"
[Constants]
global persist $x = 0
global $never = 0
[KeyX]
key = VK_F1
type = cycle
$x = 0,1

[TextureOverrideComponent0]
hash = 0a0b0c0d
match_first_index = 0
match_index_count = 900
ib = ResourceIndexBuffer
vb0 = ResourcePositionBuffer
handling = skip
drawindexed = 3, 0, 0
run = CommandListMore

[CommandListMore]
drawindexed = 6, 3, 0

[CommandListNobodyRuns]
drawindexed = 9, 9, 0

[ResourceIndexBuffer]
format = DXGI_FORMAT_R32_UINT
filename = Meshes/Index.buf
[ResourcePositionBuffer]
stride = 12
filename = Meshes/Position.buf
";

#[test]
fn a_draw_a_part_reaches_in_some_state_that_no_call_was_read_from_is_named_with_the_section_it_lies_in() {
    assert_eq!(lost(PART), None);
    let water = PART.replace("[CommandListMore]\n", "[CommandListMore]\nrun = CustomShaderWater\n") + "[CustomShaderWater]\nps = Water.hlsl\ndrawindexedinstanced = 12, 2, 18, 0, 0\n";
    assert_eq!(lost(&water).as_deref(), Some("draws in [CustomShaderWater], reached from [TextureOverrideComponent0], which is not read yet"));
    let never = PART.replace("[CommandListMore]\n", "[CommandListMore]\nif $never == 1\n    run = CustomShaderWater\nendif\n") + "[CustomShaderWater]\nps = Water.hlsl\ndrawindexed = 12, 18, 0\n";
    assert_eq!(lost(&never), None);
    let twice = PART.replace("drawindexed = 3, 0, 0\n", "if $x == 1\n    drawindexed = 3, 0, 0\nelse\n    drawindexed = 3, 0, 0\nendif\n");
    assert_eq!(lost(&twice), None);
    let back = PART.replace("run = CommandListMore\n", "$_1 = 3\n$_2 = 0\nrun = CustomShaderBack\nrun = CommandListMore\n") + "[CustomShaderBack]\ncull = front\ndrawindexed = $_1, $_2, 0\n";
    assert_eq!(lost(&back), None);
}

#[test]
fn a_draw_of_no_buffer_in_shaders_of_the_mod_s_that_a_part_reaches_is_a_layer_placed_on_it_unless_the_part_loses_another_draw() {
    use crate::draw::Over;
    let worn = PART.replace("vb0 = ResourcePositionBuffer\n", "vb0 = ResourcePositionBuffer\nvs-cb4 = ResourceSkeleton\nvs-cb3 = ResourcePrevious\n");
    let snow = worn.replace("[CommandListMore]\n", "[CommandListMore]\nif $x == 1\n    run = CustomShaderSnow\nendif\n") + "[CustomShaderSnow]\nvs = Snow.hlsl\nps = Snow.hlsl\ndraw = 42, 0\n";
    let found = draws(&snow);
    let placed: Vec<_> = found.layers.iter().filter(|l| matches!(l.layer, Some(Over::Placed(_)))).collect();
    let [layer] = &placed[..] else { panic!("one placed layer: {:?}", found.layers) };
    let drawn = xxmi_shaded::Drawn { vertices: 42, instances: 1, strip: false };
    assert_eq!((found.components[0].lost.as_deref(), layer.component, layer.layer, layer.shaded.as_ref().and_then(|s| s.vertex.as_deref())), (None, 0, Some(Over::Placed(drawn)), Some("Snow.hlsl")));
    let part = &found.calls[0];
    assert_eq!((&layer.condition, &layer.source, &layer.skeleton, &layer.palettes), (&xxmi_logic::Condition::term("x", xxmi_logic::Compare::Eq, 1), &part.source, &part.skeleton, &part.palettes));
    assert_eq!((part.skeleton.as_deref(), &part.palettes[..]), (Some("resourceskeleton"), &[(String::from("vs-cb3"), crate::draw::Skeleton::Mod(String::from("resourceprevious")))][..]));
    let either = draws(&snow.replace("draw = 42, 0\n", "if $x == 1\n    draw = 42, 456\nelse\n    draw = 96, 72\nendif\n").replace("if $x == 1\n    run = CustomShaderSnow\nendif\n", "run = CustomShaderSnow\n"));
    let each: Vec<_> = either.layers.iter().map(|l| (l.condition.clone(), l.layer)).collect();
    let at = |compare| xxmi_logic::Condition::term("x", compare, 1);
    let of = |vertices| Some(Over::Placed(xxmi_shaded::Drawn { vertices, instances: 1, strip: false }));
    assert_eq!((either.components[0].lost.as_deref(), each), (None, vec![(at(xxmi_logic::Compare::Eq), of(42)), (at(xxmi_logic::Compare::Ne), of(96))]));
    let counted = |other: u32| {
        let found = draws(&snow.replace("draw = 42, 0\n", &format!("$n = {other}\nif $x == 1\n    $n = 42\nendif\ndraw = $n, 0\n")).replace("if $x == 1\n    run = CustomShaderSnow\nendif\n", "run = CustomShaderSnow\n").replace("[CommandListMore]\n", "[Constants]\nglobal $n = 0\n[CommandListMore]\n"));
        (found.components[0].lost.clone(), found.layers.iter().map(|l| (l.condition.clone(), l.layer)).collect::<Vec<_>>())
    };
    assert_eq!(counted(0), (None, vec![(at(xxmi_logic::Compare::Eq), of(42))]), "a count of 0 draws nothing there");
    let lost = snow.replace("[CommandListMore]\n", "[CommandListMore]\nrun = CustomShaderWater\n") + "[CustomShaderWater]\nps = Water.hlsl\ndrawindexedinstanced = 12, 2, 18, 0, 0\n";
    let found = draws(&lost);
    assert!(found.components[0].lost.is_some() && found.layers.iter().all(|l| !matches!(l.layer, Some(Over::Placed(_)))));
}

#[test]
fn a_draw_into_a_texture_of_its_own_that_a_draw_binds_is_a_pass_of_its_own_not_a_lost_draw() {
    let composite = PART.replace("[CommandListMore]\n", "[CommandListMore]\nps-t3 = ResourceBase\nps-t100 = ResourceBase\nrun = CustomShaderComposite\nps-t3 = ref ResourceComposite\n")
        + "[CustomShaderComposite]\nvs = C.hlsl\nps = C.hlsl\no0 = set_viewport no_view_cache ResourceComposite\ndraw = 4, 0\n[ResourceComposite]\n[ResourceBase]\nfilename = Base.dds\n";
    assert_eq!((lost(&composite), computed(&composite)), (None, vec![String::from("CustomShaderComposite")]));
    let screen = composite.replace("no_view_cache ResourceComposite\n", "bb\n");
    assert!(lost(&screen).is_some());
    let baked = composite.replace("vb0 = ResourcePositionBuffer\n", "vb0 = ResourceBaked\n").replace("run = CommandListMore\n", "cs-u3 = ResourceBakedRW\nrun = CustomShaderBake\nrun = CommandListMore\n")
        + "[CustomShaderBake]\ncs = B.hlsl\ndispatch = 1, 1, 1\n[ResourceBaked]\n[ResourceBakedRW]\n[Present]\nResourceBaked = copy ResourceBakedRW\n";
    assert_eq!(computed(&baked), ["CustomShaderBake", "CustomShaderComposite"]);
}

const WORN: &str = r"
[TextureOverrideComponent0]
hash = 0a0b0c0d
match_first_index = 0
match_index_count = 900
ib = ResourceIndexBuffer
vb0 = ResourcePositionBuffer
handling = skip
ps-t3 = ResourceBase
run = CustomShaderComposite
ps-t3 = ref ResourceComposite
drawindexed = 900, 0, 0

[TextureOverrideComponent1]
hash = 0a0b0c0d
match_first_index = 900
match_index_count = 300
ps-t3 = ResourceOther
drawindexed = 300, 900, 0

[CustomShaderComposite]
vs = C.hlsl
ps = C.hlsl
o0 = ResourceComposite
draw = 4, 0

[ResourceComposite]
format = DXGI_FORMAT_R8G8B8A8_UNORM
width = 16
height = 16
[ResourceBase]
filename = Base.dds
[ResourceOther]
filename = Other.dds
[ResourceIndexBuffer]
format = DXGI_FORMAT_R32_UINT
filename = Meshes/Index.buf
[ResourcePositionBuffer]
stride = 12
filename = Meshes/Position.buf
";

#[test]
fn a_pass_is_read_once_over_every_part_reaching_it_as_a_file_s_stand_in_only_where_every_draw_of_that_file_wears_it() {
    use xxmi_shaded::Refused;
    let renders = |ini: &str| draws(ini).renders.iter().map(|(section, render)| (section.clone(), render.as_ref().map(|r| r.replaces.clone()).map_err(Refused::clone))).collect::<Vec<_>>();
    let read = |held: Result<&str, Refused>| vec![(String::from("CustomShaderComposite"), held.map(str::to_string))];
    let left = |ini: &str| draws(ini).composed.pop().map(|(_, read)| read.expect("a composed pass").left.into_iter().filter(|(_, why)| *why == xxmi_shaded::Left::Differs).map(|(at, _)| at).collect::<Vec<_>>());
    let ran = "run = CustomShaderComposite\nps-t3 = ref ResourceComposite\n";
    assert_eq!(renders(WORN), read(Ok("Base.dds")));
    let shared = WORN.replace("ps-t3 = ResourceOther\n", "ps-t3 = ResourceBase\n");
    assert_eq!(left(&shared), Some(Vec::new()));
    let both = shared.replace("ps-t3 = ResourceBase\ndrawindexed = 300", &format!("ps-t3 = ResourceBase\n{ran}drawindexed = 300"));
    assert_eq!(renders(&both), read(Ok("Base.dds")));
    let apart = WORN.replace("ps-t3 = ResourceOther\ndrawindexed", &format!("ps-t3 = ResourceOther\n{ran}drawindexed"));
    assert_eq!(left(&apart), Some(vec![String::from("ps-t3")]), "each part wears what its own run of the pass drew");
    let before = WORN.replace(&format!("ps-t3 = ResourceBase\n{ran}drawindexed = 900, 0, 0\n"), &format!("ps-t3 = ResourceBase\ndrawindexed = 100, 0, 0\n{ran}drawindexed = 800, 100, 0\n"));
    assert_eq!(left(&before), Some(Vec::new()));
    let unran = WORN.replace("ps-t3 = ResourceOther\ndrawindexed", "ps-t3 = ResourceOther\nps-t3 = ref ResourceComposite\ndrawindexed");
    assert_eq!(left(&unran), Some(Vec::new()));
    let elsewhere = WORN.replace("ps-t3 = ResourceOther\ndrawindexed", "ps-t3 = ResourceOther\nps-t4 = ResourceBase\nrun = CustomShaderComposite\nps-t4 = ref ResourceComposite\ndrawindexed");
    assert_eq!(renders(&elsewhere), read(Ok("Base.dds")));
}

#[test]
fn parts_reaching_a_pass_with_different_values_at_one_state_leave_the_value_out() {
    let ran = "run = CustomShaderComposite\nps-t3 = ref ResourceComposite\n";
    let both = WORN.replace("ps-t3 = ResourceOther\ndrawindexed = 300", &format!("x201 = 0\nps-t3 = ResourceBase\n{ran}drawindexed = 300")).replace("handling = skip\n", "handling = skip\nx201 = 1\n");
    let render = draws(&both).renders.remove(0).1.expect("a render");
    assert_eq!((render.left, render.params.iter().any(|(name, _)| name == "x201")), (vec![(String::from("x201"), xxmi_shaded::Left::Differs)], false));
}

#[test]
fn a_pass_nothing_knows_is_named_only_where_it_writes_what_a_draw_binds_since_the_run_before_it() {
    let pass = |binds: &str| {
        PART.replace("run = CommandListMore\n", "run = CommandListBake\nrun = CommandListMore\n").replace("vb0 = ResourcePositionBuffer\n", "vb0 = ResourceBaked\n")
            + &format!("[CommandListBake]\n{binds}\n[CustomShaderBake]\ncs = Shaders/Bake.hlsl\ndispatchindirect = ResourceArgs, 0\n[CustomShaderBones]\ncs = Shaders/Merge.hlsl\ndispatch = 1, 1, 1\n[ResourceBaked]\n[ResourceBakedRW]\n[ResourceScratch]\n[ResourceArgs]\n[Present]\nResourceBaked = copy ResourceBakedRW\n")
    };
    assert_eq!(computed(&pass("cs-u3 = ResourceBakedRW\nrun = CustomShaderBake")), ["CustomShaderBake"]);
    assert!(computed(&pass("cs-u3 = ResourceScratch\nrun = CustomShaderBake")).is_empty());
    let copy = "cs-cb8 = ref vs-cb4\ncs-u6 = ResourceBakedRW\nrun = CustomShaderBake";
    assert!(computed(&pass(&format!("$\\WWMIv1\\vg_offset = 0\n$\\WWMIv1\\vg_count = 4\n{copy}"))).is_empty());
    assert_eq!(computed(&pass(copy)), ["CustomShaderBake"]);
    let after = "cs-cb8 = ref vs-cb4\ncs-u6 = ResourceScratch\nrun = CustomShaderBones\ncs-u3 = ResourceBakedRW\nrun = CustomShaderBake";
    assert_eq!(computed(&pass(after)), ["CustomShaderBake"]);
}

#[test]
fn every_pass_of_its_own_a_part_runs_is_listed_with_its_shader_its_groups_and_each_register_s_resource_and_buffer() {
    let ini = PART.replace("run = CommandListMore\n", "cs-t37 = ResourceJoints\ncs-cb8 = ref vs-cb4\ncs-u6 = ResourceRigRW\nrun = CustomShaderRig\nrun = CommandListMore\n")
        + "[CustomShaderRig]\ncs = Rig/Rig.hlsl\ndispatch = 1, 2, 3\n[ResourceRigRW]\nformat = R32G32B32A32_FLOAT\narray = 1024\n[ResourceJoints]\nformat = R32G32B32A32_FLOAT\nfilename = Rig/Joints.buf\n";
    let computes = draws(&ini).components[0].computes.clone();
    assert_eq!(computes.iter().map(|c| (c.pass.as_str(), c.shader.as_deref(), c.dispatch)).collect::<Vec<_>>(), [("CustomShaderRig", Some("Rig/Rig.hlsl"), Some([1, 2, 3]))]);
    let bound: Vec<(&str, &str, Option<&str>)> = computes[0].bound.iter().map(|(at, held, buffer)| (at.as_str(), held.as_str(), buffer.as_ref().map(|b| b.file.as_str()))).collect();
    assert_eq!(bound[..2], [("cs-t37", "resourcejoints", Some("Rig/Joints.buf")), ("cs-u6", "resourcerigrw", None)]);
    assert_eq!(computes[0].sizes, [(String::from("resourcerigrw"), crate::draw::Array { elements: 1024, format: String::from("R32G32B32A32_FLOAT") })]);
    let pooled = ini.replace("cs-u6 = ResourceRigRW\n", "$instance_id = @vs-cb2\ncs-u6 = PoolRigRW[$instance_id]\n").replace("[ResourceRigRW]\n", "[PoolRigRW]\npool_size = 3\n").replace("[Constants]\n", "[Constants]\nglobal $instance_id = 0\n");
    let computes = draws(&pooled).components[0].computes.clone();
    assert_eq!((computes[0].bound[1].0.as_str(), computes[0].bound[1].1.as_str()), ("cs-u6", "poolrigrw"));
    assert_eq!(computes[0].sizes, [(String::from("poolrigrw"), crate::draw::Array { elements: 1024, format: String::from("R32G32B32A32_FLOAT") })]);
}

#[test]
fn a_pass_whose_ways_bind_other_files_keeps_each_way_s_and_one_whose_ways_bind_alike_keeps_none() {
    let rig = |binds: &str| {
        PART.replace("run = CommandListMore
", &format!("{binds}cs-u6 = ResourceRigRW
run = CustomShaderRig
run = CommandListMore
"))
            + "[CustomShaderRig]
cs = Rig/Rig.hlsl
dispatch = 1, 1, 1
[ResourceRigRW]
[ResourceJoints]
filename = Rig/Joints.buf
[ResourceTie]
filename = Rig/Tie.buf
"
    };
    let computes = draws(&rig("if $x == 1
    cs-t37 = ResourceTie
else
    cs-t37 = ResourceJoints
endif
")).components[0].computes.clone();
    let file = |way: &[(String, String, Option<crate::draw::Buffer>)]| way.iter().find(|(at, ..)| at == "cs-t37").and_then(|(.., buffer)| buffer.as_ref()).map(|b| b.file.clone());
    let x = |when: &crate::Condition| [0, 1].map(|x| when.holds(&std::collections::BTreeMap::from([(String::from("x"), x)])));
    let mut each: Vec<([bool; 2], Option<String>)> = computes[0].ways.iter().zip(&computes[0].each).map(|((when, _), way)| (x(when), file(way))).collect();
    each.sort();
    assert_eq!(each, [([false, true], Some(String::from("Rig/Tie.buf"))), ([true, false], Some(String::from("Rig/Joints.buf")))]);
    assert!(draws(&rig("cs-t37 = ResourceJoints
")).components[0].computes[0].each.is_empty());
}

#[test]
fn a_pass_names_what_each_register_no_resource_of_the_mod_s_holds_and_whose_part_saved_the_game_s() {
    let other = "[TextureOverrideComponent1]\nhash = 0a0b0c0d\nmatch_first_index = 900\nmatch_index_count = 300\nResourceSaved = copy vs-cb4\ndrawindexed = 3, 900, 0\n";
    let ini = PART.replace("run = CommandListMore\n", "cs-cb8 = ref vs-cb4\ncs-cb9 = ref ResourceSaved\ncs-t3 = null\ncs-u6 = ResourceRigRW\nrun = CustomShaderRig\nrun = CommandListMore\n")
        + other
        + "[CustomShaderRig]\ncs = Rig/Rig.hlsl\ndispatch = 1, 1, 1\n[ResourceRigRW]\n[ResourceSaved]\n";
    let game = |register: &str, part| crate::draw::Held::Game { register: register.to_string(), part, before: false };
    let held = vec![(String::from("cs-cb8"), game("vs-cb4", 0)), (String::from("cs-cb9"), game("vs-cb4", 1)), (String::from("cs-t3"), crate::draw::Held::Nothing)];
    assert_eq!(draws(&ini).components[0].computes[0].others, [held]);
}

fn own_palette(buffers: &str, writes: &str) -> String {
    format!(
        "namespace = Mine\n[TextureOverrideComponent0]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 900\nvs-cb4 = ResourceBones\n{buffers}handling = skip\nrun = CommandListBuild\ndrawindexed = 3, 0, 0\n\
         [CommandListBuild]\ncs-u6 = {writes}\nrun = CustomShaderBuild\n[CustomShaderBuild]\ncs = B.hlsl\ndispatch = 1, 1, 1\n[ResourceBones]\n\
         [ResourceIndexBuffer]\nformat = DXGI_FORMAT_R32_UINT\nfilename = I.buf\n[ResourcePositionBuffer]\nstride = 12\nfilename = P.buf\n"
    )
}

#[test]
fn a_palette_is_named_where_a_pass_no_framework_row_knows_writes_it_whatever_buffers_its_draws_name() {
    let palettes = |ini: &str| draws(ini).remaps.built;
    assert_eq!(palettes(&own_palette("", "ResourceBones")), ["resourcebones"]);
    let ran = "run = CustomShader\\WWMIv1\\SkeletonMerger\n";
    let merger = own_palette("", "ResourceBones").replace("run = CustomShaderBuild\n", ran);
    assert_eq!(palettes(&merger), Vec::<String>::new());
    assert_eq!(palettes(&merger.replace(ran, &format!("{ran}run = CustomShaderBuild\n"))), Vec::<String>::new());
    assert_eq!(palettes(&merger.replace(ran, &format!("run = CommandListCheck\n{ran}[CommandListCheck]\nx = 1\n"))), Vec::<String>::new());
    assert_eq!(palettes(&own_palette("", "ResourceBones").replace("run = CustomShaderBuild\n", "if $never == 1\nrun = CustomShaderBuild\nendif\n[Constants]\nglobal $never = 0\n")), Vec::<String>::new());
    assert_eq!(palettes(&own_palette("", "ResourceBones").replace("cs-u6 =", "cs-t37 = ResourceTable\ncs-t38 = ResourceMerged\ncs-u5 =")), Vec::<String>::new());
    assert_eq!(palettes(&own_palette("", "ResourceBones").replacen("namespace = Mine\n", "", 1)), ["resourcebones"]);
    assert_eq!(palettes(&own_palette("", "ResourceBones").replacen("cs-u6 =", "pre cs-u6 =", 1)), ["resourcebones"]);
    assert_eq!(palettes(&own_palette("", "ResourceOther")), Vec::<String>::new());
    assert_eq!(palettes(&own_palette("ib = ResourceIndexBuffer\nvb0 = ResourcePositionBuffer\n", "ResourceBones")), ["resourcebones"]);
}

fn walked(calls: &[crate::DrawCall]) -> Vec<crate::draw::walked::Walked> {
    let entered = crate::draw::walked::Entered { entry: None, line: 0, beside: None, filed: None };
    calls.iter().map(|call| crate::draw::walked::Walked::new(call.clone(), (0, 0), entered, Vec::new())).collect()
}

#[test]
fn a_palette_the_framework_builds_or_a_draw_of_nothing_reads_is_not_named() {
    let read = draws(&own_palette("", "ResourceBones"));
    let written = std::collections::BTreeSet::from([xxmi_program::across(Some("mine"), "resourcebones")]);
    let named = |out: &super::Draws| super::built(out, &walked(&out.calls), &written, Some("mine"));
    assert_eq!(named(&read), ["resourcebones"]);
    let palette = || String::from("resourcebones");
    let gather = |palette: String, name: String| super::super::Gather { line: 0, run: 0, palette, skeleton: String::new(), table: Default::default(), map: None, shader: None, slots: None, refines: None, held: Vec::new(), name };
    let changes: [&dyn Fn(&mut super::Draws); 7] = [
        &|out| out.skeleton = Some(palette()),
        &|out| out.components[0].merges.push(super::super::component::Merge { skeleton: palette(), offset: 0, count: 1 }),
        &|out| out.components[0].unranged.push(palette()),
        &|out| out.remaps.gathers.push(gather(palette(), String::from("resourcecopy"))),
        &|out| out.remaps.gathers.push(gather(String::from("resourcerw"), palette())),
        &|out| out.remaps.unread_gathers.push(palette()),
        &|out| out.calls.iter_mut().for_each(|call| call.count = 0),
    ];
    for (case, change) in changes.iter().enumerate() {
        let mut out = read.clone();
        change(&mut out);
        assert_eq!(named(&out), Vec::<String>::new(), "{case}");
    }
}

#[test]
fn a_pass_a_list_in_another_ini_runs_is_listed_with_each_way_to_it_the_slots_it_writes_its_caller_s_too_and_files_from_that_ini() {
    let part = r"namespace = Mine
[Constants]
global persist $form = 0
[KeyForm]
key = VK_F1
type = cycle
$form = 0,1
[TextureOverrideComponent4]
hash = aa
match_first_index = 100
handling = skip
cs-u7 = ResourceTrail
run = CommandList\Theirs\Draw
[ResourceTrail]
";
    let lists = r"namespace = Theirs
[CommandListDraw]
cs-t60 = ResourceN
if $\Mine\form == 1
    cs-t60 = ResourceU
endif
cs-cb8 = ref vs-cb4
cs-u6 = ResourceOut
run = CustomShaderMerge
[CustomShaderMerge]
cs = Merge.hlsl
dispatch = 16,1,1
[ResourceOut]
array = 64
[ResourceN]
format = R32G32_UINT
filename = N.buf
[ResourceU]
format = R32G32_UINT
filename = U.buf
";
    let read = crate::fixture::draws_of(&[part, lists]);
    let reached = &read[0].components[0].reached;
    assert_eq!(reached.iter().map(|r| (r.pass.as_str(), r.shader.as_deref(), r.dispatch)).collect::<Vec<_>>(), [("CustomShaderMerge", Some("Merge.hlsl"), Some([16, 1, 1]))]);
    let tables = |reached: &crate::draw::Reached| {
        let mut tables: Vec<Vec<String>> = reached.ways.iter().map(|way| way.iter().filter(|(at, ..)| at == "cs-t60").filter_map(|(_, _, buffer)| buffer.as_ref().map(|b| b.file.clone())).collect()).collect();
        tables.sort();
        tables
    };
    assert_eq!(tables(&reached[0]), [["N.buf"], ["U.buf"]]);
    assert_eq!(reached[0].writes, ["cs-u6", "cs-u7"]);
    let out = reached[0].ways[0].iter().find(|(at, ..)| at == "cs-u6").map(|(_, held, _)| held.clone());
    assert_eq!(reached[0].sizes.iter().map(|(held, size)| (Some(held.clone()), size.elements)).collect::<Vec<_>>(), [(out, 64)]);
    assert!(read[0].components[0].computes.is_empty());
    let game = vec![(String::from("cs-cb8"), crate::draw::Held::Game { register: String::from("vs-cb4"), part: 4, before: false })];
    assert_eq!(reached[0].others, [game.clone(), game]);
    let apart = crate::read_together_beside(&crate::fixture::WWMI, &[(crate::fixture::WWMI.names)()], &[(r"Mods\A\Part\part.ini", part), (r"Mods\A\Lists\lists.ini", lists)], &[], &Default::default(), &Default::default());
    let reached = &apart.draws[0].components[0].reached[0];
    assert_eq!(reached.shader.as_deref(), Some("../Lists/Merge.hlsl"));
    assert_eq!(tables(reached), [["../Lists/N.buf"], ["../Lists/U.buf"]]);
}

#[test]
fn a_palette_a_draw_reads_only_on_ways_beside_its_own_buffers_is_one_its_mod_builds() {
    use crate::draw::{walked::Walked, Buffer, Condition, DrawCall, DrawSource, Draws, Skeleton};
    let elsewhere = DrawSource { index: Some(Buffer { file: String::from("I.buf"), ..Default::default() }), ..Default::default() };
    let call = DrawCall { condition: Condition::never(), skeleton: Skeleton::Mod(String::from("resourcearm")), ..DrawCall::drawn(0, 0, 3, None) };
    let on = |when: Condition| Walked { beside: Some(vec![(elsewhere.clone(), when)]), ..walked(std::slice::from_ref(&call)).remove(0) };
    let built = |one: Walked| super::built(&Draws::default(), &[one], &std::collections::BTreeSet::from([String::from("resourcearm")]), None);
    assert_eq!(built(on(Condition::always())), ["resourcearm"]);
    assert!(built(on(Condition::never())).is_empty());
}

#[test]
fn a_part_drawn_again_from_the_game_s_own_buffer_is_not_held_for_a_draw_it_reaches() {
    let again = "[TextureOverrideComponent5]\nhash = aa\nmatch_first_index = 100\nmatch_index_count = 900\nhandling = skip\nrun = CommandListHead\nib = ResourceIndexBuffer\ndrawindexed = 6, 0, 0\nrun = CustomShaderWater\n[CommandListHead]\nResourceSourceIB = copy ib\ncs-t0 = ref ResourceSourceIB\ncs-u0 = ResourceKept\nrun = CustomShaderKeep\nResourceHeadIB = copy ResourceKept\nib = ref ResourceHeadIB\ndrawindexed = 30, 0, 0\n[CustomShaderKeep]\ncs = keep.hlsl\ndispatch = 1, 1, 1\n[CustomShaderWater]\nps = Water.hlsl\ndrawindexedinstanced = 12, 2, 18, 0, 0\n[ResourceSourceIB]\n[ResourceKept]\n[ResourceHeadIB]\n[ResourceIndexBuffer]\nformat = DXGI_FORMAT_R32_UINT\nfilename = Index.buf\n";
    assert_eq!((draws(again).redrawn.left.iter().map(|(c, _)| *c).collect::<Vec<_>>(), lost(again)), (vec![5], None));
}

#[test]
fn a_palette_the_framework_s_merger_writes_in_lists_another_ini_holds_is_not_one_the_mod_builds() {
    let part = r"namespace = Mine
[TextureOverrideComponent0]
hash = aa
match_first_index = 0
match_index_count = 900
handling = skip
run = CommandList\Hair\Prepare
run = CommandList\Hair\Draw
";
    let hair = r"namespace = Hair
[Present]
run = CommandListUpdate
[CommandListUpdate]
ResourceMergedSkeleton = copy ResourceMergedSkeletonRW
[CommandListPrepare]
$\WWMIv1\vg_offset = 77
$\WWMIv1\vg_count = 18
cs-cb8 = ref vs-cb4
cs-u6 = ResourceMergedSkeletonRW
run = CustomShader\WWMIv1\SkeletonMerger
[CommandListDraw]
vs-cb4 = ref ResourceMergedSkeleton
drawindexed = 3, 0, 0
[ResourceMergedSkeleton]
[ResourceMergedSkeletonRW]
";
    let merged = |inis: &[&str]| {
        let read = crate::fixture::draws_of(inis).remove(0);
        let part = &read.components[0];
        (part.merges.iter().map(|m| (m.skeleton.clone(), m.offset, m.count)).collect::<Vec<_>>(), (part.vg_offset, part.vg_count), read.remaps.built)
    };
    let hairs = || (vec![(String::from(r"resource\hair\mergedskeletonrw"), 77, 18)], (Some(77), Some(18)), Vec::<String>::new());
    let read = crate::fixture::draws_of(&[part, hair]);
    assert_eq!(read[0].calls.iter().filter_map(|call| call.skeleton.as_deref()).collect::<Vec<_>>(), [r"resource\hair\mergedskeletonrw"]);
    assert_eq!(merged(&[part, hair]), hairs());
    let referenced = hair.replace("cs-u6 = ResourceMergedSkeletonRW", "cs-u6 = ref ResourceMergedSkeletonRW");
    assert_eq!(crate::fixture::draws_of(&[part, &referenced])[0].remaps.built, Vec::<String>::new());
    let nested = hair.replace("run = CustomShader\\WWMIv1\\SkeletonMerger\n[CommandListDraw]", "run = CommandListMerge\n[CommandListMerge]\nrun = CustomShader\\WWMIv1\\SkeletonMerger\n[CommandListDraw]");
    assert_eq!(merged(&[part, &nested]), hairs());
    let bones = "namespace = Bones\n[CommandListMerge]\nrun = CustomShader\\WWMIv1\\SkeletonMerger\n";
    let third = hair.replace("run = CustomShader\\WWMIv1\\SkeletonMerger\n[CommandListDraw]", "run = CommandList\\Bones\\Merge\n[CommandListDraw]");
    assert_eq!(merged(&[part, &third, bones]), hairs());
    let after = "cs-u6 = ResourceOtherRW\nrun = CustomShader\\WWMIv1\\SkeletonMerger\ncs-u6 = ResourceMergedSkeletonRW\nrun = CustomShaderBuild\n[CustomShaderBuild]\ncs = B.hlsl\ndispatch = 1, 1, 1";
    let own = hair.replace("cs-cb8 = ref vs-cb4\n", "").replace("cs-u6 = ResourceMergedSkeletonRW\nrun = CustomShader\\WWMIv1\\SkeletonMerger", after);
    assert_eq!(crate::fixture::draws_of(&[part, &own])[0].remaps.built, [r"resource\hair\mergedskeletonrw"]);
    let copy = hair.replace(r"run = CustomShader\WWMIv1\SkeletonMerger", "run = CustomShaderMerge\n[CustomShaderMerge]\ncs = M.hlsl\ndispatch = 1, 1, 1");
    assert_eq!(crate::fixture::draws_of(&[part, &copy])[0].remaps.built, Vec::<String>::new());
    let unbound = copy.replace("cs-cb8 = ref vs-cb4\n", "cs-cb8 = ref vs-cb4\ncs-cb8 = null\n");
    assert_eq!(crate::fixture::draws_of(&[part, &unbound])[0].remaps.built, [r"resource\hair\mergedskeletonrw"]);
}

const PRESENT: &str = r"[Constants]
global $instance_id = 0
global persist $foot = 1

[KeyFoot]
key = VK_F1
type = cycle
$foot = 1,2,3

[Present]
PoolMergedSkeleton[$PoolInstanceID[0]] = copy PoolMergedSkeletonRW[$PoolInstanceID[0]]
cs-t9 = ref PoolMergedSkeletonRW[$PoolInstanceID[0]]
cs-u5 = ResourcePivotRW
if $foot == 2
    run = CustomShaderPivot
else
    run = CustomShaderWorn
endif
cs-u5 = null
PoolPivot[$PoolInstanceID[0]] = copy ResourcePivotRW

[TextureOverrideMeshDataCB]
hash = 358d62cb
$instance_id = @vs-cb2

[TextureOverrideMarkBoneDataCB]
hash = f02baf77
match_priority = 0
filter_index = 3381.7777

[TextureOverrideComponent0]
hash = 0a0b0c0d
match_first_index = 0
$PoolInstanceID[#PoolMergedSkeletonRW[$instance_id]] = $instance_id
$\WWMIv1\vg_offset = 0
$\WWMIv1\vg_count = 3
cs-cb8 = ref vs-cb4
cs-u6 = PoolMergedSkeletonRW[$instance_id]
run = CustomShader\WWMIv1\SkeletonMerger
if vs-cb4 == 3381.7777
    vs-cb4 = ref PoolMergedSkeleton[$instance_id]
    if $foot == 2
        vs-cb4 = ref PoolPivot[$instance_id]
    endif
endif
drawindexed = 3, 0, 0

[CustomShaderPivot]
cs = Pivot.hlsl
dispatch = 1, 1, 1

[CustomShaderWorn]
cs = Worn.hlsl
dispatch = 1, 1, 1

[ResourcePivotRW]
type = RWBuffer
format = R32G32B32A32_FLOAT
array = 1024

[PoolInstanceID]
pool_size = 3

[PoolPivot]
pool_size = 3

[PoolMergedSkeleton]
pool_size = 3

[PoolMergedSkeletonRW]
pool_size = 3
type = RWBuffer
format = R32G32B32A32_FLOAT
array = 3072
";

#[test]
fn a_pass_present_runs_is_a_pass_of_the_part_whose_draws_bind_what_it_wrote_at_the_states_they_bind_it() {
    let computes = draws(PRESENT).components[0].computes.clone();
    let foot = |n: i32| std::collections::BTreeMap::from([(String::from("foot"), n)]);
    let read: Vec<(&str, Vec<bool>)> = computes.iter().map(|c| (c.pass.as_str(), [1, 2, 3].map(|n| c.ways.iter().any(|(when, _)| when.holds(&foot(n)))).to_vec())).collect();
    assert_eq!(read, [("CustomShaderPivot", vec![false, true, false])]);
    let unread = PRESENT.replace("        vs-cb4 = ref PoolPivot[$instance_id]\n", "");
    assert!(draws(&unread).components[0].computes.is_empty());
    let listed = PRESENT.replace("cs-t9 = ref PoolMergedSkeletonRW", "run = CommandListBare\n[CommandListBare]\ncs-t9 = ref PoolMergedSkeletonRW").replace("drawindexed = 3, 0, 0\n", "run = CommandListBare\ndrawindexed = 3, 0, 0\n");
    assert_eq!(draws(&listed).components[0].computes.iter().filter(|c| c.pass == "CustomShaderPivot").count(), 1);
}
