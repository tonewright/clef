// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use super::*;
use crate::fixture::draws;
use crate::draw::{Compare, Condition, Term};

mod placed;
mod reached;
mod registers;
mod roles;
mod swaps;

fn state(pairs: &[(&str, i32)]) -> BTreeMap<String, i32> {
    pairs.iter().map(|(k, v)| ((*k).into(), *v)).collect()
}

/// The wiring every export writes: a file, and the game texture it stands in
/// for. `body` goes inside the override section.
/// The component section every export opens with, which sets `$object_detected`
/// in the draw its texture overrides then run in.
const DETECTOR: &str = "[Constants]\n\
                        global $managed_slot_id = 1\n\
                        global $object_detected = 0\n\n\
                        [TextureOverrideComponent0]\n\
                        hash = cc00cc00\n\
                        $object_detected = 1\n\
                        drawindexed = 3, 0, 0\n\n";

fn wired(n: u32, file: &str, hash: &str, body: &str) -> String {
    format!(
        "[ResourceTexture{n}]\nfilename = {file}\n\n\
         [TextureOverrideTexture{n}]\nhash = {hash}\nmatch_priority = 0\n{body}\n"
    )
}

fn placed(ini: &str, pairs: &[(&str, i32)]) -> Vec<Placement> {
    let found = draws(ini);
    placements(&slots(&found.textures), &found.statements, &state(pairs))
}
