// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{parse, ModIni};

const SAMPLE: &str = r#"
; WWMI BETA-5 INI

[Constants]
global $required_wwmi_version = 0.96
global $object_guid = 282999
global $mesh_vertex_count = 275855
global $mod_id = -1000
global $state_id = 0
global persis $Harness = 0
global persis $Body = 0

[KeyToggleHarness]
condition = $object_detected
key = [
type = cycle
$Harness = 0,1

[KeyToggleBody]
condition = $object_detected
key = .
type = cycle
$Body = 0,1

[ResourceModName]
type = Buffer
data = "Aemeath Bunny Girl"

[ResourceModAuthor]
type = Buffer
data = "Unknown Author"

[ResourceModDesc]
; type = Buffer
; data = "Empty Mod Description"

[TextureOverrideMarkBoneDataCB]
hash = 1234abcd
"#;

#[test]
fn reads_constants() {
    let ini = parse(SAMPLE);
    assert_eq!(ini.object_guid, Some(282999));
    assert_eq!(ini.mesh_vertex_count, Some(275855));
}

#[test]
fn only_persistent_globals_count_as_variants() {
    assert_eq!(parse(SAMPLE).variables, vec!["Harness", "Body"]);
}

#[test]
fn a_persistent_global_that_initialises_nothing_is_still_a_variable() {
    let ini = parse("[Constants]\nglobal persist $ActiveCharacter\npost $ActiveCharacter = 0\n");

    assert_eq!(ini.variables, vec!["ActiveCharacter"]);
}

#[test]
fn a_line_in_constants_that_declares_nothing_is_still_ignored() {
    let ini = parse("[Constants]\nendif\nrun = CommandListSomething\n$notglobal = 1\n");

    assert!(ini.variables.is_empty());
}

#[test]
fn placeholder_metadata_is_not_metadata() {
    let ini = parse(SAMPLE);
    assert_eq!(ini.name.as_deref(), Some("Aemeath Bunny Girl"));
    assert_eq!(ini.author, None);
    assert_eq!(ini.description, None);
}

#[test]
fn detects_overrides() {
    assert!(parse(SAMPLE).has_overrides);
    assert!(parse(SAMPLE).is_entry_point());
}

#[test]
fn section_names_are_case_insensitive() {
    assert_eq!(
        parse("[constants]\nglobal $object_guid = 42\n").object_guid,
        Some(42)
    );
}

#[test]
fn non_ascii_section_names_do_not_panic() {
    for name in ["[Key上裝]", "[KeyToggle上]", "[上裝切換]", "[Ke]", "[]"] {
        let _ = parse(&format!("{name}\nkey = a\n"));
    }
}

#[test]
fn an_include_fragment_is_not_an_entry_point() {
    assert!(!parse("[ResourceTex]\nfilename = Textures/foo.dds\n").is_entry_point());
}

#[test]
fn empty_input_does_not_panic() {
    assert_eq!(parse(""), ModIni::default());
}

#[test]
fn reads_namespace() {
    let ini = parse("namespace = author\\modname\n[Constants]\nglobal $object_guid = 7\n");
    assert_eq!(ini.namespace.as_deref(), Some("author\\modname"));
    assert_eq!(parse("namespace =\n[Constants]\n").namespace.as_deref(), Some(""));
}

#[test]
fn a_namespace_inside_a_section_is_not_the_files() {
    let ini = parse("[Constants]\nglobal $x = 1\n[Other]\nnamespace = author\\modname\n");
    assert_eq!(ini.namespace, None);
}

#[test]
fn a_declaration_the_loader_refuses_is_no_variable() {
    let ini = parse("[Constants]\nglobal persist $2 = 0\nglobal persist $XRes = 1024 ;wide\nglobal persist $ok = 0\npersist $bare = 1\n");
    assert_eq!(ini.variables, ["ok"]);
}

#[test]
fn overrides_do_not_swallow_the_sections_after_them() {
    let ini = parse(
        "namespace = whoever\theirmod\n[TextureOverrideBody]\nhash = abc\n\n[Constants]\nglobal $object_guid = 42\n\
         \n[Other]\nnamespace = someone_else\n",
    );
    assert!(ini.has_overrides);
    assert_eq!(ini.object_guid, Some(42));
    assert_eq!(ini.namespace.as_deref(), Some("whoever\theirmod"));
}

#[test]
fn a_mod_that_overrides_only_shaders_is_an_entry_point() {
    let regex = parse("namespace = Probe\n\n[ShaderRegexFade]\nshader_model = ps_5_0\n");
    assert!(regex.is_entry_point());

    let by_hash = parse("[ShaderOverrideOutline]\nhash = 0123456789abcdef\n");
    assert!(by_hash.is_entry_point());
}

#[test]
fn an_ini_that_overrides_nothing_is_still_a_fragment() {
    assert!(!parse("[Constants]\nglobal $x = 1\n").is_entry_point());
    assert!(!parse("[ResourceThing]\nfilename = a.dds\n").is_entry_point());
}
