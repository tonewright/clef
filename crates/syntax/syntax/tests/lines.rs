// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::given;

use given::{document, kinds, recognised};
use xxmi_syntax::{Document, Dropped, Fate, Kind, Origin, Stop};

#[test]
fn a_semicolon_is_a_comment_only_as_the_first_character() {
    assert!(matches!(kinds("[Constants]\n  ; note\n")[1], Kind::Comment));
    assert!(matches!(kinds("[KeyA]\nkey = ;\n")[1], Kind::Entry { .. }));
}

#[test]
fn a_hash_is_not_a_comment() {
    assert_eq!(kinds("[ResourceA]\n# note\n")[1], Kind::Dropped(Dropped::Malformed));
}

#[test]
fn only_spaces_and_tabs_are_trimmed() {
    let doc = document("[Present]\n\x0Bendif\n");
    assert_eq!(doc.text(doc.lines()[1].text), b"\x0Bendif");
    let doc = document("[Present]\n \t\u{3000}x\t \n");
    assert_eq!(doc.text(doc.lines()[1].text), "\u{3000}x".as_bytes());
}

#[test]
fn crlf_reads_as_a_newline() {
    assert_eq!(recognised("[Present]\r\nif 1\r\nendif\r\n"), vec![true, true]);
}

#[test]
fn a_carriage_return_without_a_newline_is_content() {
    assert_eq!(recognised("[Present]\nif 1\nendif\r"), vec![true, false]);
}

#[test]
fn a_byte_order_mark_is_consumed_before_the_first_line() {
    assert!(matches!(kinds("\u{feff}[Constants]\n")[0], Kind::Header { .. }));
}

#[test]
fn invalid_utf8_ends_the_read_at_that_byte() {
    let source = b"[Constants]\nglobal $a = 1\n\xFFglobal $b = 2\n";
    let doc = Document::parse(source, Origin::Included);
    assert_eq!(doc.stop(), Some(Stop::Undecodable { at: 26 }));
    assert_eq!(doc.lines().last().map(|l| l.kind), Some(Kind::Unread));
}

#[test]
fn a_character_outside_the_basic_plane_decodes_and_reads_on() {
    assert_eq!(document("[Constants]\n; 😀\nglobal $a = 1\n").stop(), None);
}

#[test]
fn an_overlong_form_and_a_surrogate_decode_as_msvc_decodes_them() {
    assert_eq!(Document::parse(b"[Constants]\n; \xC0\x80 \xED\xA0\x80\nglobal $a\n", Origin::Included).stop(), None);
}

#[test]
fn a_continuation_byte_without_a_lead_ends_the_read() {
    let doc = Document::parse(b"[Constants]\n\x80global $a\n", Origin::Included);
    assert_eq!(doc.stop(), Some(Stop::Undecodable { at: 12 }));
}

#[test]
fn a_utf16_file_ends_the_read_at_its_first_byte() {
    let doc = Document::parse(b"\xFF\xFE[\x00C\x00]\x00", Origin::Included);
    assert_eq!(doc.stop(), Some(Stop::Undecodable { at: 0 }));
}

#[test]
fn a_code_point_past_the_unicode_range_ends_the_read() {
    let doc = Document::parse(b"[Constants]\n\xF4\x90\x80\x80\n", Origin::Included);
    assert_eq!(doc.stop(), Some(Stop::Undecodable { at: 12 }));
}

#[test]
fn ctrl_z_ends_the_read_as_text_mode_does() {
    let doc = document("[Constants]\n\x1Aglobal $a = 1\n");
    assert!(matches!(doc.stop(), Some(Stop::Undecodable { at: 12 })));
}

#[test]
fn a_preamble_namespace_replaces_the_files_namespace() {
    let doc = document("namespace = WWMIv1\n[Constants]\n[Constants]\n");
    assert!(matches!(doc.lines()[0].kind, Kind::Namespace { .. }));
    assert_eq!(doc.sections()[1].fate, Fate::Merged { into: 0 });
    let last = "; namespace = no\nNamespace = first\nnamespace = Mine ; kept\n[Constants]\nnamespace = after\n";
    assert_eq!(document(last).namespace().as_deref(), Some("Mine ; kept"));
    assert_eq!(xxmi_syntax::namespace::of_source(last.as_bytes()).as_deref(), Some("mine ; kept"));
}

#[test]
fn an_empty_preamble_namespace_leaves_the_file_without_one() {
    assert_eq!(document("namespace =\n[Constants]\n[Constants]\n").sections()[1].fate, Fate::Duplicate { of: 0 });
    assert_eq!(document("namespace = a\nnamespace =\n[Constants]\n").namespace(), None);
    assert_eq!(document("namespace = a\nnamespace =\n[Constants]\n").declared_namespace(), Some(&b""[..]));
    assert_eq!(xxmi_syntax::namespace::of_source(b"namespace = a\nnamespace =\n[Constants]\n"), None);
}

#[test]
fn a_false_preamble_condition_stops_the_read() {
    let doc = document("condition = 1 == 2\n[Constants]\nglobal $a\n");
    assert_eq!(doc.stop(), Some(Stop::Condition { line: 0 }));
    assert!(doc.lines()[1..].iter().all(|l| l.kind == Kind::Unread));
}

#[test]
fn a_preamble_condition_that_is_not_static_stops_the_read() {
    assert_eq!(document("condition = time > 1\n[Constants]\n").stop(), Some(Stop::Condition { line: 0 }));
}

#[test]
fn a_true_preamble_condition_reads_on() {
    assert_eq!(document("condition = 2 > 1\n[Constants]\n").stop(), None);
}

#[test]
fn anything_else_before_the_first_header_is_outside_a_section() {
    assert_eq!(kinds("hash = 1\n[Constants]\n")[0], Kind::Dropped(Dropped::OutsideSection));
}

#[test]
fn an_entry_without_a_value_is_dropped() {
    assert_eq!(kinds("[ResourceA]\nfilename =   \n")[1], Kind::Dropped(Dropped::NoValue));
    assert_eq!(kinds("[Present]\n$a =\n")[1], Kind::Dropped(Dropped::NoValue));
}

#[test]
fn a_line_without_equals_is_kept_only_where_the_section_allows_it() {
    assert_eq!(kinds("[TextureOverrideA]\nendif\n")[1], Kind::Bare);
    assert_eq!(kinds("[ShaderRegexA]\npattern\n")[1], Kind::Bare);
    assert_eq!(kinds("[Profile]\nwords\n")[1], Kind::Bare);
    assert_eq!(kinds("[KeyA]\nwords\n")[1], Kind::Dropped(Dropped::Malformed));
}

#[test]
fn a_line_that_begins_with_equals_keeps_the_whole_line_as_its_key() {
    let doc = document("[ResourceA]\n= value\n");
    let Kind::Entry { key, value } = doc.lines()[1].kind else { panic!() };
    assert_eq!(doc.text(key), b"= value");
    assert_eq!(doc.text(value), b"value");
}

#[test]
fn the_key_is_split_at_the_first_equals() {
    let doc = document("[Present]\nif $a == 1\n");
    let Kind::Entry { key, value } = doc.lines()[1].kind else { panic!() };
    assert_eq!(doc.text(key), b"if $a");
    assert_eq!(doc.text(value), b"= 1");
}

#[test]
fn the_lines_tile_the_source() {
    let source = "\u{feff}; head\r\n[Constants]\nglobal $a = 1\n\n[Present]\nif $a == 1\nendif";
    let doc = document(source);
    let mut at = 0;
    for line in doc.lines() {
        assert_eq!(line.at.from, at);
        at = line.at.to;
    }
    assert_eq!(at as usize, source.len());
}

#[test]
fn a_preamble_condition_that_is_no_number_counts_as_true() {
    assert_eq!(document("condition = 0 / 0\n[Constants]\n").stop(), None);
}
