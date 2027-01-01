// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_framework_table::fixture::LOADER;
use xxmi_eval::conditions;
use xxmi_program::Program;
use xxmi_host::Scene;
use xxmi_logic::{first_holding, Condition, Rows};

use super::{beside, render, Drawn, Input, Left, Own, Param, Place, Refused, Render, Wearing};

const LAYERED: &str = r"
[Constants]
global persist $arm = 0
global persist $sock = 0
global $opacity = 1

[KeyArm]
key = VK_F1
type = cycle
$arm = 0,-1

[KeySock]
key = VK_F2
type = cycle
$sock = 0,-1

[TextureOverrideComponent3]
hash = 46159a16
match_first_index = 0
match_index_count = 900
handling = skip
x150 = 1
if $arm == 0
    $opacity = 1
else
    $opacity = 0
endif
ps-t3 = ResourceMain
run = CommandListLayerApply
drawindexed = 900, 0, 0

[CommandListLayerSetParams]
x200 = 2
x201 = $opacity
y201 = $sock
x255 = time

[CommandListLayerApply]
ResourceLayerBase = ref ps-t3
ps-t100 = ref ResourceLayerBase
ps-t101 = ref ResourceLayerTex0
run = CommandListLayerSetParams
run = CustomShaderLayerComposite
x198 = 4
ps-t3 = ref ResourceLayerComposite

[CustomShaderLayerComposite]
vs = Shader/LayerComposite.hlsl
ps = Shader/LayerComposite.hlsl
gs = null
x199 = 3
blend = ADD ONE ZERO
alpha = ADD ONE ZERO
cull = none
topology = triangle_strip
o0 = set_viewport no_view_cache ResourceLayerComposite
draw = 4, 0

[ResourceMain]
filename = Textures/main.dds
[ResourceLayerTex0]
filename = Textures/Pattern.png
[ResourceLayerBase]
[ResourceLayerComposite]
type = Texture2D
format = DXGI_FORMAT_R8G8B8A8_UNORM_SRGB
width = 2048
height = 1024
";

pub(super) struct Files;

impl Place for Files {
    fn file(&self, resource: &str) -> Option<String> {
        let files = [("resourcemain", "Textures/main.dds"), ("resourcelayertex0", "Textures/Pattern.png")];
        files.iter().find(|(name, _)| *name == resource).map(|(_, file)| file.to_string())
    }

    fn buffer(&self, _: &str) -> Option<crate::ShaderBuffer> {
        None
    }

    fn file_in(&self, _: usize, file: &str) -> String {
        file.to_string()
    }

    fn own_of(&self, _: usize) -> Option<&Own> {
        None
    }

    fn copied(&self, resource: &str) -> Vec<String> {
        vec![resource.to_string()]
    }
}

fn read_worn(ini: &str, wearing: &Wearing) -> Result<Render, Refused> {
    let program = Program::read(ini);
    let host = Scene::drawing(&LOADER, &program);
    let inputs = xxmi_kinds::inputs(&xxmi_kinds::kinds(&LOADER, &[&program]), &Scene::at_rest(&LOADER));
    let found = conditions(&program, &host, &inputs);
    let document = xxmi_syntax::Document::parse(ini.as_bytes(), xxmi_syntax::Origin::Included);
    let beside = beside(Files, (ini, &document), (&found, &BTreeMap::new()));
    let line = ini.lines().collect::<Vec<_>>().iter().rposition(|l| l.trim().starts_with("draw")).expect("the pass's draw");
    let rendered = found.renders("customshaderlayercomposite").unwrap_or_else(|| panic!("a render in {ini}")).clone();
    let runs = found.runs(found.entry("TextureOverrideComponent3"), line);
    render(&runs, &rendered, (&found, &host), &beside, (ini, &document), wearing)
}

#[test]
fn a_resource_s_file_is_the_one_where_the_mod_s_files_lie_says() {
    let program = Program::read(LAYERED);
    let host = Scene::drawing(&LOADER, &program);
    let inputs = xxmi_kinds::inputs(&xxmi_kinds::kinds(&LOADER, &[&program]), &Scene::at_rest(&LOADER));
    let found = conditions(&program, &host, &inputs);
    let document = xxmi_syntax::Document::parse(LAYERED.as_bytes(), xxmi_syntax::Origin::Included);
    let beside = beside(Files, (LAYERED, &document), (&found, &BTreeMap::new()));
    assert_eq!((beside.file("resourcemain").as_deref(), beside.file("resourcelayerbase")), (Some("Textures/main.dds"), None));
}

fn read(ini: &str) -> Result<Render, Refused> {
    read_worn(ini, &Wearing { worn: vec![(Condition::always(), Some(String::from("Textures/main.dds")))], others: Vec::new() })
}

fn at<'r, T>(rows: &'r [(String, Rows<T>)], key: &str) -> &'r [(Condition, T)] {
    rows.iter().find(|(had, _)| had == key).map(|(_, rows)| rows.rows()).unwrap_or_default()
}

fn by_arm<T: std::fmt::Debug>(rows: &[(Condition, T)], arm: i32) -> Option<String> {
    let held = first_holding(rows.iter().map(|(when, held)| (when.meaning(), Some(format!("{held:?}")))), None);
    held.at(|variable| if variable.ends_with("arm") { arm } else { 0 }).clone()
}

#[test]
fn a_pass_drawing_the_mod_s_files_into_a_texture_its_part_wears_is_a_render_of_that_texture_stating_whole_what_the_ini_binds() {
    let layered = read(LAYERED).expect("a render");
    let drawn = (layered.section.as_str(), layered.vertex.as_str(), layered.pixel.as_str(), layered.target.as_str(), layered.size, layered.srgb, layered.drawn);
    assert_eq!(drawn, ("CustomShaderLayerComposite", "Shader/LayerComposite.hlsl", "Shader/LayerComposite.hlsl", "resourcelayercomposite", [2048, 1024], true, Drawn { vertices: 4, instances: 1, strip: true }));
    assert_eq!((layered.replaces.as_str(), layered.when.is_always()), ("Textures/main.dds", true));
    let file = |name: &str| Input::File(name.to_string());
    let inputs: Vec<(&str, Vec<&Input>)> = layered.inputs.iter().map(|(register, rows)| (register.as_str(), rows.rows().iter().map(|(_, input)| input).collect())).collect();
    assert_eq!(inputs, [("ps-t100", vec![&file("Textures/main.dds")]), ("ps-t101", vec![&file("Textures/Pattern.png")]), ("ps-t3", vec![&file("Textures/main.dds")])]);
    let names: Vec<&str> = layered.params.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["x150", "x198", "x199", "x200", "x201", "x255", "y201"]);
    assert!(matches!(at(&layered.params, "y201"), [(_, Param::Variable(v))] if v.ends_with("sock")));
    assert!(matches!(at(&layered.params, "x255"), [(_, Param::Time(_))]));
    let opacity = at(&layered.params, "x201");
    assert_eq!((by_arm(opacity, 0), by_arm(opacity, -1)), (Some(format!("{:?}", Param::Number(1.0))), Some(format!("{:?}", Param::Number(0.0)))));
    let switched = LAYERED.replace("run = CommandListLayerSetParams\n", "if $arm == 0\n    ps-t102 = ref ResourceMain\nelse\n    ps-t102 = ref ResourceLayerTex0\nendif\nrun = CommandListLayerSetParams\n");
    let render = read(&switched).expect("a render");
    let worn = at(&render.inputs, "ps-t102");
    assert_eq!((by_arm(worn, 0), by_arm(worn, -1)), (Some(format!("{:?}", file("Textures/main.dds"))), Some(format!("{:?}", file("Textures/Pattern.png")))));
}

#[test]
fn what_a_description_cannot_state_is_left_out_with_its_reason() {
    let unread = LAYERED.replace("x200 = 2\n", "x200 = 2\nx202 = $nowhere * 2\nps-t102 = ref vs-t0\nps-t103 = ResourceNowhere\nps-t104 = ref ps-t104\n").replace("[KeyArm]", "[CommandListNeverRun]\nz9 = 1\n\n[KeyArm]");
    let render = read(&unread).expect("a render");
    let left = [("ps-t102", Left::Game), ("ps-t103", Left::Unread), ("ps-t104", Left::Game), ("x202", Left::Unread), ("z9", Left::Unset)];
    assert_eq!(render.left, left.map(|(key, why)| (String::from(key), why)));
    assert!(["ps-t102", "ps-t103"].iter().all(|register| at(&render.inputs, register).is_empty()) && at(&render.params, "x202").is_empty());
}

#[test]
fn a_target_of_another_shape_or_space_is_drawn_as_its_section_states() {
    let started = |draw: &str| read(&LAYERED.replace("draw = 4, 0\n", draw)).expect("a render").drawn;
    assert_eq!([started("draw = 4, 2\n"), started("drawinstanced = 4, 1, 3, 0\n")], [Drawn { vertices: 4, instances: 1, strip: true }; 2]);
    let linear = read(&LAYERED.replace("_UNORM_SRGB", "_UNORM").replace("topology = triangle_strip\n", "")).expect("a render");
    assert_eq!((linear.srgb, linear.drawn.strip), (false, false));
    assert!(!read(&LAYERED.replace("topology = triangle_strip\n", "topology = triangle_list\n")).expect("a render").drawn.strip);
    assert_eq!(read(&LAYERED.replace("height = 1024", "height = 16384")).expect("a render").size, [2048, 16384]);
}

#[test]
fn a_pass_that_is_not_a_render_says_why() {
    let masked = String::from("mask = 0x7\n") + &(1..8).map(|n| format!("mask[{n}] = 0\n")).collect::<String>();
    let cases = [
        ("draw = 4, 0\n", "vb0 = ResourceMain\ndraw = 4, 0\n", Refused::VertexBuffer),
        ("draw = 4, 0\n", "oD = ResourceMain\ndraw = 4, 0\n", Refused::Writes(String::from("oD = ResourceMain"))),
        ("draw = 4, 0\n", "draw = 4, 0\ndraw = 4, 0\n", Refused::Draws(2)),
        ("draw = 4, 0\n", "drawinstanced = 4, 2, 0, 0\n", Refused::Instances(2)),
        ("draw = 4, 0\n", "draw = 0, 0\n", Refused::DrawnBy(String::from("draw = 0, 0"))),
        ("draw = 4, 0\n", "drawinstanced = 4, 0, 0, 0\n", Refused::DrawnBy(String::from("drawinstanced = 4, 0, 0, 0"))),
        ("topology = triangle_strip\n", "topology = point_list\n", Refused::Topology(String::from("point_list"))),
        ("gs = null\n", "gs = Shader/Extrude.hlsl\n", Refused::Stage(String::from("gs"))),
        ("blend = ADD ONE ZERO\n", "blend = ADD SRC_ALPHA INV_SRC_ALPHA\n", Refused::Blends(String::from("blend = ADD SRC_ALPHA INV_SRC_ALPHA"))),
        ("alpha = ADD ONE ZERO\n", "alpha = sideways\n", Refused::Blends(String::from("alpha = sideways"))),
        ("cull = none\n", "cull = front\n", Refused::States(String::from("cull = front"))),
        ("cull = none\n", masked.as_str(), Refused::Masked(7)),
        ("width = 2048\n", "width = screen\n", Refused::Size(String::from("screen"))),
        ("width = 2048\n", "width = 16385\n", Refused::Size(String::from("16385"))),
        ("height = 1024\n", "height = 0\n", Refused::Size(String::from("0"))),
        ("format = DXGI_FORMAT_R8G8B8A8_UNORM_SRGB\n", "", Refused::Format(String::new())),
        ("format = DXGI_FORMAT_R8G8B8A8_UNORM_SRGB\n", "format = DXGI_FORMAT_UNKNOWN\n", Refused::Format(String::from("DXGI_FORMAT_UNKNOWN"))),
        ("ps = Shader/LayerComposite.hlsl\n", "", Refused::Stages),
        ("[ResourceMain]\n", "[CommandListClear]\nps-u1 = ResourceLayerComposite\n[ResourceMain]\n", Refused::Shared(String::from("resourcelayercomposite"))),
    ];
    for (from, to, why) in cases {
        assert_eq!(read(&LAYERED.replace(from, to)).err(), Some(why), "{to}");
    }
}

#[test]
fn a_render_is_worn_only_where_every_draw_of_its_file_wears_it_and_it_draws() {
    let (main, pattern) = (Some("Textures/main.dds"), Some("Textures/Pattern.png"));
    let owned = |rows: Vec<(Condition, Option<&str>)>| rows.into_iter().map(|(when, file)| (when, file.map(str::to_string))).collect();
    let refused = |worn: Vec<(Condition, Option<&str>)>, others| read_worn(LAYERED, &Wearing { worn: owned(worn), others: owned(others) }).err();
    let always = Condition::always;
    assert_eq!([refused(vec![(always(), main), (always(), pattern)], vec![]), refused(vec![(always(), main), (always(), None)], vec![]), refused(vec![], vec![])], [Some(Refused::Replaces), Some(Refused::Replaces), Some(Refused::Replaces)]);
    let elsewhere = Some(Refused::Worn(String::from("Textures/main.dds")));
    assert_eq!([refused(vec![(always(), main)], vec![(always(), main)]), refused(vec![(always(), main)], vec![(always(), None)])], [elsewhere.clone(), elsewhere]);
    assert_eq!(refused(vec![(always(), main)], vec![(Condition::never(), main), (always(), pattern)]), None);
    let gated = LAYERED.replace("run = CommandListLayerApply\n", "if $sock == 0\n    run = CommandListLayerApply\nendif\n");
    let stale = |worn: Condition| read_worn(&gated, &Wearing { worn: vec![(worn, main.map(str::to_string))], others: Vec::new() });
    let when = stale(Condition::never()).expect("a render").when;
    assert!(!when.is_always());
    assert_eq!([stale(always()).err(), stale(when).err()], [Some(Refused::Stale), None]);
}
