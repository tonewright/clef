// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use xxmi_syntax::link::fixture::Held;
use xxmi_syntax::link::{load, Beside, File, Include, Linked, LoadSet, Loaded, Registry};
use xxmi_syntax::{link, Names, Origin, Referent, Variable};
use xxmi_syntax::statement::Statement;

fn disk(files: &[(&str, &str)]) -> Held {
    let mut held = Held::default();
    files.iter().for_each(|(path, text)| held.write(&format!("loader\\{path}"), text));
    held
}

fn loaded(disk: &Held) -> (Vec<Loaded>, Vec<Include>) {
    load(disk, Path::new("loader"), "d3dx.ini")
}

fn paths(disk: &Held) -> Vec<String> {
    loaded(disk).0.into_iter().map(|file| file.path).collect()
}

fn linked(files: &[Loaded]) -> LoadSet<'_> {
    LoadSet::new(files.iter().map(File::parse).collect())
}

fn statement_of(set: &LoadSet, entry_key: &str, file: u32) -> Vec<Statement> {
    let entry = set.entries().iter().position(|e| e.key == entry_key.as_bytes()).expect("entry") as u32;
    set.list(entry).lines.iter().filter(|l| set.entries()[entry as usize].parts[l.part as usize].0 == file).map(|l| l.statement).collect()
}

const MAIN: &str = "[Include]\ninclude_recursive = Mods\nexclude_recursive = DISABLED*\n";

#[test]
fn recursion_reads_files_before_folders_sorted_without_case_and_skips_excluded_names() {
    let d = disk(&[
        ("d3dx.ini", MAIN),
        ("Mods\\b.ini", ""),
        ("Mods\\A.ini", ""),
        ("Mods\\a\\x.ini", ""),
        ("Mods\\DISABLED_c\\x.ini", ""),
        ("Mods\\notes.INI", ""),
    ]);
    assert_eq!(paths(&d), vec!["d3dx.ini", "", "Mods\\A.ini", "Mods\\b.ini", "Mods\\a\\x.ini"]);
}

#[test]
fn an_include_in_an_included_file_is_relative_to_it_and_read_after_the_first_round() {
    let d = disk(&[
        ("d3dx.ini", "[Include]\ninclude = Core\\core.ini\ninclude_recursive = Mods\n"),
        ("Core\\core.ini", "namespace = Core\n[IncludeMore]\ninclude = more.ini\n"),
        ("Core\\more.ini", ""),
        ("Mods\\m.ini", ""),
    ]);
    assert_eq!(paths(&d), vec!["d3dx.ini", "", "Core\\core.ini", "Mods\\m.ini", "Core\\more.ini"]);
}

#[test]
fn exclude_recursive_is_read_without_case_from_the_main_files_own_include_section() {
    let d = disk(&[("d3dx.ini", "[Include]\ninclude_recursive = Mods\nExclude_Recursive = DISABLED*\n"), ("Mods\\DISABLED_x\\m.ini", "")]);
    assert_eq!(paths(&d), vec!["d3dx.ini", ""]);
    let namespaced = disk(&[("d3dx.ini", "namespace = top\n[Include]\ninclude_recursive = Mods\nexclude_recursive = DISABLED*\n"), ("Mods\\DISABLED_x\\m.ini", "")]);
    assert_eq!(paths(&namespaced), vec!["d3dx.ini", "", "Mods\\DISABLED_x\\m.ini"]);
}

#[test]
fn an_include_section_is_erased_once_read_so_a_later_file_may_repeat_its_name() {
    let empty = disk(&[("d3dx.ini", "[Include]\ninclude = a.ini\n"), ("a.ini", "namespace =\n[Include]\ninclude = b.ini\n"), ("b.ini", "")]);
    assert_eq!(paths(&empty), vec!["d3dx.ini", "", "a.ini", "b.ini"]);
    let shared = disk(&[
        ("d3dx.ini", "[Include]\ninclude = a.ini\n"),
        ("a.ini", "namespace = lib\n[Include]\ninclude = sub\\c.ini\n"),
        ("sub\\c.ini", "namespace = lib\n[Include]\ninclude = d.ini\n"),
        ("sub\\d.ini", ""),
    ]);
    assert_eq!(paths(&shared), vec!["d3dx.ini", "", "a.ini", "sub\\c.ini", "sub\\d.ini"]);
}

#[test]
fn an_include_in_a_file_without_a_namespace_is_relative_to_the_loader() {
    let d = disk(&[("d3dx.ini", "[Include]\ninclude = Mods\\a.ini\n"), ("Mods\\a.ini", "namespace =\n[IncludeX]\ninclude = b.ini\n"), ("b.ini", "")]);
    assert_eq!(paths(&d), vec!["d3dx.ini", "", "Mods\\a.ini", "b.ini"]);
}

#[test]
fn include_keys_are_case_sensitive() {
    let d = disk(&[("d3dx.ini", "[Include]\nInclude = a.ini\n"), ("a.ini", "")]);
    let (files, actions) = loaded(&d);
    assert_eq!(files.len(), 2);
    assert!(matches!(&actions[0], Include::Unrecognised { key, .. } if key == "Include"));
}

#[test]
fn a_reference_resolves_in_its_own_namespace_then_as_written() {
    let d = disk(&[
        ("d3dx.ini", MAIN),
        ("Mods\\a.ini", "[CommandListX]\n[TextureOverrideA]\nrun = CommandListX\n"),
        ("Mods\\b.ini", "[TextureOverrideB]\nrun = CommandListX\nrun = CommandList\\Mods\\a.ini\\X\n"),
    ]);
    let files = loaded(&d).0;
    let set = linked(&files);
    assert!(matches!(statement_of(&set, "textureoverride\\mods\\a.ini\\a", 2)[0], Statement::Run { .. }));
    let b = statement_of(&set, "textureoverride\\mods\\b.ini\\b", 3);
    assert_eq!(b[0], Statement::Unrecognised);
    assert!(matches!(b[1], Statement::Run { .. }));
}

#[test]
fn a_global_is_namespaced_to_its_file() {
    let d = disk(&[
        ("d3dx.ini", MAIN),
        ("Mods\\a.ini", "[Constants]\nglobal $x = 0\n[Present]\n$x = 1\n"),
        ("Mods\\b.ini", "[Present]\n$x = 1\n$\\Mods\\a.ini\\x = 2\n"),
    ]);
    let files = loaded(&d).0;
    let set = linked(&files);
    assert!(matches!(statement_of(&set, "present", 2)[0], Statement::Assign { .. }));
    let b = statement_of(&set, "present", 3);
    assert_eq!(b[0], Statement::Unrecognised);
    assert!(matches!(b[1], Statement::Assign { .. }));
}

#[test]
fn a_global_section_is_one_list_so_an_if_closes_in_the_next_file() {
    let d = disk(&[("d3dx.ini", MAIN), ("Mods\\a.ini", "[Present]\nif 1\n"), ("Mods\\b.ini", "[Present]\nendif\n")]);
    let files = loaded(&d).0;
    let set = linked(&files);
    let present = set.entries().iter().position(|e| e.key == b"present").expect("present") as u32;
    let list = set.list(present);
    assert!(list.balanced);
    assert_eq!(list.lines[1].statement, Statement::EndIf);
}

#[test]
fn two_files_with_one_namespace_keep_the_first_files_sections() {
    let d = disk(&[
        ("d3dx.ini", MAIN),
        ("Mods\\a.ini", "namespace = Same\n[TextureOverrideX]\nhash = 1\n"),
        ("Mods\\b.ini", "namespace = Same\n[TextureOverrideX]\nhash = 2\n"),
    ]);
    let files = loaded(&d).0;
    let set = linked(&files);
    let Some(Linked::Duplicate(entry)) = set.fate(3, 0) else { panic!("{:?}", set.fate(3, 0)) };
    assert_eq!(set.entries()[entry as usize].parts, vec![(2, 0)]);
}

#[test]
fn a_second_declaration_of_a_global_is_refused() {
    let d = disk(&[
        ("d3dx.ini", MAIN),
        ("Mods\\a.ini", "namespace = Same\n[Constants]\nglobal $x\n"),
        ("Mods\\b.ini", "namespace = Same\n[Constants]\nglobal $x = 1\n"),
    ]);
    let files = loaded(&d).0;
    let set = linked(&files);
    assert_eq!(set.redeclared(), &[(3, 2)]);
}

#[test]
fn a_preset_is_found_with_or_without_its_prefix() {
    let d = disk(&[("d3dx.ini", MAIN), ("Mods\\a.ini", "[PresetWet]\n$x = 1\n[Present]\npreset = Wet\npreset = PresetWet\npreset = Dry\n")]);
    let files = loaded(&d).0;
    let set = linked(&files);
    let found = statement_of(&set, "present", 2);
    assert!(matches!(found[0], Statement::Preset { .. }));
    assert!(matches!(found[1], Statement::Preset { .. }));
    assert_eq!(found[2], Statement::Unrecognised);
}

#[test]
fn a_file_read_beside_a_registry_names_what_the_loader_registered_and_nothing_else() {
    let core = [Loaded { path: String::from(r"Core\WWMI\core.ini"), bytes: b"namespace = WWMIv1\n[Constants]\nglobal $active = 0\n[CommandListUpdate]\n".to_vec(), origin: Origin::Included }];
    let registry = Registry::of(&linked(&core));
    let own = [Loaded { path: String::from(r"Mods\A\mod.ini"), bytes: b"[Constants]\nglobal $mine = 0\n".to_vec(), origin: Origin::Included }];
    let set = linked(&own);
    let beside = Beside { own: set.resolver(0), registries: &[&registry] };
    assert_eq!(beside.variable(br"$\WWMIv1\active"), Variable::Free);
    assert_eq!(set.resolver(0).variable(br"$\WWMIv1\active"), Variable::Missing);
    assert_eq!(beside.variable(br"$\modmanageragl\group_9\active_slot"), Variable::Missing);
    assert_eq!(beside.variable(b"$mine"), Variable::Free);
    assert!(beside.section(Referent::CommandList, br"CommandList\WWMIv1\Update"));
    assert!(!beside.section(Referent::CommandList, br"CommandList\ModManagerAGL\Update"));
    assert_eq!([registry.declares(r"$\WWMIv1\Active"), registry.declares(r"$\wwmiv1\other")], [true, false]);
}

#[test]
fn a_file_reaches_the_files_holding_the_sections_and_globals_its_statements_name_where_the_loader_finds_them() {
    let file = |path: &str, text: &str| Loaded { path: path.to_string(), bytes: text.as_bytes().to_vec(), origin: Origin::Included };
    let files = [
        file(r"Mods\A\mod.ini", "namespace = Mine\n[TextureOverrideA]\nhash = aa\nif $x\n    run = CommandListDraw\nendif\nps-t0 = ResourceBody\nrun = CommandList\\Mine\\Extra\nrun = CommandListOwn\n[CommandListOwn]\n"),
        file(r"Mods\A\Main\draw.ini", "namespace = Mine\n[CommandListDraw]\n"),
        file(r"Mods\A\Main\again.ini", "namespace = Mine\n[CommandListDraw]\n"),
        file(r"Mods\A\Other\body.ini", "namespace = Other\n[ResourceBody]\n"),
        file(r"Mods\A\Main\body.ini", "namespace = Mine\n[ResourceBody]\n"),
        file(r"Mods\A\Main\consts.ini", "namespace = Mine\n[Constants]\nglobal $x = 0\n"),
        file(r"Mods\A\Main\extra.ini", "namespace = Mine\n[CommandListExtra]\n"),
    ];
    let reached = linked(&files).reaches(0);
    assert_eq!(reached.sections.into_iter().collect::<Vec<_>>(), [0, 1, 4, 6]);
    assert_eq!(reached.globals.into_iter().collect::<Vec<_>>(), [5]);
}

#[test]
fn a_document_names_by_a_path_each_filename_include_and_user_config_of_any_section_unquoted() {
    let text = "[ResourceA]\nfilename = \"Meshes/a b.buf\" \ntype = Buffer\n[Include]\ninclude = more.ini\ninclude_recursive = Parts\nexclude_recursive = Old\nuser_config = d3dx_user.ini\n[ResourceB]\nfilename = ../Textures/b.dds\n";
    let document = xxmi_syntax::Document::parse(text.as_bytes(), Origin::Included);

    let named = xxmi_syntax::link::paths(&document);

    let expected = [("filename", "Meshes/a b.buf"), ("include", "more.ini"), ("include_recursive", "Parts"), ("user_config", "d3dx_user.ini"), ("filename", "../Textures/b.dds")];
    assert_eq!(named, expected.map(|(key, path)| (key, path.to_string())));
}

#[test]
fn a_document_names_the_file_of_each_stage_its_custom_shaders_set_and_none_it_turns_off() {
    let text = "[CustomShaderA]
vs = \"../Shaders/a.hlsl\"
ps = null
cs = b.hlsl
ps-t0 = ResourceA
[ResourceA]
filename = a.dds
";
    let document = xxmi_syntax::Document::parse(text.as_bytes(), Origin::Included);

    assert_eq!(xxmi_syntax::link::shaders(&document), ["../Shaders/a.hlsl", "b.hlsl"]);
}

#[test]
fn an_ini_that_includes_itself_by_a_path_that_grows_ends_where_windows_opens_none_longer() {
    let read = paths(&disk(&[("d3dx.ini", "[Include]\ninclude = Mods\\a.ini\n"), ("Mods\\a.ini", "[IncludeX]\ninclude = .\\a.ini\n")]));
    let longest = read.iter().map(String::len).max().unwrap_or_default();
    assert!(read.len() > 100 && longest < 260, "{} files, the longest path {longest}", read.len());
    let far = format!("Mods\\{}\\a.ini", "角".repeat(90));
    assert!(paths(&disk(&[("d3dx.ini", "[Include]\ninclude_recursive = Mods\n"), (&far, "[ResourceA]\n")])).contains(&far), "a path is as long as Windows counts it");
}

#[test]
fn a_name_declared_in_the_file_s_namespace_and_bare_is_the_namespace_s() {
    let d = disk(&[
        ("d3dx.ini", "[Include]\ninclude_recursive = Mods\n[CommandListX]\n[Constants]\nglobal $x = 0\n"),
        ("Mods\\a.ini", "namespace = a\n[CommandListX]\n[Constants]\nglobal $x = 0\n[Present]\nrun = CommandListX\n$x = 1\n"),
    ]);
    let files = loaded(&d).0;
    let reached = linked(&files).reaches(2);
    assert_eq!((reached.sections, reached.globals), ([2].into(), [2].into()));
}

#[test]
fn locations_keep_the_stage_and_span_beside_the_unquoted_path() {
    let doc = xxmi_syntax::Document::parse(b"[CustomShaderX]\nps = \"a.hlsl\"\nvs = NULL\n[ResourceA]\nfilename = a.dds", Origin::Included);
    let at = link::locations(&doc).collect::<Vec<_>>();
    assert_eq!(at.len(), 2);
    assert_eq!(link::paths(&doc), [("filename", at[0].path.clone())]);
    assert_eq!(link::shaders(&doc), [at[1].path.clone()]);
    assert_eq!((at[1].section, at[1].key, at[1].path.as_str()), (0, "ps", "a.hlsl"));
    assert_eq!(doc.text(at[1].value), b"\"a.hlsl\"");
}
