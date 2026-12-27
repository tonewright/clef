// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use metronome::{House, Order};

const LAYERS: [&str; 8] = ["base", "conditions", "answers", "syntax", "program", "run", "door", "frameworks"];

#[test]
fn the_repository_holds_its_rules() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    House { root, checks: "tools/checks", order: Order::Layers(&LAYERS), prefix: None, unsaid: &["Overtone", "runtime/overtone", "overtone_"] }.hold();
}
