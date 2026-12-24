// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Program, Source, Stmt};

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
