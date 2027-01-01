// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeMap, BTreeSet};

use xxmi_framework_table::fixture::LOADER;
use xxmi_eval::{conditions, Binding, Conditions};
use xxmi_program::Program;
use xxmi_host::Scene;

use xxmi_syntax::Stage;

use super::composed::drawn_in;
use super::{beside, lands_elsewhere, shaded, Blend, Input, Own, Param, Place, Shaded};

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
ResourceSavedSheet = ref ps-t7
ps-t0 = ResourceDiffuse
ps-t3 = ResourceMask
ps-t5 = ref ResourceSavedSheet
ps-t6 = ResourceSkin
ps-t8 = ResourceNowhere
ps-cb4 = ResourceWords
ps-cb13 = ref ResourceSaved
ps-t50 = null
ps-t9 = Resource\manager\Thing
vs-t3 = ResourceMoved
vs-t4 = ResourceCopied
cs-t1 = ResourceDiffuse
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
[ResourceSkin]
filename = Textures/Skin.dds
[ResourceWords]
type = Buffer
stride = 16
filename = Material.buf
[ResourceCube]
type = TextureCube
filename = Shaders/Sky.dds
[ResourceSaved]
[ResourceSavedSheet]
[ResourceNowhere]
[ResourceMoved]
";

struct Files(Option<Own>);

impl Place for Files {
    fn file(&self, resource: &str) -> Option<String> {
        let files = [("resourcediffuse", "Textures/Body.dds"), ("resourcemask", "Textures/Mask.dds"), ("resourceskin", "Textures/Skin.dds"), ("resourcewords", "Material.buf"), ("resourcecube", "Shaders/Sky.dds"), ("resourcemoved", "Zero.buf"), ("resourcecopied", "Zero.buf")];
        files.iter().find(|(name, _)| *name == resource).map(|(_, file)| file.to_string())
    }

    fn buffer(&self, _: &str) -> Option<crate::ShaderBuffer> {
        None
    }

    fn file_in(&self, _: usize, file: &str) -> String {
        format!("../{file}")
    }

    fn own_of(&self, _: usize) -> Option<&Own> {
        self.0.as_ref()
    }

    fn copied(&self, resource: &str) -> Vec<String> {
        let copies = if resource == "resourcecopied" { &["resourcecopied", "resourcemoved"][..] } else { &[resource][..] };
        copies.iter().map(ToString::to_string).collect()
    }
}

fn run(ini: &str, place: Files, draw: &str, (skins, tracked): (&[&str], &[&str])) -> Vec<Option<Shaded>> {
    let program = Program::read(ini);
    let host = Scene::drawing(&LOADER, &program);
    let inputs = xxmi_kinds::inputs(&xxmi_kinds::kinds(&LOADER, &[&program]), &Scene::at_rest(&LOADER));
    let found: Conditions = conditions(&program, &host, &inputs);
    let document = xxmi_syntax::Document::parse(ini.as_bytes(), xxmi_syntax::Origin::Included);
    let beside = beside(place, (ini, &document), (&found, &BTreeMap::from([(String::from("textureoverridecomponent3"), 3)])));
    let line = ini.lines().position(|l| l.trim() == draw).unwrap_or_else(|| panic!("no line {draw:?}"));
    let skins: BTreeSet<String> = skins.iter().map(ToString::to_string).collect();
    let mut sheets = Vec::new();
    for slot in tracked.iter().filter_map(|register| found.slot(register)) {
        sheets.resize(sheets.len().max(slot as usize + 1), None);
        sheets[slot as usize] = Some(0);
    }
    found.runs(found.entry("TextureOverrideComponent3"), line).iter().map(|run| shaded(run, &found, &host, &beside, (&skins, &sheets), (&[], &[], &[]))).collect()
}

fn read(ini: &str, draw: &str) -> Shaded {
    run(ini, Files(None), draw, (&["resourceskin"], &["ps-t3"])).into_iter().flatten().next().expect("a shaded draw")
}

#[test]
fn a_hull_or_domain_file_a_draw_s_shaders_name_is_kept_and_written_around_and_a_geometry_file_is_its_stage_null_none() {
    let staged = |lines: &str| read(&SHADED.replace("cull = none\n", lines), "drawindexed = 30, 100, 0");
    let fin = staged("cull = none\nGS = Shaders/Fin.hlsl\nhs = null\nds = Shaders/Split.hlsl\n");
    let want = [(Stage::Domain, String::from("Shaders/Split.hlsl"))];
    assert_eq!((fin.unrun.as_slice(), fin.around(), fin.geometry.as_deref()), (&want[..], Some(&want[0]), Some("Shaders/Fin.hlsl")));
    let null = staged("cull = none\ngs = null\n");
    assert_eq!((null.geometry.as_deref(), null.around(), read(SHADED, "drawindexed = 30, 100, 0").around()), (None, None, None));
    let alone = read(&SHADED.replace("vs = Shaders/Body.hlsl\nps = Shaders/Body.hlsl\n", "gs = Shaders/Fin.hlsl\n"), "drawindexed = 30, 100, 0");
    assert_eq!((alone.ships(), alone.geometry.as_deref(), alone.around()), (true, Some("Shaders/Fin.hlsl"), None));
}

#[test]
fn a_draw_under_a_custom_shader_is_drawn_with_its_files_its_sides_and_what_each_register_of_their_stages_holds() {
    let body = read(SHADED, "drawindexed = 30, 100, 0");
    assert_eq!((body.section.as_str(), body.vertex.as_deref(), body.pixel.as_deref(), body.two_sided), ("CustomShaderBody", Some("Shaders/Body.hlsl"), Some("Shaders/Body.hlsl"), true));
    let inputs: BTreeMap<&str, Input> = body.inputs.iter().map(|(r, i)| (r.as_str(), i.clone())).collect();
    let want = BTreeMap::from([
        ("ps-cb13", Input::Game(String::from("ps-cb4"), None)),
        ("ps-cb4", Input::File(String::from("Material.buf"))),
        ("ps-t0", Input::File(String::from("Textures/Body.dds"))),
        ("ps-t5", Input::Game(String::from("ps-t7"), Some(3))),
        ("ps-t50", Input::Off),
        ("ps-t9", Input::Off),
        ("ps-t8", Input::Unknown),
        ("vs-t3", Input::Computed(String::from("resourcemoved"))),
        ("vs-t4", Input::Computed(String::from("resourcemoved"))),
    ]);
    assert_eq!(inputs, want);
    let back = read(&SHADED.replace("cull = none\n", "cull = BACK\n"), "drawindexed = 30, 100, 0");
    assert!(back.unstated.is_empty() && !back.two_sided);
}

#[test]
fn a_parameter_is_a_number_a_variable_of_the_mod_or_the_clock_scaled_by_condition_and_anything_else_unknown() {
    let ini = SHADED.replace("global persist $shoe = 0\n", "global persist $shoe = 0\nglobal $speed = 0.5\n").replace("x255 = time * 2\n", "x255 = time * 2\nx254 = $shoe * 2\nx253 = time\nx252 = time * $speed\nx251 = time + 1\n");
    let params = read(&ini, "drawindexed = 30, 100, 0").params;
    let rows = |name: &str| params.iter().find(|(p, _)| p == name).map(|(_, v)| v.clone()).unwrap_or_else(|| panic!("no {name}"));
    let one = |name: &str| match rows(name).rows() {
        [(when, held)] if when.is_always() => Some(held.clone()),
        _ => None,
    };
    assert_eq!((one("x255"), one("x253"), one("x252"), one("x251")), (Some(Param::Time(2.0)), Some(Param::Time(1.0)), Some(Param::Time(0.5)), Some(Param::Unknown)));
    let Some(Param::Variable(shoe)) = one("x200") else { panic!("x200 holds {:?}", rows("x200")) };
    let at = |n: i32| rows("x254").at(&BTreeMap::from([(shoe.clone(), n)])).cloned();
    assert_eq!((shoe.ends_with("shoe"), at(0), at(1)), (true, Some(Param::Number(0.0)), Some(Param::Number(2.0))));
}

#[test]
fn a_shader_s_blend_depth_and_mask_are_stated_and_every_line_a_material_cannot_state_is_kept_as_written() {
    let wet = read(SHADED, "drawindexed = 12, 0, 0");
    let state = (&wet.blend, wet.depth_write, wet.depth.as_deref(), wet.write, wet.unstated.is_empty(), wet.overlays);
    assert_eq!(state, (&std::array::from_fn(|_| Some(Blend::Alpha)), Some(false), Some("equal"), Some([7, 0, 0, 0, 0, 0, 0, 0]), true, true));
    assert!(wet.inputs.contains(&(String::from("ps-t11"), Input::File(String::from("Shaders/Sky.dds")))), "{:?}", wet.inputs);
    let all = read(&SHADED.replace("mask[1] = 0\n", "mask[1] = 0xf\n"), "drawindexed = 12, 0, 0");
    assert_eq!((all.write, all.unstated.as_slice()), (Some([7, 0xF, 0, 0, 0, 0, 0, 0]), &[][..]));
    let worded = read(&SHADED.replace("mask[0] = 0x7\n", "mask[0] = seven\n"), "drawindexed = 12, 0, 0");
    assert_eq!(worded.unstated, ["mask[0] = seven"]);
    let decimal = read(&SHADED.replace("mask[0] = 0x7\n", "mask[0] = 11\n"), "drawindexed = 12, 0, 0");
    assert_eq!((decimal.write.map(|w| w[0]), decimal.unstated.as_slice()), (Some(0b0011), &[][..]));
    let off = read(&SHADED.replace("depth_func = equal\n", "depth_enable = false\ndepth_write_mask = zero\n").replacen("depth_write_mask = zero\n", "depth_write_mask = all\n", 1), "drawindexed = 12, 0, 0");
    assert_eq!((off.depth.as_deref(), off.depth_write), (Some("off"), Some(true)));
    let odd = read(&SHADED.replace("depth_func = equal\n", "depth_func = sideways\n").replace("depth_write_mask = zero\n", "depth_write_mask = 0\n"), "drawindexed = 12, 0, 0");
    assert_eq!((odd.depth.as_deref(), odd.depth_write, odd.unstated.first().map(String::as_str)), (None, Some(false), Some("depth_func = sideways")));
    let tested = read(&SHADED.replace("depth_func = equal\n", "depth_enable = true\ndepth_func = equal\n"), "drawindexed = 12, 0, 0");
    let unwritten = read(&SHADED.replace("depth_func = equal\n", "depth_enable = 0\n"), "drawindexed = 12, 0, 0");
    assert_eq!((tested.depth.as_deref(), unwritten.depth.as_deref()), (Some("equal"), Some("off")));
    let lines = "cull = front\nfill = wireframe\nalpha_to_coverage = true\nstencil_enable = true\nblend[1] = ADD ONE ONE\nalpha[2] = ADD ONE ONE\nblend_factor[0] = 0.5\nblend[0] = ADD ONE ONE\n";
    let body = read(&SHADED.replace("cull = none\n", lines), "drawindexed = 30, 100, 0");
    assert_eq!(body.unstated, ["cull = front", "fill = wireframe", "alpha_to_coverage = true", "stencil_enable = true", "alpha[2] = ADD ONE ONE", "blend_factor[0] = 0.5"]);
    assert_eq!((body.two_sided, &body.blend[..3], body.overlays), (false, &[Some(Blend::Add), Some(Blend::Add), None][..], true));
    assert!(!read(SHADED, "drawindexed = 30, 100, 0").overlays);
    assert!(read(&SHADED.replace("cull = none\n", "depth_write_mask = 0\n"), "drawindexed = 30, 100, 0").overlays);
}

#[test]
fn a_draw_under_a_shader_naming_no_file_of_a_stage_keeps_its_own_and_states_both_sides_alone() {
    let bare = SHADED.replace("vs = Shaders/Body.hlsl\nps = Shaders/Body.hlsl\n", "");
    let sides = Shaded { section: String::from("CustomShaderBody"), two_sided: true, ..Shaded::default() };
    let pixel = Shaded { pixel: Some(String::from("Wet.hlsl")), ..Shaded::default() };
    assert!(pixel.ships() && !sides.ships());
    assert_eq!(run(&bare, Files(None), "drawindexed = 30, 100, 0", (&[], &[])), [Some(sides)]);
    let culled = bare.replace("cull = none\n", "cull = back\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\n");
    assert_eq!(run(&culled, Files(None), "drawindexed = 30, 100, 0", (&[], &[])), [None]);
}

#[test]
fn a_shader_of_the_ini_read_is_named_and_spelled_as_that_ini_says_never_as_another() {
    let theirs = "[CUSTOMSHADERBODY]\n";
    let own = super::own(theirs, &xxmi_syntax::Document::parse(theirs.as_bytes(), xxmi_syntax::Origin::Included));
    let body = run(SHADED, Files(Some(own)), "drawindexed = 30, 100, 0", (&[], &[])).into_iter().flatten().next().expect("a shaded draw");
    assert_eq!((body.section.as_str(), body.vertex.as_deref()), ("CustomShaderBody", Some("Shaders/Body.hlsl")));
}

#[test]
fn a_shader_draws_as_another_only_where_every_part_of_its_state_and_its_inputs_are_the_same_under_whichever_section() {
    let body = read(SHADED, "drawindexed = 30, 100, 0");
    let renamed = Shaded { section: String::from("CustomShaderOther"), ..body.clone() };
    let lit = Shaded { pixel: Some(String::from("Shaders/Lit.hlsl")), ..body.clone() };
    let one_sided = Shaded { two_sided: false, ..body.clone() };
    assert_eq!((body.draws_as(&renamed), body.draws_as(&lit), body.draws_as(&one_sided)), (true, false, false));
}

#[test]
fn a_buffer_of_a_format_it_reads_is_typed_one_of_a_stride_structured_and_any_other_is_named_by_its_type_and_format() {
    use super::ShaderBuffer;
    let flow = dxgi_family::Element::parse("R32G32B32A32_FLOAT").unwrap();
    let other = |kind: &str, format: &str| Some(ShaderBuffer::Other { kind: kind.to_string(), format: format.to_string() });
    assert_eq!(ShaderBuffer::of(" Buffer ", "R32G32B32A32_FLOAT", 0), Some(ShaderBuffer::Typed(flow)));
    assert_eq!(ShaderBuffer::of("StructuredBuffer", "R32G32B32A32_FLOAT", 16), other("StructuredBuffer", "R32G32B32A32_FLOAT"));
    assert_eq!([4, 2048].map(|stride| ShaderBuffer::of("StructuredBuffer", "", stride)), [4, 2048].map(|stride| Some(ShaderBuffer::Structured(stride))));
    assert!([0, 6, 2052].iter().all(|stride| ShaderBuffer::of("StructuredBuffer", "", *stride) == other("StructuredBuffer", "")), "a stride Direct3D takes none of");
    assert_eq!(ShaderBuffer::of("Buffer", "D32_FLOAT", 4), other("Buffer", "D32_FLOAT"));
    assert_eq!(ShaderBuffer::of("Texture2D", "R32G32B32A32_FLOAT", 16), None);
}

struct Hem;

impl Place for Hem {
    fn file(&self, _: &str) -> Option<String> {
        None
    }

    fn buffer(&self, resource: &str) -> Option<super::ShaderBuffer> {
        super::ShaderBuffer::of("Buffer", "R32_FLOAT", 4).filter(|_| resource == "resourcehem")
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

#[test]
fn a_resource_is_a_buffer_only_where_its_place_declares_one() {
    let ini = "[TextureOverrideComponent3]\nhash = aa\n";
    let program = Program::read(ini);
    let found = conditions(&program, &Scene::drawing(&LOADER, &program), &xxmi_kinds::inputs(&[], &Scene::at_rest(&LOADER)));
    let document = xxmi_syntax::Document::parse(ini.as_bytes(), xxmi_syntax::Origin::Included);
    let beside = beside(Hem, (ini, &document), (&found, &BTreeMap::new()));
    assert_eq!([beside.buffer("resourcehem"), beside.buffer("resourcediffuse")], [true, false]);
}

#[test]
fn each_render_target_takes_its_own_mask_and_blend_before_the_line_for_every_target() {
    let section = |lines: &str| read(&SHADED.replace("blend = ADD SRC_ALPHA INV_SRC_ALPHA\n", "").replace(&(String::from("mask[0] = 0x7\n") + &(1..8).map(|n| format!("mask[{n}] = 0\n")).collect::<String>() + "alpha[0] = ADD ZERO ONE\n"), lines), "drawindexed = 12, 0, 0");
    let finish = section("blend = ADD ONE INV_SRC_ALPHA\nalpha = ADD ZERO ONE\nmask = 0\nmask[0] = 7\nmask[2] = 7\n");
    assert_eq!((finish.write, &finish.blend, finish.unstated.as_slice()), (Some([7, 0, 7, 0, 0, 0, 0, 0]), &std::array::from_fn(|_| Some(Blend::Premultiplied)), &[][..]));
    let split = section("blend[0] = ADD ONE ONE\nblend[3] = ADD SRC_ALPHA INV_SRC_ALPHA\nmask = 0\nmask[0] = 7\nmask[3] = 7\n");
    assert_eq!(&split.blend[..5], &[Some(Blend::Add), None, None, Some(Blend::Alpha), None]);
    let rest = section("blend = ADD ONE ONE\nalpha = ADD ZERO ONE\nalpha[1] = ADD ONE ONE\nmask[0] = 7\n");
    assert_eq!((rest.write, rest.unstated.as_slice()), (Some([7, 0xF, 7, 7, 7, 7, 7, 7]), &[String::from("alpha[1] = ADD ONE ONE")][..]));
    let kept = section("blend = ADD ONE ONE\nalpha[1] = ADD ONE ONE\nmask = 0\nmask[0] = 0xf\n");
    assert_eq!(kept.unstated, Vec::<String>::new());
    let own = section("blend = ADD ONE ONE\nalpha = ADD ZERO ONE\nalpha[1] = ADD ONE ONE\nmask = 0\nmask[1] = 0xf\n");
    assert_eq!(own.unstated, [String::from("alpha[1] = ADD ONE ONE")]);
    let odd = section("blend[2] = sideways\nmask = 0x1f\n");
    assert_eq!((odd.write, odd.unstated.as_slice()), (None, &[String::from("mask = 0x1f"), String::from("blend[2] = sideways")][..]));
}

#[test]
fn a_draw_masked_to_one_target_lands_elsewhere_under_a_depth_of_the_mod_s_own_unless_that_target_is_the_game_s() {
    let ini = "[TextureOverrideComponent3]\nhash = 12345678\nrun = CustomShaderField\n[CustomShaderField]\nps = Field.hlsl\nmask = 0\nmask[7] = 0xf\no7 = ResourceField\nod = ResourceDepth\ndrawindexed = 30, 100, 0\n[ResourceField]\n[ResourceDepth]\n";
    let program = Program::read(ini);
    let found = conditions(&program, &Scene::drawing(&LOADER, &program), &xxmi_kinds::inputs(&xxmi_kinds::kinds(&LOADER, &[&program]), &Scene::at_rest(&LOADER)));
    let line = ini.lines().position(|l| l.starts_with("drawindexed")).unwrap();
    let run = found.runs(found.entry("TextureOverrideComponent3"), line).remove(0);
    let lands = |register: &str, held: Binding<'static>| {
        let (at, mut run) = (found.slot(register), run.clone());
        run.bound.iter_mut().filter(|(slot, _)| Some(*slot) == at).for_each(|(_, had)| *had = held);
        lands_elsewhere(&run, &found)
    };
    let held = [Binding::Resource("resourcefield"), Binding::Null, Binding::Unknown, Binding::Saved("o0", None), Binding::Game];
    assert_eq!(held.map(|held| lands("o7", held)), [true, true, true, false, false]);
    assert_eq!(held.map(|held| lands("od", held)), [true, false, false, false, false]);
}

#[test]
fn a_draw_lands_apart_where_a_picture_and_a_depth_of_the_mod_s_own_take_it_and_every_other_target_is_null() {
    let ini = "[TextureOverrideComponent3]\nhash = 12345678\nrun = CustomShaderCloth\n[CustomShaderCloth]\nps = Cloth.hlsl\no0 = null\no1 = null\no2 = null\no3 = ResourcePicture\no4 = null\no5 = null\no6 = null\no7 = null\nod = ResourceDepth\ndrawindexed = 30, 100, 0\n[ResourcePicture]\n[ResourceDepth]\n";
    let told = |was: &str, now: &str| {
        assert!(ini.contains(was), "{was}");
        read(&ini.replace(was, now), "drawindexed = 30, 100, 0").apart
    };
    assert!(told("", ""));
    for (was, now) in [("o0 = null", "o0 = ResourcePicture"), ("o0 = null\n", ""), ("o5 = null\n", ""), ("o3 = ResourcePicture\n", ""), ("od = ResourceDepth\n", "")] {
        assert!(!told(was, now), "{now}");
    }
}

#[test]
fn a_composed_texture_is_drawn_in_an_uncompressed_format_it_is_read_in_whose_channels_are_whole_bytes_and_unsigned() {
    let [rgba8, srgb, half, red8] = [28, 29, 10, 61];
    assert!([rgba8, srgb, half, red8].into_iter().all(drawn_in));
    let [typeless, block, packed, red16f, integer, signed, index, none] = [27, 98, 26, 54, 30, 37, 42, 9999];
    assert!(![typeless, block, packed, red16f, integer, signed, index, none].into_iter().any(drawn_in));
}
