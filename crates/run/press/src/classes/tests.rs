// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_program::Program;

use super::Classes;
use crate::Ini;

fn names(texts: &[String], variable: &str) -> Vec<String> {
    let programs: Vec<Program> = texts.iter().map(|t| Program::read(t)).collect();
    let paths: Vec<String> = (0..texts.len()).map(|n| format!("Part{n}.ini")).collect();
    let loaded: Vec<String> = paths.iter().map(|p| format!(r"Mods\One\{p}")).collect();
    let inis: Vec<Ini> = programs.iter().zip(&paths).zip(&loaded).map(|((program, path), loaded)| Ini { loaded, path, program }).collect();
    let found = Classes::of(&inis);
    (0..inis.len()).map(|at| found.name(at, variable).unwrap_or("?").to_string()).collect()
}

fn declaring(also: &str, hash: &str, list: &str) -> String {
    format!(
        "[Constants]\n{also}global $object_detected = 0\nglobal persist $hair = 0\nglobal $tint = 0\n\n[Present]\npost $object_detected = 0\n$tint = $hair\n\n\
         [TextureOverrideBody]\nhash = {hash}\n$object_detected = 1\n\n[KeyHair]\nkey = 1\ntype = cycle\ncondition = $object_detected == 1\n$hair = {list}\n"
    )
}

fn ini(hash: &str, list: &str) -> String {
    declaring("", hash, list)
}

#[test]
fn inis_written_alike_are_one_variable_and_the_most_of_them_keep_its_name() {
    let alike = [ini("aaaa0000", "0,1"), ini("aaaa0000", "0,1"), ini("aaaa0000", "1,0")];
    assert_eq!(names(&alike, "hair"), ["hair", "hair", r"part2.ini\hair"]);
    assert_eq!(names(&alike, "tint"), ["tint", "tint", r"part2.ini\tint"], "what a variable apart writes is apart too");
    let unlike_elsewhere = [ini("aaaa0000", "0,1"), declaring("global $object_guid = 7\n", "aaaa0000", "0,1")];
    assert_eq!(names(&unlike_elsewhere, "hair"), ["hair", "hair"], "what else a section writes is not the variable's");
}

#[test]
fn inis_drawing_other_objects_are_apart_down_to_the_keys_they_gate() {
    let two = [ini("aaaa0000", "0,1"), ini("bbbb0000", "0,1")];
    assert_eq!(names(&two, "object_detected"), ["object_detected", r"part1.ini\object_detected"]);
    assert_eq!(names(&two, "hair"), ["hair", r"part1.ini\hair"]);
}

fn on_parts(parts: &[u32]) -> String {
    let overrides: String = parts.iter().map(|first| format!("[TextureOverride{first}]\nhash = aaaa0000\nmatch_first_index = {first}\n$object_detected = 1\n\n")).collect();
    format!(
        "[Constants]\nglobal $object_detected = 0\nglobal persist $hair = 0\nglobal $flag = 0\n\n[Present]\npost $object_detected = 0\nif $object_detected\n$flag = 1\nendif\n\n\
         {overrides}[KeyHair]\nkey = 1\ntype = cycle\ncondition = $object_detected == 1\n$hair = 0,1\n"
    )
}

#[test]
fn inis_watching_other_parts_of_one_mesh_share_what_their_keys_move_and_keep_what_the_frame_decides() {
    let two = [on_parts(&[0, 10, 20]), on_parts(&[10])];
    assert_eq!(names(&two, "hair"), ["hair", "hair"]);
    assert_eq!(names(&two, "object_detected"), ["object_detected", r"part1.ini\object_detected"]);
    assert_eq!(names(&two, "flag"), ["flag", r"part1.ini\flag"]);
    let on_flag = |parts: &[u32]| on_parts(parts).replace("condition = $object_detected == 1", "condition = $flag == 1");
    assert_eq!(names(&[on_flag(&[0, 10]), on_flag(&[10])], "hair"), ["hair", r"part1.ini\hair"], "a guard the frame computes stays apart");
    let with_hat = |parts: &[u32]| format!("{}$hat = 0,1\n", on_parts(parts)).replace("global persist $hair = 0\n", "global persist $hair = 0\nglobal persist $hat = 0\n");
    assert_eq!(names(&[with_hat(&[0, 10]), with_hat(&[10])], "hat"), ["hat", "hat"], "a key naming another variable keys move joins with it");
}

#[test]
fn a_name_no_ini_declares_is_one_variable_and_an_ini_declaring_it_spells_its_own_apart() {
    let reads = format!("{}[KeyHat]\nkey = 2\n$active = 1\n", ini("aaaa0000", "0,1"));
    let declares = format!("{}[KeyHat]\nkey = 2\n$active = 1\n", declaring("global $active = 0\n", "aaaa0000", "0,1"));
    assert_eq!(names(&[reads.clone(), reads, declares], "active"), ["active", "active", r"part2.ini\active"]);
}

#[test]
fn a_class_one_ini_writes_apart_is_read_as_its_ini_and_name_and_a_shared_or_namespaced_one_is_not() {
    assert_eq!(super::apart(r"ult/mod.ini\colour"), Some(("ult/mod.ini", "colour")));
    assert_eq!((super::apart("colour"), super::apart(r"\ns\colour")), (None, None));
}

#[test]
fn a_class_under_a_folder_is_named_from_that_folder_once_it_is_a_mod_of_its_own() {
    assert_eq!(super::rerooted(r"weapon/mod.ini\colour", "Weapon"), Some(String::from(r"mod.ini\colour")));
    assert_eq!(super::rerooted(r"weapon2/mod.ini\colour", "Weapon"), None);
}
