// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_eval::fixture::LOADER;
use xxmi_eval::{Program, Scene};
use xxmi_kinds::{inputs, kinds};

use super::conditions::line_of;

const DRAW: &str = "drawindexed = 3, 0, 0";

#[test]
fn a_value_one_ini_writes_into_anothers_namespace_is_what_a_third_reads_at_rest() {
    let declares = "namespace = n\n[Constants]\nglobal $x = 0\n";
    let writes = "[Present]\n$\\n\\x = 1\n";
    let reads = "[TextureOverrideComponent0]\nhash = aaaaaaaa\nmatch_first_index = 0\nmatch_index_count = 3\nif $\\n\\x == 1\ndrawindexed = 3, 0, 0\nendif\n";
    let programs = Program::read_beside(&[], &[("declares.ini", declares), ("writes.ini", writes), ("reads.ini", reads)]);
    let inputs = inputs(&kinds(&LOADER, &programs.iter().collect::<Vec<_>>()), &Scene::at_rest(&LOADER));
    let found = xxmi_eval::load_set::read(&LOADER, &programs, &inputs, &Default::default()).found;
    assert!(found[2].line(line_of(reads, DRAW)).is_always());
}
