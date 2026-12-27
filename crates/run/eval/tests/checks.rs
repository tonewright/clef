// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::conditions::{line_of, run};
use crate::runs::{runs, said};

const PROBED: &str = r"
[Constants]
global $map = 0
global $seen = 0
global $ult = 0

[ResourceHair]
filename = hair.dds

[ResourceSaved]

[TextureOverrideHair]
hash = 11111111
match_first_index = 0
match_index_count = 30
$map = 0
checktextureoverride = ps-t0
if $map == 1
    ps-t0 = ref ResourceHair
endif
drawindexed = 30, 0, 0

[TextureOverrideCopied]
hash = 11111111
match_first_index = 30
match_index_count = 30
$map = 0
ResourceSaved = ref ps-t1
checktextureoverride = ResourceSaved
if $map == 1
    ps-t1 = ref ResourceHair
endif
drawindexed = 30, 30, 0

[TextureOverrideAfter]
hash = 11111111
match_first_index = 60
match_index_count = 30
checktextureoverride = ps-t2
if $seen == 1
    ps-t2 = ref ResourceHair
endif
drawindexed = 30, 60, 0

[TextureOverrideScoped]
hash = 11111111
match_first_index = 90
match_index_count = 30
$map = 0
checktextureoverride = ps-t3
if $map == 1
    ps-t3 = ref ResourceHair
endif
drawindexed = 30, 90, 0

[TextureOverrideUlt]
hash = 11111111
match_first_index = 120
match_index_count = 30
checktextureoverride = ps-t4
if $ult == 1
    ps-t4 = ref ResourceHair
endif
drawindexed = 30, 120, 0

[TextureOverrideFormed]
hash = 11111111
match_first_index = 150
match_index_count = 30
$map = 0
checktextureoverride = ps-t5
if $map == 1
    vs-t0 = null
else
    vs-t0 = ref ResourceHair
endif
drawindexed = 30, 150, 0

[TextureOverrideUltimate]
hash = cccccccc
$ult = 1

[Present]
post $ult = 0

[TextureOverrideDiffuse]
hash = aaaaaaaa
$map = 1
$seen = 1

[TextureOverrideOther]
hash = bbbbbbbb
match_first_index = 0
match_index_count = 30
$map = 1
";

fn held(entry: &str, draw: &str, slot: &str) -> Vec<String> {
    held_in(PROBED, entry, draw, slot)
}

pub(crate) fn held_in(source: &str, entry: &str, draw: &str, slot: &str) -> Vec<String> {
    let mut out: Vec<String> = runs(source, entry, draw).into_iter().map(|(_, bound)| bound.into_iter().find(|(at, _)| at == slot).map_or_else(|| String::from("game"), |(_, held)| held)).collect();
    out.dedup();
    out
}

fn swapped(entry: &str, draw: &str, slot: &str) -> Vec<Vec<(String, String)>> {
    swapped_in(PROBED, entry, draw, slot)
}

pub(crate) fn swapped_in(source: &str, entry: &str, draw: &str, slot: &str) -> Vec<Vec<(String, String)>> {
    let found = run(&[source]).remove(0);
    let at = found.slot(slot).unwrap();
    let tables = found.runs(found.entry(entry), line_of(source, draw)).into_iter().flat_map(|run| run.swaps.into_iter().filter(|(had, _)| *had == at));
    let spelled = |(_, table)| found.swap(table).map(|swap| swap.named.iter().map(|(hash, held)| (format!("{hash:08x}"), said(held))).chain([(String::from("otherwise"), said(&swap.otherwise))]).collect());
    tables.filter_map(spelled).collect()
}

fn table(rows: &[(&str, &str)]) -> Vec<Vec<(String, String)>> {
    vec![rows.iter().map(|&(hash, held)| (hash.to_string(), held.to_string())).collect()]
}

#[test]
fn a_check_runs_the_sections_its_texture_matches_and_its_slot_reads_as_their_table() {
    assert_eq!(held("textureoverridehair", "drawindexed = 30, 0, 0", "ps-t0"), ["game"]);
    assert_eq!(swapped("textureoverridehair", "drawindexed = 30, 0, 0", "ps-t0"), table(&[("aaaaaaaa", "resourcehair"), ("bbbbbbbb", "resourcehair"), ("cccccccc", "game"), ("otherwise", "game")]));
}

#[test]
fn a_check_of_a_copy_reads_the_slot_it_was_copied_from() {
    assert_eq!(swapped("textureoverridecopied", "drawindexed = 30, 30, 0", "ps-t1"), table(&[("aaaaaaaa", "resourcehair"), ("bbbbbbbb", "game"), ("cccccccc", "game"), ("otherwise", "game")]));
}

#[test]
fn a_flag_a_texture_latches_and_the_draw_never_sets_stays_detected() {
    assert_eq!(held("textureoverrideafter", "drawindexed = 30, 60, 0", "ps-t2"), ["game", "resourcehair"]);
}

#[test]
fn a_binding_no_identity_of_its_own_decides_holds_what_a_texture_none_names_gets() {
    assert_eq!(held("textureoverrideformed", "drawindexed = 30, 150, 0", "vs-t0"), ["resourcehair"]);
    let other = PROBED.replace("if $map == 1
    ps-t1 = ref ResourceHair", "if $map == 1
    ps-t6 = ref ResourceHair");
    let held: Vec<String> = runs(&other, "textureoverridecopied", "drawindexed = 30, 30, 0").into_iter().flat_map(|(_, bound)| bound.into_iter().filter(|(at, _)| at == "ps-t6").map(|(_, held)| held)).collect();
    assert_eq!(held, ["game"]);
}

#[test]
fn a_flag_present_resets_stays_detected() {
    assert_eq!(held("textureoverrideult", "drawindexed = 30, 120, 0", "ps-t4"), ["game", "resourcehair"]);
}

#[test]
fn a_section_scoped_to_another_part_is_not_run() {
    let scoped = PROBED.replace("[TextureOverrideDiffuse]\nhash = aaaaaaaa\n$map = 1\n$seen = 1\n", "");
    assert_eq!(crate::runs::runs(&scoped, "textureoverridescoped", "drawindexed = 30, 90, 0").len(), 1);
    assert!(crate::runs::runs(&scoped, "textureoverridescoped", "drawindexed = 30, 90, 0").iter().all(|(_, bound)| bound.iter().all(|(at, _)| at != "ps-t3")));
}

#[test]
fn a_check_whose_sections_set_only_this_splits_nothing() {
    let swaps = PROBED.replace("hash = aaaaaaaa\n$map = 1", "hash = aaaaaaaa\nthis = ResourceHair").replace("hash = bbbbbbbb\nmatch_first_index = 0\nmatch_index_count = 30\n$map = 1", "hash = bbbbbbbb\nthis = ResourceHair");
    assert_eq!(crate::runs::runs(&swaps, "textureoverridehair", "drawindexed = 30, 0, 0").len(), 1);
}

#[test]
fn a_section_matching_a_hash_the_ini_draws_names_no_texture() {
    let parted = PROBED.replace("[TextureOverrideDiffuse]", "[TextureOverrideHairSheets]\nhash = 11111111\nmatch_first_index = 0\nmatch_index_count = 30\n$map = 1\n\n[TextureOverrideDiffuse]");
    assert_eq!(xxmi_program::Program::read(&parted).checks.named(), xxmi_program::Program::read(PROBED).checks.named());
}

const DIFFUSE: &str = "hash = aaaaaaaa\n$map = 1\n$seen = 1\n";

fn with(diffuse: &str, more: &str) -> String {
    PROBED.replace(DIFFUSE, &format!("{DIFFUSE}{diffuse}")) + more
}

#[test]
fn a_checked_section_s_computed_values_binds_of_a_slot_and_nested_checks_enter_no_draw() {
    let computed = with("$calc = $map + 1\n", "\n[TextureOverrideComputed]\nhash = 11111111\nmatch_first_index = 180\nmatch_index_count = 30\n$calc = 0\ncheckTextureOverride = ps-t6\nif $calc == 2\n    ps-t6 = ref ResourceHair\nendif\ndrawindexed = 30, 180, 0\n").replace("global $ult = 0\n", "global $ult = 0\nglobal $calc = 0\n");
    assert!(swapped_in(&computed, "textureoverridecomputed", "drawindexed = 30, 180, 0", "ps-t6").is_empty());
    let bound = with("ps-t4 = ref ResourceHair\n", "\n[TextureOverrideBare]\nhash = 11111111\nmatch_first_index = 330\nmatch_index_count = 30\ncheckTextureOverride = ps-t4\ndrawindexed = 30, 330, 0\n");
    assert!(swapped_in(&bound, "textureoverridebare", "drawindexed = 30, 330, 0", "ps-t4").is_empty());
    let nested = PROBED.to_string() + "$map = 0\ncheckTextureOverride = ps-t1\n";
    assert_eq!(swapped_in(&nested, "textureoverridehair", "drawindexed = 30, 0, 0", "ps-t0"), table(&[("aaaaaaaa", "resourcehair"), ("bbbbbbbb", "game"), ("cccccccc", "game"), ("otherwise", "game")]));
    let framed = with("run = CommandList\\Framework\\Thing\n", "");
    assert!(runs(&framed, "textureoverridehair", r"run = CommandList\Framework\Thing").is_empty());
}

#[test]
fn what_a_check_s_identity_decides_is_unknown_once_its_entry_ends_and_nothing_else_is() {
    let later = "\n[ResourceOut]\n\n[TextureOverrideLater]\nhash = 11111111\nmatch_first_index = 240\nmatch_index_count = 30\nps-t8 = ref ResourceOut\nps-t9 = ref ResourceSaved\ndrawindexed = 30, 240, 0\n";
    let leaked = PROBED.replace("    ps-t0 = ref ResourceHair\nendif\ndrawindexed = 30, 0, 0", "    ps-t0 = ref ResourceHair\n    ResourceOut = ref ResourceHair\nendif\ndrawindexed = 30, 0, 0") + later;
    let at = |slot| held_in(&leaked, "textureoverridelater", "drawindexed = 30, 240, 0", slot);
    assert_eq!([at("ps-t8").contains(&String::from("unknown")), at("ps-t9").contains(&String::from("unknown"))], [true, false]);
}

#[test]
fn a_draw_a_check_s_identity_gates_is_drawn_and_a_null_is_no_table() {
    let gated = PROBED.to_string() + "\n[TextureOverrideGated]\nhash = 11111111\nmatch_first_index = 270\nmatch_index_count = 30\n$map = 0\ncheckTextureOverride = ps-t0\nif $map == 1\n    drawindexed = 30, 270, 0\nendif\n";
    assert!(!run(&[&gated])[0].at("textureoverridegated", line_of(&gated, "drawindexed = 30, 270, 0")).is_never());
    let nulled = PROBED.replace("    ps-t0 = ref ResourceHair\nendif\ndrawindexed = 30, 0, 0", "    ps-t0 = ref ResourceHair\nendif\nps-t9 = null\ndrawindexed = 30, 0, 0");
    assert_eq!(held_in(&nulled, "textureoverridehair", "drawindexed = 30, 0, 0", "ps-t9"), ["null"]);
}

#[test]
fn a_slot_whose_identity_decides_it_on_one_way_alone_is_a_table_there_only() {
    let flagged = PROBED.to_string() + "\n[TextureOverrideFlagged]\nhash = 11111111\nmatch_first_index = 300\nmatch_index_count = 30\n$map = 0\ncheckTextureOverride = ps-t7\nif $map == 1 && $ult == 1\n    ps-t7 = ref ResourceHair\nendif\ndrawindexed = 30, 300, 0\n";
    assert_eq!(swapped_in(&flagged, "textureoverrideflagged", "drawindexed = 30, 300, 0", "ps-t7"), table(&[("aaaaaaaa", "resourcehair"), ("bbbbbbbb", "game"), ("cccccccc", "game"), ("otherwise", "game")]));
}

fn deep(n: usize, last: &str) -> String {
    (1..n).map(|k| format!("\n[CommandListDeep{k}]\nrun = CommandListDeep{}\n", k + 1)).collect::<String>() + &format!("\n[CommandListDeep{n}]\n{last}\n")
}

#[test]
fn a_check_and_what_its_sections_run_stop_at_the_loader_s_depth() {
    let tabled = |source: &str| !swapped_in(source, "textureoverridehair", "drawindexed = 30, 0, 0", "ps-t0").is_empty();
    let reached = |n| {
        let called = PROBED.replace(DIFFUSE, "hash = aaaaaaaa\nrun = CommandListDeep1\n").replace("[TextureOverrideOther]\nhash = bbbbbbbb\nmatch_first_index = 0\nmatch_index_count = 30\n$map = 1\n", "") + &deep(n, "$map = 1");
        let probed = PROBED.replacen("checktextureoverride = ps-t0\n", "run = CommandListDeep1\n", 1) + &deep(n, "checktextureoverride = ps-t0");
        [tabled(&called), tabled(&probed)]
    };
    assert_eq!([reached(15), reached(16)], [[true, true], [false, false]]);
}

#[test]
fn of_a_shader_s_passes_the_one_whose_checks_swap_in_more_of_the_part_s_sheets_is_read() {
    let check = |slot: &str| format!("    $map = 0\n    checktextureoverride = {slot}\n    if $map == 1\n        {slot} = ref ResourceHair\n    endif\n");
    let passes = format!("{PROBED}\n[ShaderOverrideFace]\nhash = 28102185eb4bab31\nfilter_index = 1000\n\n[TextureOverridePassed]\nhash = 11111111\nmatch_first_index = 360\nmatch_index_count = 30\nif ps == 1000\n{}{}else\n    ps-t6 = ref ResourceHair\nendif\ndrawindexed = 30, 360, 0\n", check("ps-t4"), check("ps-t5"));
    assert_eq!(held_in(&passes, "textureoverridepassed", "drawindexed = 30, 360, 0", "ps-t6"), ["game"]);
    assert_eq!(swapped_in(&passes, "textureoverridepassed", "drawindexed = 30, 360, 0", "ps-t4"), table(&[("aaaaaaaa", "resourcehair"), ("bbbbbbbb", "game"), ("cccccccc", "game"), ("otherwise", "game")]));
}

pub(crate) const RAISED: &str = r"
[Constants]
global $drawing = 0
global $tail = 0

[ResourceHair]
filename = hair.dds

[ResourceTail]
filename = tail.dds

[ResourceSaved]

[TextureOverrideHair]
hash = 11111111
match_first_index = 0
match_index_count = 30
ResourceSaved = ref ps-t0
$drawing = 1
checktextureoverride = ps-t0
drawindexed = 30, 0, 0
$tail = 1
ps-t0 = ref ResourceSaved
checktextureoverride = ps-t0
drawindexed = 30, 30, 0
$tail = 0
$drawing = 0
ps-t0 = ref ResourceSaved
checktextureoverride = ps-t0
drawindexed = 30, 60, 0

[TextureOverrideDiffuse]
hash = aaaaaaaa
if $drawing
    if $tail
        this = ResourceTail
    else
        this = ResourceHair
    endif
endif
";

#[test]
fn a_swap_waiting_for_a_flag_its_draws_raise_and_lower_is_each_draws_own() {
    let at = |source: &str, draw: &str| swapped_in(source, "textureoverridehair", draw, "ps-t0");
    let worn = |sheet: &str| table(&[("aaaaaaaa", sheet), ("otherwise", "game")]);
    assert_eq!(["drawindexed = 30, 0, 0", "drawindexed = 30, 30, 0", "drawindexed = 30, 60, 0"].map(|draw| at(RAISED, draw)), [worn("resourcehair"), worn("resourcetail"), vec![]]);
    let listed = RAISED.replace("if $drawing\n", "if $drawing\n    run = CommandListSwap\nendif\n[CommandListSwap]\nif 1\n");
    assert_eq!(at(&listed, "drawindexed = 30, 30, 0"), worn("resourcetail"));
}

#[test]
fn a_swap_waiting_for_a_flag_kept_raised_reset_by_present_or_set_by_a_key_enters_no_draw() {
    let kept = RAISED.replace("$tail = 0\n$drawing = 0\n", "").replace("$tail = 1\n", "");
    let reset = RAISED.to_string() + "[Present]\npost $drawing = 0\npost $tail = 0\n";
    let keyed = RAISED.to_string() + "[KeyTail]\nkey = k\ntype = cycle\n$drawing = 0, 1\n$tail = 0, 1\n";
    for source in [kept, reset, keyed] {
        assert_eq!(xxmi_program::Program::read(&source).checks.named(), Vec::<u32>::new());
    }
}

#[test]
fn a_sheet_two_registers_textures_decide_is_its_own_registers_where_the_other_picks_but_one() {
    let staged = |more: &str| format!("[Constants]\nglobal $stage = 0\n[ResourceFace]\nfilename = face.dds\n[ResourceOther]\nfilename = other.dds\n[TextureOverrideFace]\nhash = 11111111\nmatch_first_index = 0\nmatch_index_count = 30\n$stage = 1\ncheckTextureOverride = ps-t0\ncheckTextureOverride = ps-t1\nif $stage == 9\nps-t5 = ref ResourceOther\nendif\ndrawindexed = 30, 0, 0\n$stage = 0\n[TextureOverrideMask]\nhash = aaaaaaaa\nif $stage == 1\n$stage = 2\nendif\n[TextureOverrideDiffuse]\nhash = bbbbbbbb\nif $stage == 2\nthis = ResourceFace\n{more}endif\n");
    let at = |more: &str| swapped_in(&staged(more), "textureoverrideface", "drawindexed = 30, 0, 0", "ps-t1");
    assert_eq!(at(""), table(&[("aaaaaaaa", "game"), ("bbbbbbbb", "resourceface"), ("otherwise", "game")]));
    let two = "elif $stage == 1\nthis = ResourceOther\n";
    assert_eq!(at(two), table(&[("aaaaaaaa", "game"), ("bbbbbbbb", "resourceother"), ("otherwise", "game")]));
    let three = staged("elif $stage == 3\nthis = ResourceOther\n") + "[TextureOverrideMore]\nhash = cccccccc\nif $stage == 1\n$stage = 3\nendif\n";
    assert_eq!(swapped_in(&three, "textureoverrideface", "drawindexed = 30, 0, 0", "ps-t1"), Vec::<Vec<(String, String)>>::new());
    let four = staged("").replace("$stage = 1\ncheckTextureOverride = ps-t0\n", "$stage = 1\n$more = 1\ncheckTextureOverride = ps-t0\ncheckTextureOverride = ps-t2\n").replace("global $stage = 0\n", "global $stage = 0\nglobal $more = 0\n").replace("$stage = 0\n[TextureOverrideMask]", "if $more == 9\nps-t5 = ref ResourceOther\nendif\n$stage = 0\n$more = 0\n[TextureOverrideMask]").replace("this = ResourceFace\n", "this = ResourceFace\nelif $more == 2\nthis = ResourceOther\n") + "[TextureOverrideMore]\nhash = cccccccc\nif $more == 1\n$more = 2\nendif\n";
    assert_eq!(swapped_in(&four, "textureoverrideface", "drawindexed = 30, 0, 0", "ps-t1"), Vec::<Vec<(String, String)>>::new());
}

#[test]
fn a_swap_a_draw_raises_a_flag_for_lands_on_a_texture_register_and_never_on_a_constant_buffer_checked_beside_it() {
    let both = RAISED.replace("checktextureoverride = ps-t0\n", "checktextureoverride = ps-t0\nchecktextureoverride = vs-cb4\n");
    assert_eq!(held_in(&both, "textureoverridehair", "drawindexed = 30, 0, 0", "vs-cb4"), ["game"]);
}

#[test]
fn a_copy_saved_past_a_swap_is_read_as_one_saved_where_nothing_was_swapped() {
    let layered = |checked: &str| format!("{RAISED}[ResourceLayer]\nfilename = layer.dds\n[ResourcePlain]\nfilename = plain.dds\n[TextureOverridePlain]\nhash = cccccccc\nthis = ResourcePlain\n[TextureOverrideCoat]\nhash = 11111111\nmatch_first_index = 30\nmatch_index_count = 30\n{checked}checktextureoverride = ps-t0\nResourceSaved = ref ps-t0\nif ResourceSaved === ResourcePlain\n    ps-t0 = ref ResourceLayer\nendif\ndrawindexed = 30, 90, 0\nps-t0 = ref ResourceSaved\ndrawindexed = 30, 120, 0\n$drawing = 0\n");
    let at = |checked: &str| held_in(&layered(checked), "textureoverridecoat", "drawindexed = 30, 90, 0", "ps-t0");
    assert_eq!([at(""), at("$drawing = 1\n")], [["resourcelayer"], ["resourcelayer"]]);
    assert_eq!(held_in(&layered("$drawing = 1\n"), "textureoverridecoat", "drawindexed = 30, 120, 0", "ps-t0"), ["game"]);
}
