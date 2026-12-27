// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::fixture::LOADER;
use xxmi_host::Scene;
use xxmi_fate::Read;

use super::inputs;
use super::tests::{named, of};

const MASK: &str = "namespace = Mask\n[Constants]\nglobal $m = 0\nglobal $kept = 0\n\
                    [CommandListPrepare]\n$m = 0\nrun = CommandListRaise\nx174 = 1 - $m\n$kept = $m\n\
                    [CommandListRaise]\nif $a > $m\n$m = $a\nendif\n";

fn scratch(own: &str) -> [bool; 2] {
    let found = of(&[MASK, own]);
    ["\\mask\\m", "\\mask\\kept"].map(|name| named(&found, name).reading == Read::AfterWrite)
}

#[test]
fn a_variable_another_ini_reads_only_after_a_list_of_its_own_writes_it_is_scratch() {
    let runs = "[TextureOverrideA]\nhash = 01234567\nif $s == 1\nrun = CommandList\\Mask\\Prepare\nendif\n";
    assert_eq!(scratch(runs), [true, false]);
    assert_eq!(scratch(&format!("{runs}[Present]\nif $\\Mask\\m == 1\n$t = 1\nendif\n")), [false, false]);
}

#[test]
fn a_list_another_ini_runs_reads_after_what_its_caller_wrote_unless_a_key_runs_it() {
    let reads = "namespace = Mask\n[Constants]\nglobal $a = 0\n[CommandListRead]\nif $a == 1\nx174 = 1\nendif\n";
    let writes = "[TextureOverrideA]\nhash = 01234567\n$\\Mask\\a = 1\nrun = CommandList\\Mask\\Read\n";
    let read = |own: &str| named(&of(&[reads, own]), "\\mask\\a").reading == Read::AfterWrite;
    assert!(read(writes));
    assert!(!read(&format!("{writes}[KeyRead]\nkey = VK_F1\nrun = CommandList\\Mask\\Read\n")));
}

#[test]
fn a_run_is_over_its_scratch_variables_but_not_a_persisted_one() {
    let found = of(&["[Constants]\nglobal $m = 0\nglobal persist $p = 0\n[Present]\n$m = 1\n$p = 1\nif $m + $p == 2\nx174 = 1\nendif\n"]);
    assert_eq!(inputs(&found, &Scene::at_rest(&LOADER)).scratch.into_iter().collect::<Vec<_>>(), ["m"]);
}
