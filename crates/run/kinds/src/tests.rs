// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_eval::fixture::LOADER;
use xxmi_eval::Program;

use super::{kinds, Drive, Kind, Variable};

pub(super) fn of(sources: &[&str]) -> Vec<Variable> {
    let programs: Vec<Program> = sources.iter().map(|s| Program::read(s)).collect();
    kinds(&LOADER, &programs.iter().collect::<Vec<_>>())
}

pub(super) fn named<'a>(found: &'a [Variable], name: &str) -> &'a Variable {
    found.iter().find(|v| v.name == name).unwrap_or_else(|| panic!("no {name} in {found:#?}"))
}

const EXPORTER: &str = r"
[Constants]
global persist $swapvar_hair = 0
global $object_detected = 0
global $mod_enabled = 0
global $mod_id = -1000
global $draw_component_0 = 1
global $draw_component_1 = 1

[KeySwapHair]
condition = $object_detected
key = VK_NUMPAD1
type = cycle
$swapvar_hair = 0,1

[Present]
if $object_detected
    if $mod_enabled
        post $object_detected = 0
        run = CommandListToggles
    else
        if $mod_id == -1000
            run = CommandListRegisterMod
        endif
    endif
endif

[CommandListRegisterMod]
$mod_id = $\Loader\mod_id
if $mod_id >= 0
    $mod_enabled = 1
endif

[CommandListToggles]
$draw_component_1 = ($swapvar_hair == 0)

[TextureOverrideComponent1]
hash = aaaaaaaa
$object_detected = 1
if $mod_enabled
    if $draw_component_0
        drawindexed = 10, 0, 0
    endif
    if $draw_component_1
        drawindexed = 100, 10, 0
    endif
endif
";
#[test]
fn a_key_list_makes_a_key_with_the_values_it_steps_through() {
    let found = of(&[EXPORTER]);
    let hair = named(&found, "swapvar_hair");
    assert_eq!(hair.kind, Kind::Key);
    assert_eq!(hair.values, [0.0, 1.0]);
    assert!(hair.visible);
    assert!(hair.persist);
}

#[test]
fn a_key_holds_its_list_alone_where_only_keys_and_constants_write_it_numbers_in_it() {
    let closed = |ini: &str| named(&of(&[ini]), "swapvar_hair").closed;
    let pressed = |write: &str| EXPORTER.replace("[Present]", &format!("[KeyReset]\nkey = VK_F2\nrun = CommandListReset\n\n[CommandListReset]\n{write}\n\n[Present]"));
    assert!(closed(EXPORTER));
    assert!(closed(&pressed("$swapvar_hair = 0")));
    assert!(!closed(&pressed("$swapvar_hair = 2")));
    assert!(!closed(&pressed("$swapvar_hair = $mod_id")));
    assert!(!closed(&EXPORTER.replace("[CommandListToggles]\n", "[CommandListToggles]\n$swapvar_hair = 0\n")));
    assert!(!closed(&EXPORTER.replace("[Present]", "[CommandListElsewhere]\n$swapvar_hair = 0\n\n[Present]")));
    assert!(!closed(&EXPORTER.replace("$swapvar_hair = 0,1", "$swapvar_hair = 0,1\ntransition = 200")));
    assert!(!closed(&EXPORTER.replace("[Present]", "[KeyOdd]\nkey = VK_F3\ntype = cycle\n$swapvar_hair = 0,$mod_id\n\n[Present]")));
}

#[test]
fn a_copy_a_key_s_list_saves_holds_what_it_copies() {
    let save = "[KeySave]\nkey = VK_F1\nrun = CommandListSave\n\n[CommandListSave]\n$saved_hair = $swapvar_hair\n\n[KeySwapHair]";
    let saving = EXPORTER.replace("[KeySwapHair]", save).replace("global persist $swapvar_hair = 0\n", "global persist $swapvar_hair = 0\nglobal persist $saved_hair = 0\n");
    assert_eq!(named(&of(&[&saving]), "saved_hair").values, [0.0, 1.0]);
}

#[test]
fn a_flag_the_program_computes_is_derived_and_the_loader_s_own_names_are_host() {
    let found = of(&[EXPORTER]);
    assert_eq!(named(&found, "draw_component_1").kind, Kind::Derived);
    assert_eq!(named(&found, "mod_enabled").kind, Kind::Derived);
    assert_eq!(named(&found, "object_detected").kind, Kind::Derived);
    assert_eq!(named(&found, r"\loader\mod_id").kind, Kind::Host);
    assert_eq!(named(&found, "draw_component_0").kind, Kind::Constant);
}

#[test]
fn a_variant_chosen_by_what_the_game_draws_is_detected() {
    let found = of(&[r"
namespace = fll\Master

[Constants]
global persist $swapvar = 1
global $active1 = 0

[TextureOverrideComponentDa]
hash = 703ef664
$active1 = 8
$swapvar = 2

[Present]
if $active1 > 0
    $active1 = $active1 - 1
endif
if $active1 <= 0
    $swapvar = 1
endif
", r"
[TextureOverrideComponent0]
hash = bbbbbbbb
if $\fll\master\swapvar == 2
    drawindexed = 10, 0, 0
endif
"]);
    let swapvar = named(&found, r"\fll\master\swapvar");
    assert_eq!(swapvar.kind, Kind::Detected);
    assert_eq!(swapvar.values, [1.0, 2.0]);
    assert!(swapvar.visible);
}

#[test]
fn what_a_menu_in_one_ini_switches_in_another_is_a_menu_switch_and_its_page_is_not() {
    let found = of(&[r"
namespace = cx_mod027

[Constants]
global persist $key_2 = 0
global $page = 0
global $button2_x = 100

[KeyClick]
key = VK_LBUTTON
run = CommandListClicked

[CommandListClicked]
if cursor_x > $button2_x && cursor_x < $button2_x + 40
    $key_2 = 1 - $key_2
endif
if cursor_x > 400
    $page = $page + 1
endif
if $page > 3
    $page = 0
endif

[Present]
if $page == 1
    x87 = $button2_x
endif
", r"
[TextureOverrideComponent4]
hash = cccccccc
if $\cx_mod027\key_2 == 1
    drawindexed = 10, 0, 0
endif
"]);
    let key = named(&found, r"\cx_mod027\key_2");
    assert_eq!(key.kind, Kind::Menu);
    assert_eq!(key.values, [0.0, 1.0]);
    assert!(key.visible);
    let page = named(&found, r"\cx_mod027\page");
    assert_eq!(page.kind, Kind::Menu);
    assert!(!page.visible);
}

#[test]
fn a_value_held_keys_step_by_a_fraction_between_clamps_is_a_slider() {
    let found = of(&[r"
[Constants]
global persist $BbS = 0
global $strengthS = 0
global persist $selected = 0

[KeyHoldRight]
key = RIGHT
type = hold
$strengthS = 0.02

[KeyHoldLeft]
key = LEFT
type = hold
$strengthS = -0.02

[Present]
if $selected == 1
    $BbS = $BbS + $strengthS
endif
if $BbS > 1
    $BbS = 1
else if $BbS < -0.2
    $BbS = -0.2
endif

[CommandListSetSizes]
$\Loader\shapekey_value = $BbS
"]);
    let size = named(&found, "bbs");
    assert_eq!(size.kind, Kind::Slider);
    assert_eq!(size.range, Some((-0.2, 1.0)));
    assert_eq!(named(&found, "strengths").kind, Kind::Key);
}

#[test]
fn a_slider_says_what_its_value_reaches_through_what_it_is_copied_into() {
    let found = of(&[r"
[Constants]
global persist $BbS = 0
global persist $Size = 1
global $glow = 0
global $step = 0

[KeyHold]
key = RIGHT
type = hold
$step = 0.02

[Present]
$BbS = $BbS + $step
$Size = $Size + $step * 0.5
$glow = $Size * 2
run = CommandListApply

[CommandListApply]
$\Loader\shapekey_id = 110
$\Loader\shapekey_value = $BbS
run = CommandList\Loader\SetShapeKey
$\Loader\shapekey_id = 111
$\Loader\shapekey_value = $BbS
$\Loader\custom_mesh_scale = $Size

[TextureOverrideBody]
hash = aaaaaaaa
x87 = $glow
drawindexed = 10, 0, 0
"]);
    assert_eq!(named(&found, "bbs").drives, vec![Drive::ShapeKey(110), Drive::ShapeKey(111)]);
    assert_eq!(named(&found, "size").drives, vec![Drive::MeshScale, Drive::Shader]);
    assert!(named(&found, "step").drives.is_empty());
}

#[test]
fn a_counter_a_key_wraps_is_not_a_slider() {
    let found = of(&[r"
[Constants]
global persist $outfit = 0

[KeyNext]
key = N
run = CommandListNext

[CommandListNext]
$outfit = $outfit + 1
if $outfit > 2
    $outfit = 0
endif

[TextureOverrideComponent0]
hash = dddddddd
if $outfit == 2
    drawindexed = 10, 0, 0
endif
"]);
    let outfit = named(&found, "outfit");
    assert_eq!(outfit.kind, Kind::Key);
    assert!(outfit.visible);
}

#[test]
fn a_key_nothing_reads_is_a_key_that_decides_nothing() {
    let found = of(&[r"
[Constants]
global persist $panties = 0
global persist $main = 0

[KeyPanties]
type = cycle
key = P
$panties = 0,1,2

[KeyMain]
type = cycle
key = M
$main = 0,1

[TextureOverrideComponent0]
hash = eeeeeeee
if $main == 1
    drawindexed = 10, 0, 0
endif
"]);
    assert!(!named(&found, "panties").visible);
    assert!(named(&found, "main").visible);
}

#[test]
fn a_manager_s_slot_is_the_host_s() {
    let found = of(&[r"
[Constants]
global $managed_slot_id = 3
global persist $swapvar_top = 0
global $draw_component_2 = 1

[CommandListProcessToggles]
if $managed_slot_id == $\manager\group_9\active_slot
    $draw_component_2 = ($swapvar_top == 0)
endif

[Present]
run = CommandListProcessToggles

[TextureOverrideComponent2]
hash = ffffffff
if $draw_component_2
    drawindexed = 10, 0, 0
endif
"]);
    assert_eq!(named(&found, r"\manager\group_9\active_slot").kind, Kind::Host);
    assert!(named(&found, "swapvar_top").visible);
}

#[test]
#[ignore = "walks a real mod library from TIMBRE_LIBRARY"]
fn kinds_over_a_real_library() {
    let Ok(root) = std::env::var("TIMBRE_LIBRARY") else {
        panic!("set TIMBRE_LIBRARY");
    };
    let root = std::path::PathBuf::from(root);
    let mut mods: std::collections::BTreeMap<std::path::PathBuf, Vec<String>> = Default::default();
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for path in entries.flatten().map(|e| e.path()) {
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("ini")) {
                let Ok(bytes) = std::fs::read(&path) else { continue };
                let under: std::path::PathBuf = path.strip_prefix(&root).unwrap().components().take(3).collect();
                mods.entry(under).or_default().push(String::from_utf8_lossy(&bytes).into_owned());
            }
        }
    }
    let programs: Vec<Vec<Program>> =
        mods.values().map(|texts| texts.iter().map(|t| Program::read(t)).collect()).collect();

    let started = std::time::Instant::now();
    let found: Vec<Vec<Variable>> = programs.iter().map(|p| kinds(&LOADER, &p.iter().collect::<Vec<_>>())).collect();
    let took = started.elapsed();

    let mut count: std::collections::BTreeMap<String, (usize, usize)> = Default::default();
    for variable in found.iter().flatten() {
        let label = match variable.kind {
            Kind::Slider if variable.range.is_some() => "Slider, clamped".to_string(),
            kind => format!("{kind:?}"),
        };
        let row = count.entry(label).or_default();
        row.0 += 1;
        row.1 += usize::from(variable.visible);
    }
    println!("{} installed mods, {} inis, kinds in {took:?}", mods.len(), programs.iter().map(Vec::len).sum::<usize>());
    for (kind, (all, visible)) in &count {
        println!("  {all:6} {kind:18} {visible:6} visible");
    }
    let detected_visible: Vec<String> = mods
        .keys()
        .zip(&found)
        .filter_map(|(at, vars)| {
            let names: Vec<&str> = vars
                .iter()
                .filter(|v| v.kind == Kind::Detected && v.visible && v.persist)
                .map(|v| v.name.as_str())
                .collect();
            (!names.is_empty()).then(|| format!("{}: {}", at.display(), names.join(" ")))
        })
        .collect();
    println!("  persistent detected variables that decide a draw, in {} mods:", detected_visible.len());
    for line in detected_visible.iter().take(20) {
        println!("    {line}");
    }
    let mut reached: std::collections::BTreeMap<&str, usize> = Default::default();
    for variable in found.iter().flatten().filter(|v| v.kind == Kind::Slider) {
        let mut said: Vec<&str> = variable
            .drives
            .iter()
            .map(|d| match d {
                Drive::ShapeKey(_) | Drive::OwnKey(_) => "a shape key",
                Drive::MeshScale => "the mesh scale",
                Drive::Shader => "a shader parameter",
            })
            .collect();
        said.dedup();
        if said.is_empty() {
            said.push("nothing written");
        }
        for one in said {
            *reached.entry(one).or_default() += 1;
        }
    }
    println!("  what a slider's value reaches:");
    for (what, n) in &reached {
        println!("  {n:6} {what}");
    }
}
#[test]
fn a_step_by_a_fraction_held_in_a_local_is_a_slider() {
    let found = of(&[r"
[Constants]
global persist $size = 0

[KeyGrow]
key = UP
run = CommandListGrow

[CommandListGrow]
local $s = 0.05
$size = $size + $s

[TextureOverrideComponent0]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 10
$\Loader\custom_mesh_scale = $size
drawindexed = 10, 0, 0
"]);
    assert_eq!(named(&found, "size").kind, Kind::Slider);
}

#[test]
fn a_variable_spelled_like_a_shader_parameter_is_the_mods_own() {
    let found = of(&[r"
[Constants]
global persist $z0 = 0

[KeyZ]
key = Z
type = cycle
$z0 = 0,1

[TextureOverrideComponent0]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 10
z0 = 3
if $z0 == 1
    drawindexed = 10, 0, 0
endif
"]);
    assert_eq!(named(&found, "z0").kind, Kind::Key);
}

#[test]
fn an_ini_param_past_a_lane_is_a_write_of_the_mod_s_own_key_unless_another_section_alone_weighs_by_it() {
    let program = Program::read("[Constants]\nglobal persist $grow = 0\n[KeyGrow]\nkey = G\ntype = cycle\n$grow = 0,1\n[Present]\npost x102 = $grow\n");
    let drives = |section: &str, within| named(&super::clicked_laned(&LOADER, &[&program], &[(String::from(section), xxmi_eval::Weighs { first: 400, step: 4, within })], &Default::default()).0, "grow").drives.clone();
    assert_eq!([drives("customshaderkeys", false), drives("present", true), drives("customshaderkeys", true)], [vec![Drive::OwnKey(2)], vec![Drive::OwnKey(2)], vec![Drive::Shader]]);
}
