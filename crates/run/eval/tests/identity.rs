// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::fixture::LOADER;
use xxmi_eval::Conditions;
use xxmi_program::Program;
use xxmi_host::Scene;
use xxmi_kinds::{inputs, kinds};

const CACHED: &str = r"namespace = Mine
[TextureOverrideComponent0]
hash = aa
match_first_index = 0
ResourceSaved = ref ps-t0
if ResourceSaved !== ResourceCached
    cs-u2 = ref ResourceBaked
    run = CustomShaderBake
    ResourceCached = ref ResourceSaved
endif
ps-t0 = ref ResourceBaked
drawindexed = 3, 0, 0

[CustomShaderBake]
cs = Bake.hlsl
dispatch = 1, 1, 1

[ResourceSaved]
[ResourceCached]
[ResourceBaked]
type = Texture2D
format = R8G8B8A8_UNORM
width = 4
height = 4
";

fn found(mine: &str) -> Conditions {
    let programs = Program::read_beside(&[], &[("mine.ini", mine)]);
    let inputs = inputs(&kinds(&LOADER, &programs.iter().collect::<Vec<_>>()), &Scene::at_rest(&LOADER));
    xxmi_eval::load_set::read(&LOADER, &programs, &inputs, &Default::default()).found.remove(0)
}

fn ran(mine: &str) -> Vec<String> {
    let found = found(mine);
    found.computes(found.entry("TextureOverrideComponent0")).into_iter().map(|c| c.pass.to_string()).collect()
}

#[test]
fn a_test_of_two_resources_is_decided_by_what_each_holds_and_unknown_where_one_holds_what_the_game_bound() {
    for op in ["!==", "==="] {
        assert_eq!(ran(&CACHED.replace("!==", op)), ["customshaderbake"], "{op}");
    }
    assert!(ran(&CACHED.replace("!== ResourceCached", "=== null")).is_empty());
    let own = CACHED.replace("ResourceSaved = ref ps-t0\n", "").replace("    ResourceCached = ref ResourceSaved\n", "");
    assert!(ran(&own.replace("!==", "===")).is_empty());
    assert_eq!(ran(&own), ["customshaderbake"]);
    let copied = own.replace("if ResourceSaved", "ResourceCached = ref ResourceSaved\nif ResourceSaved");
    assert!(ran(&copied).is_empty());
    assert_eq!(ran(&copied.replace("!==", "===")), ["customshaderbake"]);
    let emptied = |op: &str| ran(&CACHED.replace("ResourceSaved = ref ps-t0", "ResourceSaved = null").replace("!== ResourceCached", &format!("{op} null")));
    assert_eq!((emptied("==="), emptied("!==")), (vec![String::from("customshaderbake")], Vec::new()));
    let unfilled = CACHED.replace("ResourceSaved = ref ps-t0", "if $k == 1\n    ResourceSaved = null\nendif").replace("!== ResourceCached", "=== null") + "[Constants]\nglobal persist $k = 0\n[KeyK]\nkey = k\ntype = cycle\n$k = 0, 1\n";
    let always = |mine: &str| {
        let found = found(mine);
        found.computes(found.entry("TextureOverrideComponent0")).iter().map(|c| c.ways.iter().all(|(when, _)| when.is_always())).collect::<Vec<_>>()
    };
    assert_eq!((always(&unfilled), ran(&unfilled.replace("=== null", "!== null"))), (vec![true], Vec::new()));
    assert_eq!(ran(&unfilled.replace("=== null", "!== null").replace("[ResourceSaved]", "[ResourceSaved]\nfilename = Saved.dds")), ["customshaderbake"]);
    let swapped = format!("{}[TextureOverrideSwapped]\nhash = 12345678\nthis = ResourceSwapped\n[ResourceSwapped]\nfilename = s.dds\n", CACHED.replace("ResourceSaved = ref ps-t0", "checktextureoverride = ps-t0\nResourceSaved = ref ps-t0"));
    assert!(ran(&swapped.replace("!== ResourceCached", "!== ResourceSwapped")).is_empty());
    assert_eq!(ran(&swapped), ["customshaderbake"]);
}


const CAPTURED: &str = r"namespace = Mine
[TextureOverrideComponent0]
hash = aa
match_first_index = 0
match_index_count = 3
ResourceNative = ref ps-t1
if @ps-t1 == @ResourceNative
    run = CustomShaderSame
endif
if @ps-t0 == @ResourceNative
    run = CustomShaderOther
endif
drawindexed = 3, 0, 0

[CustomShaderSame]
cs = Same.hlsl
dispatch = 1, 1, 1

[CustomShaderOther]
cs = Other.hlsl
dispatch = 1, 1, 1

[ResourceNative]
";

#[test]
fn a_register_tested_against_the_game_texture_saved_from_a_register_of_the_draw_holds_where_the_registers_are_one() {
    assert_eq!(ran(CAPTURED), ["customshadersame"]);
    assert_eq!(ran(&CAPTURED.replace(" == @", " != @")), ["customshaderother"]);
    assert_eq!(ran(&CAPTURED.replace(" == @", " === @")), ["customshadersame"]);
    assert_eq!(ran(&CAPTURED.replace("match_first_index = 0\nmatch_index_count = 3\n", "")), ["customshadersame", "customshaderother"]);
}

const ROUTED: &str = r"
[Constants]
global $role0 = 0
global $role3 = 0
global $id1 = 0
global $id3 = 0
global $probe = 0
global $object_detected = 0

[ResourceDiffuse]
filename = d.dds

[ResourceNormal]
filename = n.dds

[ResourceBlack]
filename = black.dds

[ResourceCloth]
filename = cloth.dds

[ResourceSpare]

[TextureOverrideDiffuse]
hash = aaaaaaaa
if $object_detected
    this = ResourceDiffuse
endif

[TextureOverrideNormal]
hash = bbbbbbbb
if $object_detected
    this = ResourceNormal
endif

[TextureOverrideBody]
hash = 11111111
match_first_index = 0
match_index_count = 60
$object_detected = 1
checktextureoverride = ps-t0
checktextureoverride = ps-t3
drawindexed = 30, 0, 0
ResourceSpare = ref ps-t120
ps-t120 = ref ResourceDiffuse
$id1 = @ps-t120
ps-t120 = ref ResourceNormal
$id3 = @ps-t120
ps-t120 = ref ResourceSpare
$role0 = 0
$probe = @ps-t0
if $id1 !== 0 && $probe === $id1
    $role0 = 1
else if $id3 !== 0 && $probe === $id3
    $role0 = 3
endif
$role3 = 0
$probe = @ps-t3
if $id1 !== 0 && $probe === $id1
    $role3 = 1
else if $id3 !== 0 && $probe === $id3
    $role3 = 3
endif
if $role0 == 1
    ps-t0 = ref ResourceBlack
else if $role0 == 3
    ps-t0 = ref ResourceCloth
endif
if $role3 == 1
    ps-t3 = ref ResourceBlack
else if $role3 == 3
    ps-t3 = ref ResourceCloth
endif
drawindexed = 30, 30, 0
";

fn routed(source: &str, slot: &str) -> Vec<Vec<(String, String)>> {
    crate::checks::swapped_in(source, "textureoverridebody", "drawindexed = 30, 30, 0", slot)
}

fn table(cloth: &str) -> Vec<Vec<(String, String)>> {
    vec![[("aaaaaaaa", "resourceblack"), ("bbbbbbbb", cloth), ("otherwise", "game")].iter().map(|&(hash, held)| (hash.to_string(), held.to_string())).collect()]
}

#[test]
fn a_variable_written_only_with_a_binding_s_identity_holds_what_the_binding_held_then() {
    assert_eq!([routed(ROUTED, "ps-t0"), routed(ROUTED, "ps-t3")], [table("resourcecloth"), table("resourcecloth")]);
    let counted = ROUTED.replace("$role0 = 0\n$probe = @ps-t0", "$role0 = 0\n$probe = @ps-t0\n$id1 = $id1 + 1");
    let numbered = ROUTED.replacen("if $id1 !== 0 && $probe === $id1", "if $id1 == 3 && $probe === $id1", 1);
    for read in [counted, numbered] {
        assert!(routed(&read, "ps-t0").is_empty());
        assert_eq!(crate::checks::held_in(&read, "textureoverridebody", "drawindexed = 30, 30, 0", "ps-t0"), ["unknown"]);
    }
}

#[test]
fn the_game_s_texture_is_a_resource_of_the_mod_s_only_where_a_check_s_hash_swaps_that_in() {
    let direct = ROUTED.replace("$probe = @ps-t0\nif $id1 !== 0 && $probe === $id1", "if @ps-t0 === @ResourceDiffuse").replacen("else if $id3 !== 0 && $probe === $id3", "else if @ps-t0 == @ResourceNormal", 1);
    assert_eq!(routed(&direct, "ps-t0"), table("resourcecloth"));
    let unchecked = direct.replace("checktextureoverride = ps-t0\n", "");
    assert_eq!(crate::checks::held_in(&unchecked, "textureoverridebody", "drawindexed = 30, 30, 0", "ps-t0"), ["unknown"]);
}

#[test]
fn a_conditional_capture_can_leave_the_cache_empty_on_the_next_draw() {
    let source = r"[TextureOverrideBody]
hash = 12345678
match_first_index = 0
match_index_count = 3
if ps-t3->format == 99
    ResourceCache = ref ps-t3
endif
if ResourceCache !== null
    drawindexed = 3, 0, 0
else
    drawindexed = 3, 3, 0
endif
if ResourceCache !== null
    ResourceCache = null
endif
[ResourceCache]
";
    for clear in ["", "ResourceCache = null\n"] {
        let source = source.replace("if ps-t3", &format!("{clear}if ps-t3"));
        for (test, expected) in [("ps-t3->format == 99", [true, true]), ("1", [true, false]), ("0", [false, true])] {
            let text = source.replace("ps-t3->format == 99", test);
            let found = crate::conditions::run(&[&text]);
            let reached = |line| !found[0].at("TextureOverrideBody", crate::conditions::line_of(&text, line)).is_never();
            assert_eq!([reached("drawindexed = 3, 0, 0"), reached("drawindexed = 3, 3, 0")], expected, "{text}");
        }
    }
}

#[test]
fn an_unknown_choice_between_two_filled_buffers_does_not_make_the_buffer_empty() {
    let source = CACHED.replace("ResourceSaved = ref ps-t0", "if ps-t3->format == 99\n    ResourceSaved = ref ResourceA\nelse\n    ResourceSaved = ref ResourceB\nendif")
        .replace("!== ResourceCached", "=== null") + "[ResourceA]\nfilename = a.buf\n[ResourceB]\nfilename = b.buf\n";
    assert!(ran(&source).is_empty());
    assert_eq!(ran(&source.replace("=== null", "!== null")), ["customshaderbake"]);
}
