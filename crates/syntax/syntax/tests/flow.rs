// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::given;

use given::{document, list_with};
use xxmi_syntax::statement::Statement;
use xxmi_syntax::{Document, Flow, Optimistic, Origin, Stop};

fn flow(source: &str) -> (Vec<Flow>, bool) {
    let doc = document(source);
    let list = list_with(&doc, &Optimistic);
    (list.flow, list.balanced)
}

#[test]
fn an_if_block_holds_what_is_between_it_and_its_endif() {
    let (flow, balanced) = flow("[Present]\nif 1\n$a = 1\nelse\n$a = 2\nendif\n$a = 3\n");
    let expected =
        vec![Flow::If { head: 0, then: 1, otherwise: 1, end: Some(4) }, Flow::Line(1), Flow::Split(2), Flow::Line(3), Flow::Line(5)];
    assert_eq!(flow, expected);
    assert!(balanced);
}

#[test]
fn a_refused_if_pours_its_body_into_the_block_around_it() {
    let (flow, _) = flow("[Present]\nif 1\nif $a = 0\n$a = 1\nendif\n$a = 2\nendif\n");
    let expected = vec![Flow::If { head: 0, then: 2, otherwise: 0, end: Some(3) }, Flow::Line(1), Flow::Line(2), Flow::Line(4), Flow::Line(5)];
    assert_eq!(flow, expected);
}

#[test]
fn an_if_never_closed_leaves_its_body_to_run_unconditionally() {
    let (flow, balanced) = flow("[Present]\nif 1\n$a = 1\n");
    assert_eq!(flow, vec![Flow::If { head: 0, then: 0, otherwise: 0, end: None }, Flow::Line(1)]);
    assert!(!balanced);
}

#[test]
fn an_else_with_no_if_is_a_placeholder_that_does_nothing() {
    let doc = document("[Present]\nelse\n$a = 1\n");
    let list = list_with(&doc, &Optimistic);
    assert_eq!(list.lines[0].statement, Statement::Else);
    assert_eq!(list.flow, vec![Flow::Else(0), Flow::Line(1)]);
}

#[test]
fn an_endif_with_nothing_open_is_unrecognised() {
    let doc = document("[Present]\n$a = 1\nendif\n");
    assert_eq!(list_with(&doc, &Optimistic).lines[1].statement, Statement::Unrecognised);
}

#[test]
fn a_local_declared_in_one_branch_is_gone_in_the_next() {
    let doc = document("[Present]\nif 1\nlocal $t = 1\nelse\n$t = 2\nendif\n");
    let names = given::Declared { variables: &[], locked: &[], sections: &[] };
    assert_eq!(list_with(&doc, &names).lines[3].statement, Statement::Unrecognised);
}

#[test]
fn deep_nesting_reads_and_drops_on_a_small_stack() {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let depth = 30_000;
            let text = format!("[Present]\n{}{}", "if 1\n".repeat(depth), "endif\n".repeat(depth));
            let doc = Document::parse(text.as_bytes(), Origin::Included);
            assert!(list_with(&doc, &Optimistic).balanced);
            let chained = format!("[Present]\nif 1\n{}endif\n", "elif 1\n".repeat(10_000));
            assert!(list_with(&Document::parse(chained.as_bytes(), Origin::Included), &Optimistic).balanced);
            let negations = format!("condition = {}1\n[Present]\n", "-".repeat(30_000));
            assert_eq!(Document::parse(negations.as_bytes(), Origin::Included).stop(), None::<Stop>);
        })
        .expect("thread")
        .join()
        .expect("no overflow");
}

#[test]
fn every_constants_declaration_is_a_line_of_the_flow() {
    let (flow, _) = flow("[Constants]\nglobal $a = 1\nglobal persist $b = 2\n$c = 3\n");
    assert_eq!(flow, vec![Flow::Line(0), Flow::Line(1), Flow::Line(2)]);
}
