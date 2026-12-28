// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_logic::expr::Value;

use crate::{across, holds_itself, picture_of, pictured, reset_on_entry, PictureCells, PictureFilter, Program, Stmt};

const INI: &str = "[Constants]
global $x = 0

[TextureOverrideBody]
hash = 12345678
ps-t0 = ResourceA
if $x == 1
    FilterAny = ref FilterHair
endif
run = SnapshotInitialTextures
ps-t[FilterHair] = ref ResourceA
drawindexed = 1, 0, 0
post run = RestoreInitialTextures

[TextureOverrideHat]
hash = 87654321
ps-t[FilterHair] = ref ResourceA

[FilterHair]
match_dhash = 0x8cb4796369a42c84
match_format = BC7_UNORM_SRGB
match_confidence = 0.9

[FilterFormat]
match_format = BC7_UNORM

[FilterAny]

[FilterEmpty]

[ResourceA]
";

const PLAIN: &str = "[TextureOverrideBody]\nps-t0 = ResourceA\n[ResourceA]\n";

#[test]
fn a_filter_reads_the_fields_it_states_and_the_loaders_confidence_where_it_states_none() {
    let program = Program::read(INI);
    let hair = PictureFilter { section: "filterhair".into(), dhash: Some(0x8cb4_7963_69a4_2c84), format: Some(99), confidence: Some(0.9), fingerprint: None };
    assert_eq!(program.picture_filters()[0], hair);
    assert_eq!((program.picture_filters()[2].dhash, program.picture_filters()[2].required()), (None, 0.75));
}

#[test]
fn fingerprint_filters_have_an_identity_but_never_supply_a_legacy_match() {
    use xxmi_answer::texture::Fingerprint::{Invalid, Mixed, UnsupportedVersion, V1};
    let cells = "aB".repeat(64);
    for (settings, expected) in [
        (format!("match_fingerprint = v1:{cells}\nmatch_distance = 16320"), V1),
        (format!("match_fingerprint = v1:{cells}\nmatch_distance = 16321"), Invalid),
        (format!("match_fingerprint = v1:{cells}\nmatch_confidence = 0.9"), Mixed),
        (format!("match_fingerprint = v1:{cells}\nmatch_dhash = 1234"), Mixed),
        (format!("match_fingerprint = v2:{cells}"), UnsupportedVersion),
        ("match_distance = 0".into(), Invalid),
        ("match_fingerprint = v1:xyz".into(), Invalid),
    ] {
        let program = Program::read(&format!("[FilterMask]\n{settings}\n"));
        let mask = &program.picture_filters()[0];
        assert_eq!((mask.fingerprint, mask.dhash, mask.confidence), (Some(expected), None, None));
        assert_eq!(program.picture_atom("@filtermask"), Some(Value::Num(1.0)));
        assert_eq!(program.picture_atom("filtermask->confidence"), Some(Value::Unknown));
    }
}

#[test]
fn a_filter_atom_reads_its_own_fields_and_unknown_where_a_line_makes_it_stand_for_another() {
    let program = Program::read(INI);
    let read = |atom: &str| program.picture_atom(atom);
    let nonzero = |atom: &str| matches!(read(atom), Some(Value::Num(n)) if n != 0.0);
    assert!(nonzero("@filterhair") && nonzero("@filterformat"));
    let numbers = ["@filterempty", "filterhair->format", "filterhair->confidence", "filterempty->confidence"].map(read);
    assert_eq!(numbers, [0.0, 99.0, 0.9, 0.75].map(|n| Some(Value::Num(n))));
    assert_eq!((read("@filterany"), read("filterhair->mips"), read("@filternone")), (Some(Value::Unknown), Some(Value::Unknown), None));
}

#[test]
fn a_line_that_saves_restores_or_binds_a_picture_runs_in_its_phase_and_shows_a_texture() {
    let program = Program::read(INI);
    let section = |name: &str| program.sections.iter().find(|section| section.name == name).expect("the override");
    let saved: Vec<&Stmt> = section("textureoverridebody").body.iter().filter(|stmt| matches!(stmt, Stmt::Snapshot { .. })).collect();
    assert_eq!(saved, [&Stmt::Snapshot { restore: false, post: false }, &Stmt::Snapshot { restore: true, post: true }]);
    let at = |name: &str| program.index.bindings.iter().position(|b| b == name).expect(name) as u32;
    let bound = Stmt::Picture { filter: at("filterhair"), from: Some(at("resourcea")), post: false };
    assert!(section("textureoverridehat").shows && section("textureoverridehat").body.contains(&bound));
}

#[test]
fn a_draw_keeps_its_snapshot_of_each_pixel_register_and_each_filters_picture_binds_at_bindings_of_their_own() {
    let program = Program::read(INI);
    let bindings = &program.index.bindings;
    let at = |name: &str| bindings.iter().position(|b| b == name).unwrap_or_else(|| panic!("{name} in {bindings:?}"));
    let plain = Program::read(PLAIN);
    assert_eq!((program.binds_pictures(), plain.binds_pictures()), (true, false));
    assert!(!plain.index.bindings.iter().any(|binding| binding.starts_with("snapshot")));
    let cells = PictureCells::of(bindings.iter().enumerate().map(|(at, name)| (at, name.as_str())));
    assert_eq!((cells.flag, cells.saved.clone()), (Some(at("snapshot")), vec![(at("ps-t0"), at("snapshot ps-t0"))]));
    assert_eq!((cells.picture(at("filterhair")), cells.picture(at("filterany"))), (Some(at("ps-t[filterhair]")), Some(at("ps-t[filterany]"))));
    let reset = ["ps-t0", "ps-t[filterhair]", "snapshot", "snapshot ps-t0", "filterhair", "resourcea"].map(reset_on_entry);
    assert_eq!(reset, [true, true, false, false, false, false]);
    assert_eq!(["filterhair", "resourcea", "ps-t0"].map(holds_itself), [true, true, false]);
}

#[test]
fn a_filter_and_its_picture_binds_go_by_its_namespace_across_a_load_set() {
    let named = across(Some("mine"), "filterhair");
    assert_ne!(named, "filterhair");
    assert_eq!(across(Some("mine"), &pictured("filterhair")), pictured(&named));
    assert_eq!((across(None, "filterhair"), across(Some("mine"), "ps-t0")), ("filterhair".to_string(), "ps-t0".to_string()));
    assert_eq!((picture_of(&pictured("filterhair")), picture_of("ps-t[3]")), (Some("filterhair"), None));
}
