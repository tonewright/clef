// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use fx_hash::FxSet;

use xxmi_framework_table::fixture::LOADER;
use crate::load_set::read;
use xxmi_given::Inputs;
use xxmi_program::Program;

const SOURCE: &str = "[Constants]\nglobal $map = 0\n[TextureOverrideMap]\nhash = cc\n$map = 1\n[TextureOverrideA]\nhash = aa\n$map = 0\nchecktextureoverride = ps-t0\nTEST\n    ps-t0 = ResourceA\nendif\ndrawindexed = 3, 0, 0\ndrawindexed = 3, 3, 0\nps-t1 = ResourceB\ndrawindexed = 3, 6, 0\n[ResourceA]\n[ResourceB]\n";

#[test]
fn draws_binding_the_same_hold_one_list_of_it_whether_or_not_the_games_own_texture_decides_it() {
    for (test, tables) in [("if 1 == 1", 0), ("if $map == 1", 1)] {
        let programs = Program::read_beside(&[], &[("a.ini", &SOURCE.replace("TEST", test))]);
        let found = read(&LOADER, &programs, &Inputs::default(), &Default::default()).found.remove(0);
        let lists: Vec<_> = found.shots.values().flatten().map(|(_, bound)| bound).filter(|bound| !bound.is_empty()).collect();
        let held: FxSet<_> = lists.iter().map(|bound| bound.as_ptr()).collect();
        assert_eq!((lists.len(), held.len(), found.swaps.tables.len()), (3, 2, tables), "{test}");
    }
}
