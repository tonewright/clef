// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Program, Source, Stmt};

#[test]
fn pool_ranges_wrap_indices_and_copy_overlaps_in_readable_order_or_skip_the_whole_line() {
    let program = Program::read("[PoolA]\npool_size = 5\n[PoolB]\npool_size = 3\n[Present]\n\
        PoolA[-1] = null\npost PoolA[1:2] = ref PoolA[0:1] unless_null\nPoolB[-1:0] = copy PoolA[4:5]\n\
        PoolKeyed[0:0] = PoolA[0:0]\nPoolA[0:1] = PoolB[0:2]\nPoolA[2:5] = PoolA[0:3]\nPoolB[1:2] = PoolB[1:2]\n\
        PoolB[0:3] = PoolA[0:3]\nPoolB[0:1] = PoolA[0:$index]\n[PoolKeyed]\npool_index_type = fifo\n");
    let named = |at: u32| program.index.bindings[at as usize].as_str();
    let body = &program.sections[program.index.sections["present"]].body;
    assert!(matches!(body.first(), Some(Stmt::Bind { to, from: Source::Null, .. }) if named(*to) == "poola[4]"));
    let moves: Vec<_> = body.iter().filter_map(|stmt| match *stmt {
        Stmt::Bind { to, from: Source::Binding(from), unless_null, post } => Some((named(to), named(from), unless_null, post)),
        _ => None,
    }).collect();
    assert_eq!(moves, [
        ("poola[2]", "poola[1]", true, true), ("poola[1]", "poola[0]", true, true),
        ("poolb[2]", "poola[4]", false, false), ("poolb[0]", "poola[0]", false, false),
        ("poolkeyed[#0]", "poola[0]", false, false),
    ]);
}

const POOLED: &str = "[Constants]
global $i = 0

[Present]
PoolSkeleton[$i] = copy PoolSkeletonRW[$i]
PoolSkeleton[$i] = copy vs-cb4

[TextureOverrideComponent0]
hash = aa
match_first_index = 0
vs-cb4 = ref PoolSkeleton[$i]
cs-t9 = ref PoolSkeleton[$i]
drawindexed = 3, 0, 0

[PoolSkeleton]
pool_size = 3

[PoolSkeletonRW]
pool_size = 3
";

#[test]
fn a_constant_buffer_bound_from_a_pool_slot_is_a_pool_bind_and_a_copy_into_a_pool_slot_from_another_is_kept() {
    let program = Program::read(POOLED);
    let named = |at: u32| program.index.bindings[at as usize].as_str();
    let binds = |section: &str| -> Vec<(&str, Source, &str)> {
        let body = &program.sections[program.index.sections[section]].body;
        body.iter()
            .filter_map(|stmt| match *stmt {
                Stmt::Bind { to, from: from @ (Source::Binding(at) | Source::Pool(at)), .. } => Some((named(to), from, named(at))),
                _ => None,
            })
            .collect()
    };
    let [(cb, Source::Pool(_), pool), (t9, Source::Binding(_), viewed)] = binds("textureoverridecomponent0")[..] else { panic!("{:?}", binds("textureoverridecomponent0")) };
    assert_eq!((cb, pool, t9, viewed), ("vs-cb4", "poolskeleton[$i]", "cs-t9", "poolskeleton[$i]"));
    let [(slot, Source::Binding(_), from)] = binds("present")[..] else { panic!("{:?}", binds("present")) };
    assert_eq!((slot, from), ("poolskeleton[$i]", "poolskeletonrw[$i]"));
}
