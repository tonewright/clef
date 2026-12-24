// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::Program;

const POOLED: &str = "namespace = Mods\\Moon

[Constants]
global $instance_id = 0
global $bare = 0
global $other = 0
global $mixed = 0
global $count = 0
global $raw = 0

[PoolParticles]
pool_size = 3
type = RWBuffer
format = R32G32B32A32_FLOAT
array = 41

[TextureOverrideMeshDataCB]
hash = 358d62cb
$instance_id = @vs-cb2
$other = $other + 1
$count = 1
$raw = vs-cb3
$mixed = @vs-cb3
if $mixed == 2
    $mixed = $other
endif

[CommandListParticles]
local $here = $instance_id
$bare = $here
cs-u5 = PoolParticles[$instance_id]
cs-t9 = ref PoolParticles[$bare]
vs-t116 = ref PoolParticles[$other]
vs-t117 = ref PoolParticles[$mixed]
vs-t118 = ref PoolParticles[0]
vs-t120 = ref PoolParticles[$count]
vs-t121 = ref PoolParticles[$raw]
vs-t119 = ref PoolMissing[$instance_id]
vs-t122 = ref PoolParticles[$PoolInstanceID[0]]
vs-t123 = ref PoolParticles[$PoolCounted[0]]

[TextureOverrideComponent0]
hash = aa
$PoolInstanceID[#PoolParticles[$instance_id]] = $instance_id
$PoolCounted[#PoolParticles[$instance_id]] = $count

[PoolInstanceID]
pool_size = 3

[PoolCounted]
pool_size = 3
";

#[test]
fn a_pool_slot_indexed_by_a_register_s_identity_a_copy_of_one_or_an_instance_pool_binds_as_the_pool_holding_itself_once_and_any_other_index_as_written() {
    let program = Program::read(POOLED);
    let bound = |name: &str| program.index.bindings.iter().any(|b| b == name);
    assert_eq!(program.index.bindings.iter().filter(|b| *b == "poolparticles").count(), 3, "{:?}", program.index.bindings);
    assert!(program.index.pooled.iter().any(|(written, pool)| written == "poolparticles[$bare]" && pool == "poolparticles"), "{:?}", program.index.pooled);
    assert!(program.index.pooled.iter().any(|(written, _)| written == "poolparticles[$poolinstanceid[0]]"), "{:?}", program.index.pooled);
    let mut read: Vec<u32> = Vec::new();
    crate::Stmt::each(&program.sections.iter().find(|section| section.name == "commandlistparticles").unwrap().body, &mut |stmt| {
        if let crate::Stmt::Bind { from: crate::Source::Binding(at) | crate::Source::Pool(at), .. } = stmt {
            read.extend((program.index.bindings[*at as usize] == "poolparticles").then_some(*at));
        }
    });
    read.dedup();
    assert_eq!(read.len(), 1, "{read:?}");
    for written in ["poolparticles[$other]", "poolparticles[$mixed]", "poolparticles[0]", "poolparticles[$count]", "poolparticles[$raw]", "poolmissing[$instance_id]", "poolparticles[$poolcounted[0]]"] {
        assert!(bound(written), "{written}: {:?}", program.index.bindings);
    }
    assert_eq!(["poolparticles", "poolparticles[$other]", "poolparticles[0]"].map(crate::holds_itself), [true, false, false]);
}

#[test]
fn a_resource_copied_into_a_pool_a_constant_buffer_reads_or_one_copied_into_it_is_kept_and_into_any_other_pool_is_not_run() {
    let ini = "[TextureOverrideComponent0]\nhash = aa\nPoolRead[0] = copy ResourceA\nvs-cb4 = ref PoolRead[0]\nPoolLent[0] = ref ResourceA\nPoolShown[0] = copy PoolLent[0]\nvs-cb3 = ref PoolShown[0]\nPoolKept[0] = copy ResourceA\nResourceKept = ref PoolKept[0]\n\n[ResourceA]\n[ResourceKept]\n[PoolRead]\npool_size = 3\n[PoolKept]\npool_size = 3\n[PoolLent]\npool_size = 3\n[PoolShown]\npool_size = 3\n";
    let program = Program::read(ini);
    let name = |at: &u32| program.index.bindings[*at as usize].clone();
    let mut binds: Vec<(String, String)> = Vec::new();
    crate::Stmt::each(&program.sections.iter().find(|section| section.name == "textureoverridecomponent0").unwrap().body, &mut |stmt| match stmt {
        crate::Stmt::Bind { to, from: crate::Source::Binding(at), .. } => binds.push((name(to), name(at))),
        crate::Stmt::Bind { to, from: crate::Source::Pool(at), .. } => binds.push((name(to), format!("pool {}", name(at)))),
        _ => {}
    });
    assert_eq!(binds, [("poolread[0]", "resourcea"), ("vs-cb4", "poolread[0]"), ("poollent[0]", "resourcea"), ("poolshown[0]", "poollent[0]"), ("vs-cb3", "pool poolshown[0]"), ("resourcekept", "poolkept[0]")].map(|(to, from)| (to.to_string(), from.to_string())));
}
