// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::given;

use given::{document, kinds};
use xxmi_syntax::{Document, Dropped, Fate, Kind, Origin, SectionKind, Stop};

fn name(source: &str) -> String {
    let doc = document(source);
    String::from_utf8_lossy(doc.text(doc.sections()[0].name)).into_owned()
}

#[test]
fn a_header_name_ends_at_the_first_closing_bracket() {
    assert_eq!(name("[KeyTop] 上裝切換]\n"), "KeyTop");
    assert_eq!(name("[ Key A ]\n"), "Key A");
}

#[test]
fn a_header_without_a_closing_bracket_runs_to_the_end_of_the_line() {
    assert_eq!(name("[KeyA  \n"), "KeyA");
}

#[test]
fn an_empty_header_names_a_section_that_holds_nothing() {
    let doc = document("[]\nkey = 1\n");
    assert_eq!(doc.sections()[0].fate, Fate::Nameless);
    assert_eq!(doc.lines()[1].kind, Kind::Dropped(Dropped::OutsideSection));
}

#[test]
fn a_header_of_one_space_names_a_section_called_its_closing_bracket() {
    assert_eq!(name("[ ]\n"), "]");
}

#[test]
fn a_lone_bracket_crashes_the_loader() {
    let doc = document("[Constants]\n[\nglobal $a\n");
    assert_eq!(doc.stop(), Some(Stop::Crash { line: 1 }));
    assert_eq!(doc.lines()[2].kind, Kind::Unread);
}

#[test]
fn a_repeated_namespaced_section_is_dropped_with_its_lines() {
    let doc = document("[TextureOverrideA]\nhash = 1\n[textureoverridea]\nhash = 2\n");
    assert_eq!(doc.sections()[1].fate, Fate::Duplicate { of: 0 });
    assert_eq!(doc.lines()[3].kind, Kind::Dropped(Dropped::OutsideSection));
    assert_eq!(doc.setting(0, "hash").map(|s| doc.text(s)), Some(&b"1"[..]));
}

#[test]
fn a_repeated_global_section_in_an_included_file_merges_into_the_first() {
    let doc = document("[Constants]\nglobal $a\n[Constants]\nglobal $b\n");
    assert_eq!(doc.sections()[1].fate, Fate::Merged { into: 0 });
    assert_eq!(doc.body(0).count(), 2);
}

#[test]
fn a_repeated_global_section_in_the_main_file_is_dropped() {
    let doc = Document::parse(b"[Constants]\nglobal $a\n[Constants]\nglobal $b\n", Origin::Main);
    assert_eq!(doc.sections()[1].fate, Fate::Duplicate { of: 0 });
}

#[test]
fn an_empty_namespace_makes_an_included_file_drop_repeated_global_sections() {
    let doc = document("namespace=\n[Present]\n[Present]\n");
    assert_eq!(doc.sections()[1].fate, Fate::Duplicate { of: 0 });
}

#[test]
fn an_unknown_section_is_kept_as_settings() {
    let doc = document("[Foo]\nwords\nkey = 1\n");
    assert_eq!(doc.sections()[0].kind, SectionKind::Unknown);
    assert_eq!(kinds("[Foo]\nwords\n")[1], Kind::Dropped(Dropped::Malformed));
    assert!(doc.setting(0, "KEY").is_some());
}

#[test]
fn a_setting_lookup_takes_the_first_value() {
    let doc = document("[ResourceA]\nfilename = a.dds\nfilename = b.dds\n");
    assert_eq!(doc.setting(0, "filename").map(|s| doc.text(s)), Some(&b"a.dds"[..]));
}

#[test]
fn a_setting_lookup_in_a_global_section_of_an_included_file_takes_the_last_value() {
    let doc = document("[Logging]\ncalls = 0\ncalls = 1\n");
    assert_eq!(doc.setting(0, "calls").map(|s| doc.text(s)), Some(&b"1"[..]));
}

#[test]
fn every_entry_is_filed_under_the_section_the_loader_keeps_it_in_with_its_comment_kept() {
    let doc = document("[Present]\na = 1 ; one\n; b = 2\n[TextureOverrideA]\nhash = 1\n[textureoverridea]\nhash = 2\n[Present]\nc = 3\n");
    assert_eq!(doc.entries().collect::<Vec<_>>(), [(0, "a", "1 ; one"), (1, "hash", "1"), (0, "c", "3")]);
}

#[test]
fn the_entries_of_a_key_match_it_trimmed_of_any_whitespace_in_any_case() {
    let doc = document("[Present]\nThis = 1\nthat = 2\n[TextureOverrideA]\nthis = 3\n[textureoverridea]\nthis = 4\n[Present]\n\u{a0}this\u{b} = 5\nthis\u{b}x = 6\n");
    assert_eq!(doc.entries_named("this").collect::<Vec<_>>(), [(0, "1"), (1, "3"), (0, "5")]);
}
