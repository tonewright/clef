// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeMap, BTreeSet};

use xxmi_frameworks::WWMI;

use super::*;

fn beside(inis: Vec<Ini>, read: &str) -> Vec<String> {
    let gathered = Gathered::of(&WWMI, inis);
    let read = gathered.place(read).expect("an ini of the mod");
    gathered.around(&[read]).into_iter().map(|at| gathered.inis()[at].path.clone()).collect()
}

fn around(files: &[(&str, &str)], read: &str) -> Vec<String> {
    beside(files.iter().map(|(path, text)| Ini::own(*path, text)).collect(), read)
}

#[test]
fn a_folder_is_read_beside_the_inis_writing_into_a_namespace_it_declares_or_reads_and_those_computing_what_it_reads_or_holding_a_list_it_runs_or_dressing_a_draw_it_claims_in_the_order_the_loader_loads_them() {
    let ring = "namespace = Ring\n[Constants]\nglobal persist $ultactive = 0\n[Present]\n$ultactive = 1\n";
    let wing = "namespace = Wing\n[Constants]\nglobal persist $open = 0\n[Present]\n$\\Wing\\open = 1\n";
    let menu = "namespace = Menu\n[Present]\n$\\Body\\outfit = 1\n";
    let other = "namespace = Other\n[Constants]\nglobal $x = 0\n";
    let tex = "[Present]\n$\\Other\\x = 1\n";
    let lists = "namespace = Lists\n[CommandListPart]\ndrawindexed = 3, 0, 0\n";
    let keys = "namespace = Lists\n[Constants]\nglobal persist $arm = 0\n";
    let dress = "[TextureOverrideBodySheets]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 3\nps-t0 = ResourceSheet\n[ResourceSheet]\nfilename = sheet.dds\n";
    let drawing = "[TextureOverrideBodyToo]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 3\ndrawindexed = 3, 0, 0\n";
    let body = "namespace = Body\n[Constants]\nglobal persist $outfit = 0\n[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 3\nif $\\Ring\\ultactive == 1 && $\\Wing\\open == 1 && $\\Other\\x == 0\n    drawindexed = 3, 0, 0\nendif\nrun = CommandList\\Lists\\Part\n";
    assert_eq!(around(&[(r"Mods\A\ring.ini", ring), (r"Mods\A\menu.ini", menu), (r"Mods\A\other.ini", other), (r"Mods\A\tex.ini", tex), (r"Mods\A\wing.ini", wing), (r"Mods\A\keys.ini", keys), (r"Mods\A\lists\lists.ini", lists), (r"Mods\A\sheets\dress.ini", dress), (r"Mods\A\too\too.ini", drawing), (r"Mods\A\body\mod.ini", body)], r"Mods\A\body\mod.ini"), [r"Mods\A\keys.ini", r"Mods\A\menu.ini", r"Mods\A\ring.ini", r"Mods\A\tex.ini", r"Mods\A\wing.ini", r"Mods\A\lists\lists.ini", r"Mods\A\sheets\dress.ini"]);
}

#[test]
fn a_folder_is_read_beside_the_inis_holding_a_list_or_a_resource_it_reaches_and_filling_one_until_none_is_left_but_not_through_the_frameworks_names_or_anothers_variables() {
    let body = "namespace = Body\n[TextureOverrideComponent0]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 3\nResource\\WWMIv1\\ModName = ref ResourceName\nrun = CommandList\\Draw\\Body\n[ResourceName]\n[CommandListShared]\n";
    let draw = "namespace = Draw\n[CommandListBody]\nif $\\Menu\\on == 1\n    ps-t3 = Resource\\Images\\Tinted\nendif\ndrawindexed = 3, 0, 0\n";
    let images = "namespace = Images\n[ResourceSkin]\nfilename = skin.dds\n[ResourceTinted]\n";
    let main = "namespace = Main\n[Present]\nrun = CommandList\\Init\\Fill\n";
    let init = "namespace = Init\n[CommandListFill]\nResource\\Images\\Tinted = copy Resource\\Images\\Skin\n";
    let menu = "namespace = Menu\n[Constants]\nglobal $on = 0\n[Present]\n$on = $\\Hair\\shown\n";
    let hair = "namespace = Hair\n[Constants]\nglobal $shown = 0\n[TextureOverrideHair]\nhash = bb\n$shown = 1\nResource\\WWMIv1\\ModName = ref ResourceName\nrun = CommandList\\Body\\Shared\n[ResourceName]\n";
    let files = [(r"Mods\A\body\mod.ini", body), (r"Mods\A\k\draw.ini", draw), (r"Mods\A\k\images.ini", images), (r"Mods\A\k\main.ini", main), (r"Mods\A\k\init.ini", init), (r"Mods\A\k\menu.ini", menu), (r"Mods\A\hair\mod.ini", hair)];
    assert_eq!(around(&files, r"Mods\A\body\mod.ini"), [r"Mods\A\k\draw.ini", r"Mods\A\k\images.ini", r"Mods\A\k\init.ini", r"Mods\A\k\main.ini"]);
}

#[test]
fn a_folder_is_read_beside_the_inis_of_its_own_namespace_holding_the_lists_and_resources_it_reaches_until_none_is_left_and_the_globals_it_names() {
    let kat = "namespace = Pool\n[Constants]\nglobal $mod_enabled = 0\n[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 0\nmatch_index_count = 3\nif $mod_enabled && $swimsuit\n    run = CommandListDrawComp3\nendif\nrun = CommandList\\Pool\\Extra\n";
    let draw = "namespace = Pool\n[CommandListDrawComp3]\nif $later && $rest\n    ps-t3 = ResourceBody\nendif\ndrawindexed = 3, 0, 0\n";
    let rest = "namespace = Pool\n[Constants]\nglobal persist $rest = 1\n";
    let extra = "namespace = Pool\n[CommandListExtra]\n";
    let consts = "namespace = Pool\n[Constants]\nglobal persist $swimsuit = 0\n";
    let later = "namespace = Pool\n[Constants]\nglobal persist $later = 0\n[KeyLater]\nkey = 1\n$later = 0,1\n";
    let resources = "namespace = Pool\n[ResourceBody]\nfilename = Body.dds\n";
    let again = "namespace = Pool\n[Constants]\nglobal $mod_enabled = 0\n";
    let other = "namespace = Other\n[CommandListDrawComp3]\n";
    let files = [(r"Mods\A\KAT.ini", kat), (r"Mods\A\Main\Draw.ini", draw), (r"Mods\A\Main\Extra.ini", extra), (r"Mods\A\Main\Const.ini", consts), (r"Mods\A\Main\Later.ini", later), (r"Mods\A\Main\Rest.ini", rest),(r"Mods\A\Main\Resources.ini", resources), (r"Mods\A\Main\Again.ini", again), (r"Mods\A\Other\other.ini", other)];
    assert_eq!(around(&files, r"Mods\A\KAT.ini"), [r"Mods\A\Main\Const.ini", r"Mods\A\Main\Draw.ini", r"Mods\A\Main\Extra.ini", r"Mods\A\Main\Resources.ini", r"Mods\A\Main\Rest.ini"]);
}

#[test]
fn a_mod_sharing_a_namespace_with_its_pack_reads_the_ini_declaring_what_it_names_and_no_other_and_wants_what_that_one_uses() {
    let mine = "namespace = Main\n[CommandListDraw]\nib = Resource\\Main\\Index\n";
    let holds = "namespace = Main\n[ResourceIndex]\nfilename = I.buf\n";
    let other = "namespace = Main\n[ResourceOther]\nfilename = O.buf\n";
    let inis = || vec![Ini::own(r"Mods\p\a\m.ini", mine), Ini::lent(r"Mods\p\b\h.ini", holds), Ini::lent(r"Mods\p\b\o.ini", other)];
    assert_eq!(beside(inis(), r"Mods\p\a\m.ini"), [r"Mods\p\b\h.ini"]);
    let wants = |inis: Vec<Ini>| Gathered::of(&WWMI, inis).wants();
    assert_eq!([wants(inis()[..1].to_vec()), wants(inis())], [BTreeMap::from([(String::from("main"), Wanted { used: true, ..Wanted::default() })]), BTreeMap::new()]);
    let through = "namespace = Main\n[ResourceIndex]\nfilename = I.buf\n[CommandListOn]\nps-t0 = Resource\\Sheets\\Skin\n";
    let chained = wants(vec![Ini::own(r"Mods\p\a\m.ini", mine), Ini::lent(r"Mods\p\b\h.ini", through)]);
    assert_eq!(chained.into_keys().collect::<Vec<_>>(), ["sheets"]);
}

#[test]
fn a_mod_wants_the_namespaces_it_names_that_nothing_declares_and_what_a_host_states_of_one_answers_it() {
    let mine = "namespace = mine\n[Constants]\nglobal $x = 0\n[Present]\nif $\\someone\\Master\\swapvar == 1 && $\\mine\\x == 0 && $\\WWMIv1\\vg_count == 0\nendif\n; $\\commented\\out = 1\n$x = $\\someone\\master\\other\nrun = CommandList\\Head\\Bind\n";
    let own = || Ini::own(r"Mods\A\mod.ini", mine);
    let names = |of: &[&str]| of.iter().map(|name| name.to_string()).collect::<BTreeSet<_>>();
    let want = |variables: &[&str], used: bool| Wanted { variables: names(variables), used };
    let alone = BTreeMap::from([(String::from("head"), want(&[], true)), (String::from(r"someone\master"), want(&["other", "swapvar"], false))]);
    assert_eq!([Gathered::of(&WWMI, vec![own()]).wants(), wanted(&WWMI, &[own()]).unwrap()], [alone.clone(), alone]);
    let stated = Gathered::of(&WWMI, vec![own(), Ini::stating(r"someone\master", ["other", "swapvar"])]);
    assert_eq!(stated.wants().into_keys().collect::<Vec<_>>(), ["head"]);
}

#[test]
fn a_namespace_a_lent_ini_and_the_mod_both_declare_is_the_mod_s() {
    let theirs = |mine: &str| Gathered::of(&WWMI, vec![Ini::own(r"Mods\a\m.ini", mine), Ini::lent(r"Mods\b\h.ini", "namespace = Pack\n[Constants]\nglobal $colour = 0\n")]).theirs();
    assert_eq!([theirs("[Constants]\n"), theirs("namespace = Pack\n[Constants]\n")], [BTreeSet::from([String::from("pack")]), BTreeSet::new()]);
}

#[test]
fn inis_whose_names_differ_only_by_case_are_each_found_by_their_own_and_one_by_any_other() {
    let gathered = Gathered::open(&WWMI, vec![Ini::own(r"Mods\a\Mod.ini", "[ResourceA]\n"), Ini::own(r"Mods\a\mod.ini", "[ResourceB]\n")]).unwrap();
    let text = |path: &str| gathered.place(path).map(|at| gathered.inis()[at].text.as_str());
    assert_eq!([text(r"Mods\a\Mod.ini"), text(r"Mods\a\mod.ini"), text(r"Mods\b\mod.ini")], [Some("[ResourceA]\n"), Some("[ResourceB]\n"), None]);
    assert!(text(r"Mods\a\MOD.ini").is_some());
}

#[test]
fn a_lent_ini_that_asks_for_too_much_is_read_for_the_variables_it_declares_and_said_and_one_of_the_mods_own_leaves_nothing_to_read() {
    let long = |start: &str| format!("namespace = Pack\n{start}{}\n", "1 + ".repeat(LINE / 4) + "1");
    let itself = format!("namespace = Pack\n[CommandListX]\n{}", "run = CommandListX\n".repeat(4));
    let left = |ini: Ini| Gathered::open(&WWMI, vec![Ini::own(r"Mods\p\a.ini", "[ResourceA]\nfilename = \\pack\\x\n"), ini]).map(|gathered| (gathered.cut().len(), gathered.wants().len()));
    let lent = |text: &str| left(Ini::lent(r"Mods\q\b.ini", text));
    let declares = |text: &str| text.replacen("Pack\n", "Pack\n[Constants]\nglobal $x = 0\nglobal $y = 2\n", 1);
    assert_eq!([&itself, &long("$x = "), &long("; "), "namespace = Pack\n"].map(lent), [Some((1, 0)), Some((1, 0)), Some((0, 0)), Some((0, 0))]);
    let read = Gathered::open(&WWMI, vec![Ini::lent(r"Mods\q\b.ini", &declares(&itself))]).unwrap();
    assert_eq!(read.inis()[0].text, "namespace = Pack\n[Constants]\nglobal $x = 0\nglobal $y = 2\n");
    let spelled = format!("persist global $x = 0\n[ Constants ]\nlocked global $y = 2\ng $z\nglobal persist $w = {}1\n[CommandListX]\n{}", "1 + ".repeat(LINE / 4), "run = CommandListX\n".repeat(4));
    let read = Gathered::open(&WWMI, vec![Ini::lent(r"Mods\q\b.ini", &spelled)]).unwrap();
    assert_eq!(read.inis()[0].text, "[Constants]\nglobal $y = 2\nglobal $z\nglobal persist $w\n");
    let own = |text: &str| left(Ini::own(r"Mods\p\b.ini", text));
    assert_eq!([own(&itself), own(&long("$x = ")), own(&long("; "))], [None, None, Some((0, 0))]);
    let wants = |ini: Ini| wanted(&WWMI, &[Ini::own(r"Mods\p\a.ini", "[Present]\nrun = CommandList\\Pack\\X\n"), ini]).map(|wants| wants.len());
    assert_eq!([wants(Ini::lent(r"Mods\q\b.ini", &long("$x = "))), wants(Ini::own(r"Mods\p\b.ini", &long("$x = ")))], [Some(0), None]);
}

#[test]
fn appended_files_match_fresh_reads_including_late_resource_requests() {
    let files = [
        Ini::own("a.ini", "[Present]\n$x = $\\b\\y\nrun = CommandList\\b\\draw\nps-t1 = Resource\\b\\coat"),
        Ini::lent("b.ini", "namespace=b\n[ResourceHat]\n[Present]\n$x = $\\z\\v\nrun = CommandList\\c\\put"),
        Ini::lent("c.ini", "namespace=c\n[CommandListPut]\nps-t2=Resource\\b\\hat"),
        Ini::lent("d.ini", "namespace=b\n[ResourceCoat]\n"),
    ];
    let mut needs = Needs::new(&Framework::NONE);
    for (i, ini) in files.iter().enumerate() {
        assert_eq!(needs.add(std::slice::from_ref(ini)), wanted(&Framework::NONE, &files[..=i]).as_ref());
    }
    assert!(needs.add(&[Ini::own("bad.ini", &"x".repeat(70000))]).is_none());
    assert!(needs.add(&[]).unwrap().is_empty());
}
