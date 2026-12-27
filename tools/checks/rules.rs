// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use metronome::{crates, sources, tonewright, Check};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const ORDER: [&str; 9] =
    ["crates/base", "crates/conditions", "crates/answers", "crates/syntax", "crates/program", "crates/run", "crates/door", "crates/frameworks", "tools"];

#[test]
fn the_repository_holds_its_rules() {
    Check::new(ROOT, "tools/checks")
        .rules(tonewright::rules("GPL-3.0-or-later"))
        .rule(crates::order(&ORDER))
        .rule(crates::alone("crates/base"))
        .rule(sources::banned("unsaid", ["Overtone", "runtime/overtone", "overtone_"]))
        .hold();
}
