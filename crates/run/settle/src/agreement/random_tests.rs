// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::fixture::LOADER;
use xxmi_program::Program;
use xxmi_host::Scene;
use xxmi_kinds::{inputs, kinds};

use super::disagreements;
use super::random::{text, wrong, Section};

fn said(sections: &[Section]) -> Vec<String> {
    let source = text(sections);
    let counts = !inputs(&kinds(&LOADER, &[&Program::read(&source)]), &Scene::at_rest(&LOADER)).resting.is_empty();
    if counts { Vec::new() } else { disagreements(&LOADER, &source, 24) }
}

#[test]
fn an_ini_made_at_random_draws_what_a_concrete_run_draws_at_every_state() {
    let found = wrong(0..200, &said, &text);
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
#[ignore = "as many inis as CLEF_INIS says"]
fn as_many_inis_made_at_random_as_asked_draw_what_a_concrete_run_draws() {
    let count = std::env::var("CLEF_INIS").ok().and_then(|n| n.parse().ok()).expect("set CLEF_INIS to a number");
    let found = wrong(0..count, &said, &text);
    assert!(found.is_empty(), "{}", found.join("\n"));
}
