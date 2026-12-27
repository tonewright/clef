// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks this repository against the rules that its sister repositories share.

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
        .rule(sources::banned("host", ["Overtone", "overtone_"]))
        // The names of mods and authors a maintainer tests with, one a line. The repository itself names none.
        .rule(sources::banned("unsaid", sources::words_in(format!("{ROOT}/local/unsaid.txt"))))
        .hold();
}
