// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_host::{filters::entry_sets_in, Host, Scene};
use xxmi_framework_table::{Forward, Importer, Known};
use xxmi_program::{Program, Role};
use xxmi_facts::Seen;
use xxmi_logic::expr::Value;
use xxmi_kinds::{kinds, Drive};
use xxmi_settle::settle;
use xxmi_frameworks::WWMI;

fn scene() -> Scene<'static> {
    Scene::at_rest(&WWMI)
}

#[test]
fn the_cores_namespaces_the_libraries_and_the_exporters_flags_are_the_loaders() {
    let host = scene();
    for name in [r"\wwmiv1\vg_count", r"\rabbitfx\h", r"\modmanageragl\group_9\active_slot", r"\shaderfixes\help.ini\x", r"\time\deltatime", r"\someone\master\active", "mod_enabled"] {
        assert!(host.framework().owns(name), "{name}");
    }
    for name in [r"\someone\master\swapvar", "swapvar", r"\shaderfixes\x", r"\wwmiv1x\vg_count", r"\time\elsewhere"] {
        assert!(!host.framework().owns(name), "{name}");
    }
}

#[test]
fn a_compute_pass_is_read_by_the_registers_wwmis_shaders_declare() {
    let host = scene();
    assert_eq!(host.framework().importer(r"customshader\wwmiv1\blendremapper", 34), Some(Importer::BlendReverse));
    assert_eq!(host.framework().importer(r"customshader\blendremapper", 35), Some(Importer::BlendRemap));
    assert_eq!(host.framework().importer("skeletonremapper", 37), Some(Importer::BlendForward));
    assert_eq!(host.framework().importer("shapekeybatchoverrider", 33), Some(Importer::ShapeOffsets));
    assert_eq!(host.framework().importer("loadshapekeysbatch", 1), Some(Importer::ShapeVertexOffsets));
    assert_eq!(host.framework().importer("blendremapper", 36), None);
    assert_eq!(host.framework().importer("somethingelse", 34), None);
    assert_eq!(host.framework().importer("customshaderwwmiextendedblendremapper", 35), Some(Importer::BlendRemap));
    assert_eq!(host.framework().importer("customshaderwwmiextendedskeletonremapper", 37), Some(Importer::BlendForward));
    assert_eq!(WWMI.importer_pass(r"CustomShader\WWMIv1\BlendRemapper"), Some(("blendremapper", true)));
    assert_eq!(WWMI.importer_pass(r"CustomShader\Mine\BlendRemapper"), Some(("blendremapper", false)));
    assert_eq!(WWMI.importer_pass("CustomShaderMyShapeKeyBatchOverrider"), Some(("shapekeybatchoverrider", false)));
    assert_eq!(host.framework().importer("commandlistreloadshapekeys", 0), None);
}

#[test]
fn a_pass_is_known_by_its_name_or_where_a_shader_of_the_mods_own_by_the_registers_its_run_binds() {
    let known = |run: &str, bound: &[&str]| WWMI.known(run, &|register| bound.contains(&register));
    assert_eq!(known(r"CustomShader\WWMIv1\SkeletonMerger", &[]), Some((Known::Merger, true)));
    assert_eq!(known("CustomShaderWWMIExtendedSkeletonRemapper", &[]), Some((Known::Remapper(Importer::BlendForward), false)));
    assert_eq!(known("CustomShaderSkeletonRemapper1024", &[]), Some((Known::Remapper(Importer::BlendForward), false)));
    assert_eq!(known("CustomShaderSkeletonRemapper1024b", &[]), None);
    assert_eq!(known("CustomShaderBones", &["cs-cb8", "cs-u6"]), Some((Known::Merger, false)));
    assert_eq!(known("CustomShaderIds", &["cs-t34", "cs-t35"]), Some((Known::Remapper(Importer::BlendReverse), false)));
    assert_eq!(known("CustomShaderPalette", &["cs-t37", "cs-t38", "cs-u5"]), Some((Known::Remapper(Importer::BlendForward), false)));
    assert_eq!(known("CustomShaderPalette", &["cs-cb8", "cs-u6", "cs-t37", "cs-t38", "cs-u5"]), Some((Known::Remapper(Importer::BlendForward), false)));
    for bound in [&["cs-u6"][..], &["cs-t34"], &["cs-t37", "cs-t38"], &["cs-t37", "cs-u5"]] {
        assert_eq!(known("CustomShaderMine", bound), None, "{bound:?}");
    }
    assert_eq!(known("CommandListBones", &["cs-cb8", "cs-u6"]), None);
    assert_eq!(WWMI.forward(), Some(Forward { table: String::from("cs-t37"), skeleton: "cs-t38", palette: "cs-u5" }));
}

#[test]
fn wwmis_shaders_read_rabbitfxs_tag_where_a_mod_tags_none_of_its_own() {
    let source = "[TextureOverrideComponent0]\nhash = 12345678\nmatch_first_index = 0\nmatch_index_count = 100\nif ps == 1718.1\n    ps-t0 = ResourceA\nendif\ndrawindexed = 100, 0, 0\n[ResourceA]\n";
    let program = Program::read(source).seeing(Seen::default().with(0, 100, [(0, 98)]));
    let sets = entry_sets_in(&program, &Scene::drawing(&WWMI, &program), &program);
    assert_eq!(sets.iter().map(|set| set.first().copied()).collect::<Vec<_>>(), [Some(Value::Num(1718.1))]);
}

#[test]
fn rabbitfxs_run_reads_a_glow_sheet_at_t17_and_a_cutout_mask_at_t18_and_no_other_list_does() {
    let host = scene();
    assert_eq!(host.framework().sheet(r"commandlist\rabbitfx\run", 17), Some(Role::new("glow")));
    assert_eq!(host.framework().sheet(r"commandlist\rabbitfx\run", 18), Some(Role::new("cutoutmap")));
    assert_eq!(host.framework().sheet(r"commandlist\rabbitfx\settextures", 18), None);
    assert_eq!(host.framework().sheet(r"commandlist\rabbitfx\run", 4), None);
    assert_eq!(host.framework().sheet(r"commandlist\other\run", 17), None);
}

#[test]
fn rabbitfxs_lists_bind_six_sheets_and_two_effects_only_run_cuts_by_the_fx_map_and_each_clear_ends_its_own() {
    let host = scene();
    let (namespace, roles) = host.framework().sets(r"commandlist\rabbitfx\settextures").expect("a list that sets sheets");
    assert_eq!((namespace, roles.len()), ("rabbitfx", 6));
    assert_eq!(host.framework().sets(r"commandlist\rabbitfx\run"), Some(("rabbitfx", &[Role::new("glow"), Role::new("fx")][..])));
    assert_eq!(host.framework().sets(r"commandlist\rabbitfx\clear"), host.framework().sets(r"commandlist\rabbitfx\run"));
    assert_eq!(host.framework().sets(r"commandlist\rabbitfx\cleartsr"), host.framework().sets(r"commandlist\rabbitfx\settextures"));
    assert_eq!(host.framework().sets_at(r"commandlist\rabbitfx\cleartsr"), [60, 61, 62, 63, 64, 65]);
    assert!(WWMI.ends(r"commandlist\rabbitfx\cleartsr") && WWMI.ends(r"commandlist\rabbitfx\clear"));
    assert!(!WWMI.ends(r"commandlist\rabbitfx\settextures") && !WWMI.ends(r"commandlist\rabbitfx\run"));
    assert_eq!(["fx", "glow", "diffuse"].map(|role| WWMI.cuts_by(Role::new(role))), [true, false, false]);
}

#[test]
fn a_library_gives_each_spelling_a_mod_wrote_its_role_whatever_namespace_it_was_written_in() {
    let host = scene();
    assert_eq!(host.framework().role_of("rabbitfx", "glowmap"), Some(Role::new("glow")));
    assert_eq!(host.framework().role_of("somebodys", "fxmap"), Some(Role::new("fx")));
    assert_eq!(host.framework().role_of("rabbitfx", "diffuse"), Some(Role::new("diffuse")));
    assert_eq!(host.framework().role_of("rabbitfx", "glow"), None);
    assert_eq!(host.framework().role_of("rabbitfx", "glowgradient"), None);
}

#[test]
fn the_cores_mod_id_reads_as_zero_its_mods_on_and_a_managers_slot_as_the_one_the_mod_declares() {
    let program = Program::read("[Constants]\nglobal $managed_slot_id = 3\n");
    let host = Scene::drawing(&WWMI, &program);
    assert_eq!(host.variable(r"\wwmiv1\mod_id"), Some(0.0));
    assert_eq!(host.variable(r"\wwmiv1\enable_mods"), Some(1.0));
    assert_eq!(host.variable(r"\modmanageragl\group_9\active_slot"), Some(3.0));
    assert_eq!(host.variable(r"\modmanageragl\active_slot"), Some(3.0));
    assert_eq!(scene().variable(r"\modmanageragl\group_9\active_slot"), None);
    assert_eq!(host.variable(r"\wwmiv1\vg_count"), None);
}

#[test]
fn a_mod_writing_the_cores_shape_key_and_scale_variables_drives_them() {
    let program = Program::read(
        r"[Constants]
global persist $belt = 0
global persist $size = 1
[KeyBelt]
key = b
type = cycle
$belt = 0,1
[KeySize]
key = s
type = cycle
$size = 1,2
[Present]
$\WWMIv1\shapekey_id = 89
$\WWMIv1\shapekey_value = $belt
$\WWMIv1\custom_mesh_scale = $size
",
    );
    let found = kinds(&WWMI, &[&program]);
    let drives = |name: &str| found.iter().find(|v| v.name == name).map(|v| v.drives.clone());
    assert_eq!(drives("belt"), Some(vec![Drive::ShapeKey(89)]));
    assert_eq!(drives("size"), Some(vec![Drive::MeshScale]));
}

#[test]
fn a_program_reads_the_cores_mod_id_as_the_loader_gives_it() {
    let program = Program::read("[Constants]\nglobal $x = 0\n[Present]\nif $\\WWMIv1\\mod_id == 0\n    $x = 1\nendif\n");
    let settled = settle(&program, &Scene::drawing(&WWMI, &program), &BTreeMap::new());
    assert_eq!(settled.value("x"), Value::Num(1.0));
}
