// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeMap, BTreeSet};

use xxmi_world::{Asking, Silent};
use xxmi_facts::Seen;
use xxmi_eval::load_set::Worked;
use xxmi_kinds::Kind;
use xxmi_ini::{draws_of, read_together_beside, read_together_named};
use xxmi_logic::{Compare, Condition};
use xxmi_blend::Fade;
use xxmi_frameworks::WWMI;
use xxmi_syntax::link::Registry;

const MANAGED: &str = "[Constants]\nglobal persist $top = 0\n\n[TextureOverrideComponent0]\nif $top == 0\n    drawindexed = 10, 0, 0\nendif\nif $managed_slot_id == $\\modmanageragl\\group_9\\active_slot\n    drawindexed = 20, 10, 0\nendif\n";

#[test]
fn a_draw_behind_a_name_nothing_registers_is_drawn_as_the_loader_draws_it() {
    let together = read_together_beside(&WWMI, &[&Registry::default()], &[("Mods\\A\\mod.ini", MANAGED)], &[], &Seen::default(), &Default::default());
    let calls = &together.draws[0].calls;
    assert!(!calls[0].condition.is_always());
    assert!(calls[1].condition.is_always());
}

#[test]
fn a_name_the_mod_itself_declares_still_conditions_its_draw() {
    let together = read_together_beside(&WWMI, &[&Registry::default()], &[("Mods\\A\\mod.ini", MANAGED)], &[], &Seen::default(), &Default::default());
    assert_eq!(together.draws[0].calls[0].condition, Condition::term("top", Compare::Eq, 0));
}

const MENU: &str = "namespace = ui\n[Constants]\nglobal persist $value_22 = 1\n\n[KeyClick]\nkey = VK_LBUTTON\nrun = CommandListClicked\n\n[CommandListClicked]\nif cursor_x > 10\n    $value_22 = 1 - $value_22\nendif\n\n[Present]\n$\\part\\key_22 = $value_22\n";

const PART: &str = "namespace = part\n[Constants]\nglobal $key_22 = 0\n\n[TextureOverrideComponent0]\nhash = c4df4691\nmatch_first_index = 0\nmatch_index_count = 12\nif $key_22 == 1\n    drawindexed = 12, 0, 0\nendif\n";

#[test]
fn variables_other_inis_of_the_mod_copy_a_menu_choice_into_are_each_that_choice() {
    let menu = MENU.replace("[Present]\n", "[Present]\n$\\other\\key_22 = $value_22\n");
    let other = PART.replace("namespace = part", "namespace = other");
    let together = read_together_beside(&WWMI, &[&Registry::default()], &[("Mods\\A\\Part\\mod.ini", PART), ("Mods\\A\\Other\\mod.ini", &other)], &[("Mods\\A\\UI\\ui.ini", &menu)], &Seen::default(), &Default::default());
    assert_eq!(together.draws.len(), 2);
    for drawn in together.draws.iter().map(|draws| &draws.calls[0].condition) {
        let at = |value: i32| drawn.holds(&BTreeMap::from([(String::from(r"\ui\value_22"), value)]));
        assert!(at(1) && !at(0) && drawn.variables().iter().all(|v| *v == r"\ui\value_22"), "{drawn:?}");
    }
    let copy = together.variables.iter().find(|v| v.name == "\\part\\key_22").expect("the copy");
    assert_eq!((copy.values.as_slice(), copy.default), ([0.0, 1.0].as_slice(), 1.0));
}

const MAIN: &str = r"
namespace = tenshi
[Constants]
global $tenshi = 0
global $tenshicheck = 0

[Present]
post $tenshicheck = 0
if $tenshi != $tenshicheck
    $tenshi = $tenshicheck
endif

[TextureOverrideTenshi]
hash = f24df8d9
$tenshicheck = 1
";

const HAIR: &str = r"
[TextureOverrideComponent0]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 3
if $\tenshi\tenshi == 1
    drawindexed = 3, 0, 0
endif
";

#[test]
fn a_value_another_ini_of_the_mod_computes_is_read_as_what_it_computes() {
    let read = draws_of(&WWMI, &[MAIN, HAIR]);
    let drawn = &read[1].calls[0].condition;
    let at = |check: i32| drawn.holds(&BTreeMap::from([(String::from(r"\tenshi\tenshicheck"), check)]));
    assert!(at(1) && !at(0));
    assert!(!drawn.variables().iter().any(|v| v.eq_ignore_ascii_case(r"\tenshi\tenshi")));
}

#[test]
fn a_framework_flag_another_ini_sets_at_its_constants_and_present_is_read_unknown_by_a_draw_that_runs_its_list() {
    let fox = "namespace = fox\n[Constants]\nglobal $mod_enabled = 0\nglobal $object_detected = 0\n[Present]\nif $object_detected\n    $mod_enabled = 1\nendif\npost $object_detected = 0\n[TextureOverrideFox]\nhash = bbbbbbbb\n$object_detected = 1\n[CommandListSave]\n$saved = 1\n";
    let face = |run: &str| format!("namespace = face\n[Constants]\nglobal persist $face_enabled = 1\n[KeyFace]\nkey = VK_F1\ntype = cycle\n$face_enabled = 0,1\n[TextureOverrideComponent0]\nhash = aaaaaaaa\nmatch_first_index = 0\nmatch_index_count = 3\n{run}if $face_enabled && $\\fox\\mod_enabled\n    drawindexed = 3, 0, 0\nendif\n");
    for run in ["", "run = CommandList\\fox\\Save\n"] {
        let read = draws_of(&WWMI, &[&face(run), fox]);
        let drawn = &read[0].calls[0].condition;
        let at = |on: i32| drawn.holds(&BTreeMap::from([(String::from(r"\face\face_enabled"), on)]));
        assert!(at(1) && !at(0), "{run:?}: {drawn:?}");
    }
}

fn reader(name: &str, value: i32) -> String {
    format!("[TextureOverrideComponent0]\nhash = aaaaaaaa\nmatch_first_index = 0\nmatch_index_count = 3\nif ${name} == {value}\n    drawindexed = 3, 0, 0\nendif\n")
}

#[test]
fn a_value_two_inis_compute_differently_is_read_the_same_whichever_is_read_first() {
    let first = "namespace = n\n[Constants]\nglobal persist $sw = 0\nglobal $x = 0\n[KeySw]\nkey = VK_F1\ntype = cycle\n$sw = 0,1\n[Present]\n$x = $sw\n";
    let second = "[Present]\n$\\n\\x = 1\n";
    let one = draws_of(&WWMI, &[first, second, &reader(r"\n\x", 1)]);
    let other = draws_of(&WWMI, &[second, first, &reader(r"\n\x", 1)]);
    assert_eq!(one[2].calls[0].condition, other[2].calls[0].condition);
}

fn state(of: &[(&str, i32)]) -> BTreeMap<String, i32> {
    of.iter().map(|&(name, value)| (name.to_string(), value)).collect()
}

const SWITCHED: &str = "namespace = a\n[KeySw]\nkey = VK_F1\ntype = cycle\n$sw = 0,1\n[Constants]\nglobal persist $sw = 0\n";

#[test]
fn a_value_a_post_line_clears_is_read_as_the_overrides_left_it() {
    let body = format!("{SWITCHED}global $on = 0\n[TextureOverrideBody]\nhash = bbbbbbbb\nmatch_first_index = 0\nmatch_index_count = 3\nif $sw == 1\n    $on = 1\nendif\ndrawindexed = 3, 0, 0\n[Present]\npost $on = 0\n");
    let read = draws_of(&WWMI, &[&body, &reader(r"\a\on", 0)]);
    let drawn = &read[1].calls[0].condition;
    assert!(drawn.holds(&state(&[(r"\a\sw", 0)])) && !drawn.holds(&state(&[(r"\a\sw", 1)])));
}

#[test]
fn a_value_that_cycles_is_read_as_the_reader_s_own_where_its_frames_differ() {
    let cycles = "namespace = a\n[Constants]\nglobal $t = 0\n[Present]\n$t = 1 - $t\n";
    let read = draws_of(&WWMI, &[cycles, &reader(r"\a\t", 1)]);
    let drawn = &read[1].calls[0].condition;
    assert!(drawn.holds(&state(&[(r"\a\t", 1)])) && !drawn.holds(&state(&[(r"\a\t", 0)])));

    let body = format!("{SWITCHED}global $t = 0\n[Present]\nif $sw == 1\n    $t = 1 - $t\nendif\n");
    let read = draws_of(&WWMI, &[&body, &reader(r"\a\t", 0)]);
    let drawn = &read[1].calls[0].condition;
    let at = |sw: i32, t: i32| drawn.holds(&state(&[(r"\a\sw", sw), (r"\a\t", t)]));
    assert!(at(0, 0) && at(0, 1) && at(1, 0) && !at(1, 1));
}

#[test]
fn of_one_section_two_inis_of_a_namespace_declare_the_one_the_loader_walks_to_first_holds_it() {
    let part = "[TextureOverrideComponent4]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandListDraw\n[CommandListDraw]\ndrawindexed = 6, 130, 0\n";
    let lists = "[CommandListDraw]\ndrawindexed = 30, 100, 0\n";
    let read = |namespace: &str, own: &str, beside: &str| {
        let (part, lists) = (format!("{namespace}\n{part}"), format!("{namespace}\n{lists}"));
        let together = read_together_beside(&WWMI, &[&Registry::default()], &[(own, &part)], &[(beside, &lists)], &Seen::default(), &Default::default());
        together.draws[0].calls.iter().map(|c| (c.first_index, c.count)).collect::<Vec<_>>()
    };
    assert_eq!(read("namespace = X", r"Mods\M\B\mod.ini", r"Mods\M\A\Resources.ini"), [(100, 30)]);
    assert_eq!(read("namespace = X", r"Mods\M\a.ini", r"Mods\M\A\Resources.ini"), [(130, 6)]);
    assert_eq!(read("namespace =", r"Mods\M\B\mod.ini", r"Mods\M\A\Resources.ini"), [(100, 30)]);
}

const SINGLE_LAYER: &str = r"namespace = Mod10SingleLayer
[Constants]
global persist $enabled = 1
global $collected = 0
global $draw_count = 0
global $draw_start = 0
global $draw_base = 0
global $part_id = 0
global $opacity = 1
global $backup_x174 = 0
[KeyToggle]
key = ctrl alt B
type = cycle
$enabled = 0, 1
[Present]
post $collected = 0
[TextureOverrideCameraGBuffer]
match_type = Texture2D
match_format = DXGI_FORMAT_R10G10B10A2_UNORM
match_bind_flags = +render_target
filter_index = 175007
[CommandListDraw]
if $enabled == 1
    checktextureoverride = o1
    if o1 == 175007 && $opacity > 0
        if $collected == 0
            run = CommandListInitialize
        endif
        $backup_x174 = x174
        x174 = $opacity
        run = CustomShaderCollect
        x174 = $backup_x174
    else
        drawindexed = $draw_count, $draw_start, $draw_base
    endif
else
    drawindexed = $draw_count, $draw_start, $draw_base
endif
[CommandListInitialize]
$collected = 1
[CustomShaderCollect]
blend = disable
depth_enable = true
o0 = ResourceLayer0
drawindexed = $draw_count, $draw_start, $draw_base
[ResourceLayer0]
";

const SHEER_DRESS: &str = r"[Constants]
global persist $alpha = 0
[KeyAlpha]
key = 9
type = cycle
$alpha = 0, 1, 2, 3, 4, 5
[TextureOverrideComponent3]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 300
handling = skip
if $alpha == 0
    drawindexed = 30, 120, 0
else
    $\Mod10SingleLayer\draw_count = 30
    $\Mod10SingleLayer\draw_start = 120
    $\Mod10SingleLayer\draw_base = 0
    $\Mod10SingleLayer\opacity = 0.50
    if $alpha == 1
        $\Mod10SingleLayer\opacity = 0.80
    else if $alpha == 2
        $\Mod10SingleLayer\opacity = 0.40
    else if $alpha == 3
        $\Mod10SingleLayer\opacity = 0
    else if $alpha == 4
        $\Mod10SingleLayer\opacity = $alpha
    endif
    run = CommandList\Mod10SingleLayer\Draw
    drawindexed = 30, 120, 0
endif
";

#[test]
fn a_range_handed_to_a_list_that_composites_is_drawn_sheer_at_each_opacity_handed_with_it() {
    let together = read_together_beside(&WWMI, &[&Registry::default()], &[(r"Mods\M\norm\mod.ini", SHEER_DRESS)], &[(r"Mods\M\single_layer_depth.ini", SINGLE_LAYER)], &Seen::default(), &Default::default());
    let calls = &together.draws[0].calls;
    let at = |alpha: i32| -> Vec<Option<Fade>> {
        calls.iter().filter(|c| (c.first_index, c.count) == (120, 30) && c.condition.holds(&state(&[("alpha", alpha)]))).map(|c| c.fade).collect()
    };
    let all: Vec<Vec<Option<Fade>>> = (0..6).map(at).collect();
    let sheer = |opacity: f32| Some(Fade::Sheer(opacity));
    assert_eq!(all, [vec![None], vec![None, sheer(0.8)], vec![None, sheer(0.4)], vec![None], vec![None], vec![None, sheer(0.5)]], "{calls:?}");
}


#[test]
fn a_draw_another_ini_s_list_makes_wears_what_the_component_bound_before_running_it() {
    let part = "[TextureOverrideComponent3]\nhash = aaaaaaaa\nmatch_first_index = 0\nmatch_index_count = 300\nhandling = skip\nps-t0 = ResourceDress\nrun = CommandList\\Other\\Draw\n[ResourceDress]\nfilename = dress.dds\n";
    let lists = "namespace = Other\n[CommandListDraw]\ndrawindexed = 30, 120, 0\n";
    let together = read_together_beside(&WWMI, &[&Registry::default()], &[(r"Mods\M\a\mod.ini", part)], &[(r"Mods\M\lists.ini", lists)], &Seen::default(), &Default::default());
    let call = &together.draws[0].calls[0];
    let worn: Vec<&(u32, Option<String>)> = call.bound.iter().flatten().flat_map(|way| &way.registers).collect();
    assert_eq!(worn, [&(0, Some(String::from("resourcedress")))], "{call:?}");
}

#[test]
fn a_file_another_ini_names_is_found_from_that_inis_folder() {
    let part = "[TextureOverrideComponent3]\nhash = aaaaaaaa\nmatch_first_index = 0\nmatch_index_count = 300\nhandling = skip\nrun = CommandList\\Other\\Draw\n";
    let lists = "namespace = Other\n[CommandListDraw]\nps-t0 = ResourceSheet\ndrawindexed = 30, 120, 0\n[ResourceSheet]\nfilename = ../Sheets/sheet.dds\n";
    let together = read_together_beside(&WWMI, &[&Registry::default()], &[(r"Mods\M\Mesh\mod.ini", part)], &[(r"Mods\M\Lib\lists.ini", lists)], &Seen::default(), &Default::default());
    let files: Vec<&str> = together.draws[0].textures.iter().map(|t| t.file.as_str()).collect();
    assert_eq!(files, ["../Sheets/sheet.dds"]);
    let together = read_together_beside(&WWMI, &[&Registry::default()], &[(r"Mods\M\mod.ini", part)], &[(r"Mods\M\Lib\lists.ini", lists)], &Seen::default(), &Default::default());
    let files: Vec<&str> = together.draws[0].textures.iter().map(|t| t.file.as_str()).collect();
    assert_eq!(files, ["Sheets/sheet.dds"]);
}

#[test]
fn a_shader_filter_another_ini_s_list_tests_takes_the_way_its_part_wears_most_sheets_under() {
    let part = "[TextureOverrideComponent3]\nhash = aaaaaaaa\nmatch_first_index = 0\nmatch_index_count = 300\nhandling = skip\nrun = CommandList\\Other\\Draw\n";
    let lists = "namespace = Other\n[ShaderOverrideBackface]\nhash = 3df800c350681ec9\nfilter_index = 1000\n[CommandListDraw]\nif ps != 1000\n    ps-t3 = ResourceDiffuse\n    ps-t0 = ResourceNormal\nelse\n    ps-t0 = ResourceDiffuse\nendif\ndrawindexed = 30, 120, 0\n[ResourceDiffuse]\nfilename = diffuse.dds\n[ResourceNormal]\nfilename = normal.dds\n";
    let together = read_together_beside(&WWMI, &[&Registry::default()], &[(r"Mods\M\a\mod.ini", part)], &[(r"Mods\M\lists.ini", lists)], &Seen::default(), &Default::default());
    let call = &together.draws[0].calls[0];
    let worn: Vec<&(u32, Option<String>)> = call.bound.iter().flatten().flat_map(|way| &way.registers).collect();
    assert_eq!(worn, [&(0, Some(String::from(r"resource\other\normal"))), &(3, Some(String::from(r"resource\other\diffuse")))], "{call:?}");
}

#[test]
fn a_folder_read_beside_what_another_folder_s_read_worked_out_reads_as_it_reads_alone() {
    let lists = "namespace = lib\n[CommandListDraw]\ndrawindexed = 30, 0, 0\n";
    let panel = "namespace = panel\n[TextureOverrideComponent0]\nhash = bbbbbbbb\nmatch_first_index = 0\nmatch_index_count = 30\nhandling = skip\nrun = CommandList\\lib\\Draw\n";
    let first = [(r"Mods\M\first\mod.ini", "namespace = first\n[TextureOverrideFirst]\nhash = aaaaaaaa\nrun = CommandList\\lib\\Draw\n")];
    let read = |inis: &[(&str, &str)], beside: &[(&str, &str)], worked: &Worked| {
        let together = read_together_named(&WWMI, &[&Registry::default()], (inis, beside), (&Asking::new(&Silent), &Default::default()), &|_, _| None, worked, &Default::default());
        (together.draws, together.keys, together.variables)
    };
    let worked = Worked::keeping();
    read(&first, &[(r"Mods\M\k\lists.ini", lists), (r"Mods\M\k\panel.ini", panel)], &worked);
    let shifted = [(r"Mods\M\k\a.ini", "namespace = a\n"), (r"Mods\M\k\b.ini", "namespace = b\n"), (r"Mods\M\k\lists.ini", lists), (r"Mods\M\k\panel.ini", panel)];
    let alone = read(&shifted, &first, &Worked::default());
    assert!(!alone.0[3].calls.is_empty());
    assert_eq!(read(&shifted, &first, &worked), alone);
}

#[test]
fn a_variable_of_a_namespace_held_as_another_mod_s_is_the_host_s_whatever_an_ini_beside_does_with_it() {
    let lent = "namespace = Pack\n[Constants]\nglobal $sheet = 1\nglobal persist $colour = 0\n[KeyColour]\nkey = VK_F1\ntype = activate\nrun = CommandListColour\n[CommandListColour]\n$colour = 1 - $colour\n";
    let part = "[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 30\nhandling = skip\nif $\\pack\\sheet == 0\n    drawindexed = 30, 0, 0\nelse\n    drawindexed = 20, 0, 0\nendif\nif $\\pack\\colour\n    drawindexed = 10, 30, 0\nendif\n";
    let theirs = BTreeSet::from([String::from("pack")]);
    let together = read_together_named(&WWMI, &[&Registry::default()], (&[(r"Mods\M\Part\mod.ini", part)], &[(r"Mods\Lent\sheets.ini", lent)]), (&Asking::new(&Silent), &Default::default()), &|_, _| None, &Worked::default(), &theirs);
    let kind = |name: &str| together.variables.iter().find(|v| v.name == name).map(|v| v.kind);
    assert_eq!([kind(r"\pack\sheet"), kind(r"\pack\colour")], [Some(Kind::Host); 2], "{:?}", together.variables);
    let calls = &together.draws[0].calls;
    assert_eq!(calls.len(), 3, "{calls:?}");
    assert_eq!(calls[2].condition.variables(), [r"\pack\colour"], "{calls:?}");
}

const BODY_PARTS: &str = "namespace = Mine\n[Constants]\nglobal persist $skin = 0\n[KeySkin]\nkey = VK_F1\ntype = cycle\n$skin = 0,1\n[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandListBody\ndrawindexed = 30, 100, 0\n[TextureOverrideComponent5]\nhash = aa\nmatch_first_index = 200\nhandling = skip\nrun = CommandListDress\ndrawindexed = 30, 200, 0\n";
const BODY_LISTS: &str = "namespace = Mine\n[CommandListEnd]\nResource\\RabbitFX\\FXMap = null\nrun = Commandlist\\RabbitFX\\Run\n[CommandListBody]\nrun = CommandListEnd\nResource\\RabbitFX\\Diffuse = ref ResourceBody\nif $skin == 1\n    Resource\\RabbitFX\\Normalmap = ref ResourceBodyN\nendif\nrun = CommandList\\RabbitFX\\SetTextures\n[CommandListDress]\nrun = CommandListEnd\nResource\\RabbitFX\\Diffuse = ref ResourceDress\nrun = CommandList\\RabbitFX\\SetTextures\n[CommandListNever]\nResource\\RabbitFX\\Diffuse = ref ResourceNever\n";
const BODY_SHEETS: &str = "namespace = Mine\n[ResourceBody]\nfilename = Textures/Body.dds\n[ResourceBodyN]\nfilename = Textures/BodyN.dds\n[ResourceDress]\nfilename = Textures/Dress.dds\n[ResourceNever]\nfilename = Textures/Never.dds\n";

fn worn_by(read: &xxmi_answer::draws::Draws, resource: &str, role: &'static str, skin: i32) -> Vec<Vec<u32>> {
    let at = BTreeMap::from([(String::from("\\mine\\skin"), skin)]);
    let role = xxmi_answer::role::Role::new(role);
    read.statements.iter().filter(|s| s.resource == resource && s.role == Some(role) && s.binds && s.condition.holds(&at)).map(|s| s.components.clone()).collect()
}

#[test]
fn a_role_a_list_another_ini_declares_states_is_every_part_that_runs_the_list_wears_it_under_the_lists_branch() {
    let read = &draws_of(&WWMI, &[BODY_PARTS, BODY_LISTS, BODY_SHEETS])[0];
    assert_eq!(worn_by(read, "resource\\mine\\body", "diffuse", 0), [[3]], "{:?}", read.statements);
    assert_eq!(worn_by(read, "resource\\mine\\dress", "diffuse", 0), [[5]]);
    assert!(worn_by(read, "resource\\mine\\bodyn", "normalmap", 0).is_empty());
    assert_eq!(worn_by(read, "resource\\mine\\bodyn", "normalmap", 1), [[3]]);
    assert!(read.textures.iter().any(|t| t.file == "Textures/Body.dds" && t.components == [3]), "{:?}", read.textures);
    assert!(read.textures.iter().any(|t| t.file == "Textures/Dress.dds" && t.components == [5]));
    assert!(!read.statements.iter().any(|s| s.resource == "resource\\mine\\never" && (s.binds || !s.components.is_empty())), "{:?}", read.statements);
}

#[test]
fn a_role_a_list_states_in_a_namespace_of_its_own_is_the_parts_that_name_the_list_by_it() {
    let lists = BODY_LISTS.replace("namespace = Mine", "namespace = Theirs");
    let sheets = BODY_SHEETS.replace("namespace = Mine", "namespace = Theirs");
    let parts = BODY_PARTS.replace("run = CommandListBody", "run = CommandList\\Theirs\\Body").replace("run = CommandListDress", "run = CommandList\\Theirs\\Dress");
    let read = &draws_of(&WWMI, &[&parts, &lists, &sheets])[0];
    assert_eq!(worn_by(read, "resource\\theirs\\body", "diffuse", 0), [[3]], "{:?}", read.statements);
    assert_eq!(worn_by(read, "resource\\theirs\\dress", "diffuse", 0), [[5]]);
}

#[test]
fn a_register_a_list_another_ini_declares_binds_after_setting_a_role_ends_the_role_there() {
    let parts = "namespace = Mine\n[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandListHeel\ndrawindexed = 30, 100, 0\n";
    let lists = "namespace = Mine\n[CommandListHeel]\nResource\\RabbitFX\\Diffuse = ref ResourceBody\nrun = CommandList\\RabbitFX\\SetTextures\nps-t60 = ref ResourceHeel\n";
    let sheets = "namespace = Mine\n[ResourceBody]\nfilename = Body.dds\n[ResourceHeel]\nfilename = Heel.dds\n";
    let read = &draws_of(&WWMI, &[parts, lists, sheets])[0];
    assert!(worn_by(read, "resource\\mine\\body", "diffuse", 0).is_empty(), "{:?}", read.statements);
    let heel = read.calls[0].bound.iter().flatten().flat_map(|way| &way.roles).collect::<Vec<_>>();
    assert_eq!(heel, [&(xxmi_answer::role::Role::new("diffuse"), Some(String::from("resource\\mine\\heel")))]);
    let rebound = parts.replace("run = CommandListHeel\n", "run = CommandListHeel\nps-t60 = ref ResourceHeel\n");
    let lists = lists.replace("ps-t60 = ref ResourceHeel\n", "");
    let read = &draws_of(&WWMI, &[&rebound, &lists, sheets])[0];
    assert!(worn_by(read, "resource\\mine\\body", "diffuse", 0).is_empty(), "{:?}", read.statements);
}

#[test]
fn a_role_is_declared_only_in_the_ini_whose_parts_run_its_list() {
    let lists = BODY_LISTS.replace("ResourceBody\n", "ResourceTexture\n").replace("ResourceDress", "ResourceBody");
    let sheets = "namespace = Mine\n[ResourceTexture]\nfilename = Textures/Components-0-1-2-3-4-5 t=aabbccdd.dds\n";
    let read = draws_of(&WWMI, &[BODY_PARTS, &lists, sheets]);
    assert_eq!(read[0].textures.iter().filter(|t| t.file.contains("Components-0-1-2")).map(|t| t.components.clone()).collect::<Vec<_>>(), [[3]]);
    assert!(read[2].statements.is_empty() && read[2].textures.is_empty(), "{:?}", read[2]);
}

#[test]
fn a_role_a_namespaced_ini_states_in_its_own_list_is_declared_once() {
    let ini = format!("{BODY_PARTS}{}", BODY_LISTS.replace("namespace = Mine\n", "")) + BODY_SHEETS.replace("namespace = Mine\n", "").as_str();
    let read = &draws_of(&WWMI, &[&ini])[0];
    let diffuse = |resource: &str| read.statements.iter().filter(|s| s.resource == resource && s.role == Some(xxmi_answer::role::Role::new("diffuse"))).count();
    assert_eq!((diffuse("resource\\mine\\body"), diffuse("resourcebody")), (0, 1), "{:?}", read.statements);
}

#[test]
fn one_resource_a_mod_names_for_several_roles_is_each_role_on_the_parts_that_name_it() {
    let lists = r"namespace = Mine
[CommandListBody]
Resource\RabbitFX\Diffuse = ref ResourceBody
Resource\RabbitFX\Lightmap = ref ResourceBody
Resource\RabbitFX\Normalmap = ref ResourceBody
run = CommandList\RabbitFX\SetTextures
[CommandListDress]
Resource\RabbitFX\Normalmap = ref ResourceBody
run = CommandList\RabbitFX\SetTextures
";
    let read = &draws_of(&WWMI, &[BODY_PARTS, lists, BODY_SHEETS])[0];
    let worn = |role: &'static str| worn_by(read, r"resource\mine\body", role, 0);
    assert_eq!((worn("diffuse"), worn("lightmap"), worn("normalmap")), (vec![vec![3]], vec![vec![3]], vec![vec![3, 5]]), "{:?}", read.statements);
}

const WATER_CORE: &str = "namespace = Water\n[Constants]\nglobal $shape = 0\n";

const WATER_ROUTES: &str = r"namespace = Water
[CommandListRoute]
if $\Water\shape == 0
    drawindexed = 3, 0, 0
else if $\Water\shape == 1
    drawindexed = 6, 3, 0
endif
";

const WATER_BODY: &str = r"[Constants]
global persist $waist = 0
[KeyWaist]
key = VK_F1
type = cycle
$waist = 0,1
[TextureOverrideComponent3]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 9
drawindexed = 9, 0, 0
$\Water\shape = $waist
run = CommandList\Water\Route
";

#[test]
fn a_switch_an_override_copies_into_another_ini_s_variable_before_running_its_list_decides_that_list() {
    let together = read_together_beside(&WWMI, &[&Registry::default()], &[(r"Mods\M\mod.ini", WATER_BODY)], &[(r"Mods\M\Water\core.ini", WATER_CORE), (r"Mods\M\Water\routes.ini", WATER_ROUTES)], &Seen::default(), &Default::default());
    let calls = &together.draws[0].calls;
    let drawn = |first: u32, waist: i32| calls.iter().any(|c| c.first_index == first && c.count != 9 && c.condition.holds(&state(&[("waist", waist)])));
    assert!(drawn(0, 0) && !drawn(0, 1) && drawn(3, 1) && !drawn(3, 0), "{calls:?}");
    assert!(!calls.iter().any(|c| c.condition.variables().iter().any(|v| v.eq_ignore_ascii_case(r"\water\shape"))), "{calls:?}");
}

#[test]
fn two_overrides_copying_different_switches_into_one_list_s_variable_each_draw_that_list_under_their_own() {
    let body = format!("{WATER_BODY}[KeyWet]\nkey = VK_F2\ntype = cycle\n$wet = 0,1\n[TextureOverrideComponent4]\nhash = aaaaaaaa\nmatch_first_index = 9\nmatch_index_count = 9\ndrawindexed = 9, 9, 0\n$\\Water\\shape = $wet\nrun = CommandList\\Water\\Route\n").replace("global persist $waist = 0\n", "global persist $waist = 0\nglobal persist $wet = 0\n");
    let together = read_together_beside(&WWMI, &[&Registry::default()], &[(r"Mods\M\mod.ini", &body)], &[(r"Mods\M\Water\core.ini", WATER_CORE), (r"Mods\M\Water\routes.ini", WATER_ROUTES)], &Seen::default(), &Default::default());
    let calls = &together.draws[0].calls;
    let drawn = |component: u32, (waist, wet): (i32, i32)| calls.iter().any(|c| c.component == component && (c.first_index, c.count) == (0, 3) && c.condition.holds(&state(&[("waist", waist), ("wet", wet)])));
    assert!(drawn(3, (0, 1)) && !drawn(3, (1, 0)), "{calls:?}");
    assert!(drawn(4, (1, 0)) && !drawn(4, (0, 1)), "{calls:?}");
}

const FACE_PART: &str = "namespace = Face\n[ResourceFaceIndex]\ntype = Buffer\nformat = DXGI_FORMAT_R16_UINT\nfilename = Meshes/Face_Index.buf\n[TextureOverrideComponent2]\nhash = aa\nmatch_first_index = 51186\nmatch_index_count = 30\nhandling = skip\nib = ResourceFaceIndex\nif $\\head\\enabled\n    run = CommandList\\Drawn\\DrawFace\nelse\n    drawindexed = 30, 0, 0\nendif\n";
const FACE_LIST: &str = "namespace = Drawn\n[CommandListDrawFace]\nrun = CommandListBegin\ndrawindexed = 36, 0, 0\nib = ref ResourceSavedIb\n[CommandListBegin]\nResourceSavedIb = ref ib\nrun = CommandList\\Head\\BindHeadStreams\n[ResourceSavedIb]\n";
const HEAD_LENT: &str = "namespace = Head\n[Constants]\nglobal persist $enabled = 1\n[KeyHead]\nkey = VK_F2\ntype = cycle\n$enabled = 0,1\n[CommandListBindHeadStreams]\nib = ResourceHeadIndex\n[ResourceHeadIndex]\ntype = Buffer\nformat = DXGI_FORMAT_R32_UINT\nfilename = Meshes/Head_Index.buf\n";

fn face(part: &str, list: &str) -> Vec<xxmi_answer::call::DrawCall> {
    let theirs = BTreeSet::from([String::from("head")]);
    let mut together = read_together_named(&WWMI, &[&Registry::default()], (&[(r"Mods\M\Face\face.ini", part), (r"Mods\M\Face\list.ini", list)], &[(r"Mods\Lent\head.ini", HEAD_LENT)]), (&Asking::new(&Silent), &Default::default()), &|_, _| None, &Worked::default(), &theirs);
    together.draws.swap_remove(0).calls
}

const LENT_FILE: &str = "../../Lent/Meshes/Head_Index.buf";

#[test]
fn a_draw_a_lent_ini_s_list_binds_the_buffers_of_draws_from_them() {
    let calls = face(FACE_PART, FACE_LIST);
    let index = |count: u32| calls.iter().find(|c| c.count == count).and_then(|c| c.source.index.as_ref()).map(|b| b.file.clone());
    assert_eq!([index(36), index(30)], [Some(LENT_FILE), Some("Meshes/Face_Index.buf")].map(|file| file.map(String::from)), "{calls:#?}");
}

#[test]
fn a_draw_keeps_its_own_buffers_under_the_ways_that_bind_none_of_a_lent_ini_s() {
    let list = FACE_LIST.replacen("namespace = Drawn\n", "namespace = Drawn\n[Constants]\nglobal persist $hood = 0\n[KeyHood]\nkey = VK_F3\ntype = cycle\n$hood = 0,1\n", 1).replace("run = CommandList\\Head\\BindHeadStreams\n", "if $hood == 0\n    run = CommandList\\Head\\BindHeadStreams\nendif\n");
    let at = |hood: i32| BTreeMap::from([(String::from(r"\head\enabled"), 1), (String::from(r"\drawn\hood"), hood)]);
    for (part, own) in [(FACE_PART.replace("ib = ResourceFaceIndex\n", ""), None), (FACE_PART.to_string(), Some("Meshes/Face_Index.buf"))] {
        let calls = face(&part, &list);
        let mut drawn: Vec<_> = calls.iter().filter(|c| c.count == 36).map(|c| (c.source.index.as_ref().map(|b| b.file.as_str()), c.condition.holds(&at(0)), c.condition.holds(&at(1)))).collect();
        let mut expected = vec![(own, false, true), (Some(LENT_FILE), true, false)];
        drawn.sort();
        expected.sort();
        assert_eq!(drawn, expected, "{calls:#?}");
    }
}

#[test]
fn a_draw_made_in_two_branches_draws_a_lent_ini_s_buffers_only_in_the_branch_that_binds_them() {
    let part = FACE_PART.replace("ib = ResourceFaceIndex\n", "").replace("drawindexed = 30, 0, 0", "drawindexed = 36, 0, 0");
    let calls = face(&part, FACE_LIST);
    let at = |enabled: i32| BTreeMap::from([(String::from(r"\head\enabled"), enabled)]);
    let mut drawn: Vec<_> = calls.iter().filter(|c| c.count == 36).map(|c| (c.source.index.as_ref().map(|b| b.file.as_str()), c.condition.holds(&at(0)), c.condition.holds(&at(1)))).collect();
    drawn.sort();
    assert_eq!(drawn, [(None, true, false), (Some(LENT_FILE), false, true)], "{calls:#?}");
}

#[test]
fn layouts_a_part_draws_alike_under_are_one_though_a_variable_tells_them_apart() {
    let part = "[ShaderOverrideOne]\nhash = 1111111111111111\nfilter_index = 1000\n[ShaderOverrideTwo]\nhash = 2222222222222222\nfilter_index = 1001\n[TextureOverrideComponent3]\nhash = aaaaaaaa\nmatch_first_index = 0\nmatch_index_count = 300\nhandling = skip\nif ps == 1000 || ps == 1001\n    ps-t3 = ResourceDiffuse\n    ps-t0 = ResourceNormal\nelse\n    ps-t0 = ResourceDiffuse\nendif\nif ps == 1001\n    $seen = 1\nendif\ndrawindexed = 30, 120, 0\n[Constants]\nglobal $seen = 0\n[ResourceDiffuse]\nfilename = diffuse.dds\n[ResourceNormal]\nfilename = normal.dds\n";
    let together = read_together_beside(&WWMI, &[&Registry::default()], &[(r"Mods\M\mod.ini", part)], &[], &Seen::default(), &Default::default());
    let call = &together.draws[0].calls[0];
    let worn: Vec<&(u32, Option<String>)> = call.bound.iter().flatten().flat_map(|way| &way.registers).collect();
    assert_eq!(worn, [&(0, Some(String::from("resourcenormal"))), &(3, Some(String::from("resourcediffuse")))], "{call:?}");
}

#[test]
fn a_texture_an_ini_read_beside_tags_and_tests_is_one_the_inis_read_together_do() {
    let lent = "namespace = lent\n[TextureOverrideF]\nhash = 9f722603\nfilter_index = 4.5\n[CommandListPut]\nif ps-t6 == 4.5\nps-t6 = ResourceA\nendif\n[ResourceA]\nfilename = a.dds\n";
    let own = "[TextureOverrideComponent0]\nhash = aaaaaaaa\nmatch_first_index = 0\nmatch_index_count = 3\nrun = CommandList\\lent\\Put\ndrawindexed = 3, 0, 0\n";
    let read = |beside: &[(&str, &str)]| read_together_beside(&WWMI, &[&Registry::default()], &[(r"Mods\A\mod.ini", own)], beside, &Seen::default(), &Default::default()).tagged;
    assert_eq!((read(&[(r"Mods\B\lent.ini", lent)]), read(&[])), ([(0x9f72_2603, 6)].into(), Default::default()));
}
