// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::{fixture::LOADER, Does, Framework, Library, List};
use xxmi_eval::{Binding, Conditions};
use xxmi_host::{Host, Scene};
use xxmi_program::{Program, Role};
use xxmi_kinds::{inputs, kinds};
use xxmi_syntax::{link::{File, LoadSet, Registry}, Document, Origin};

use crate::conditions::{line_of, run_under};

const DIFFUSE: Role = Role::new("diffuse");
const NORMAL: Role = Role::new("normalmap");

const SHEETED: Framework = Framework {
    libraries: &[Library {
        namespace: "sheets",
        slot: None,
        spellings: &[("diffuse", DIFFUSE), ("normalmap", NORMAL)],
        lists: &[
            List { name: "settextures", sets: &[DIFFUSE, NORMAL], at: &[60, 61], reads: &[], numbers: &[], does: Does::Binds },
            List { name: "clear", sets: &[DIFFUSE, NORMAL], at: &[60, 61], reads: &[], numbers: &[], does: Does::Ends },
        ],
    }],
    ..LOADER
};

fn held(found: &Conditions, runs: Vec<xxmi_eval::Run<'_>>, slot: &str) -> Option<String> {
    let said = |held: &Binding| match held {
        Binding::Resource(name) => name.to_string(),
        other => format!("{other:?}"),
    };
    let run = runs.first()?;
    run.bound.iter().find(|(at, _)| found.named(*at) == Some(slot)).map(|(_, held)| said(held))
}

#[test]
fn a_register_bound_after_a_list_set_its_role_is_the_role_held_from_there_and_another_register_changes_nothing() {
    let source = r"
[TextureOverrideComponent0]
hash = 12345678
Resource\Sheets\Diffuse = ref ResourceBody
Resource\Sheets\Normalmap = ref ResourceBodyN
run = CommandList\Sheets\SetTextures
drawindexed = 1, 0, 0
ps-t61 = ref ResourceHeelN
drawindexed = 2, 0, 0
ps-t60 = ref ResourceHeel
drawindexed = 3, 0, 0
ps-t99 = ref ResourceOther
drawindexed = 4, 0, 0
run = CommandList\Sheets\Other

[ResourceBody]
[ResourceBodyN]
[ResourceHeel]
[ResourceHeelN]
[ResourceOther]
";
    let found = run_under(&SHEETED, &[source]).remove(0);
    let at = |draw: &str, slot: &str| held(&found, found.runs(found.entry("TextureOverrideComponent0"), line_of(source, draw)), slot);
    let both = |draw: &str| (at(draw, r"sheets\diffuse"), at(draw, r"sheets\normalmap"));
    let said = |a: &str, b: &str| (Some(a.to_string()), Some(b.to_string()));
    assert_eq!(both("drawindexed = 1, 0, 0"), said("resourcebody", "resourcebodyn"));
    assert_eq!(both("drawindexed = 2, 0, 0"), said("resourcebody", "resourceheeln"));
    assert_eq!(both("drawindexed = 3, 0, 0"), said("resourceheel", "resourceheeln"));
    assert_eq!(both("drawindexed = 4, 0, 0"), said("resourceheel", "resourceheeln"));
    let at = |text: &str| found.runs(found.entry("TextureOverrideComponent0"), line_of(source, text)).len();
    assert_eq!((at(r"run = CommandList\Sheets\SetTextures"), at(r"run = CommandList\Sheets\Other")), (0, 1), "a list that sets roles is no run of its own");
    let roles: Vec<_> = found.sheet_roles().into_iter().flatten().collect();
    assert_eq!(roles, [("sheets", "diffuse", r"resource\sheets\diffuse"), ("sheets", "normalmap", r"resource\sheets\normalmap")]);
}

#[test]
fn a_list_run_again_binds_only_the_roles_set_since_it_last_ran() {
    let source = r"
[TextureOverrideComponent0]
hash = 12345678
Resource\Sheets\Diffuse = ref ResourceBody
Resource\Sheets\Normalmap = ref ResourceBodyN
run = CommandList\Sheets\SetTextures
drawindexed = 1, 0, 0
Resource\Sheets\Diffuse = ref ResourceHeel
run = CommandList\Sheets\SetTextures
drawindexed = 2, 0, 0
run = CommandList\Sheets\SetTextures
drawindexed = 3, 0, 0

[ResourceBody]
[ResourceBodyN]
[ResourceHeel]
";
    let found = run_under(&SHEETED, &[source]).remove(0);
    let at = |draw: &str, slot: &str| held(&found, found.runs(found.entry("TextureOverrideComponent0"), line_of(source, draw)), slot);
    let both = |draw: &str| (at(draw, r"sheets\diffuse"), at(draw, r"sheets\normalmap"));
    let said = |a: &str, b: &str| (Some(a.to_string()), Some(b.to_string()));
    assert_eq!(both("drawindexed = 1, 0, 0"), said("resourcebody", "resourcebodyn"));
    assert_eq!(both("drawindexed = 2, 0, 0"), said("resourceheel", "Null"));
    assert_eq!(both("drawindexed = 3, 0, 0"), said("Null", "Null"));
}

#[test]
fn a_list_that_ends_its_roles_leaves_the_draws_after_it_holding_none_until_a_register_binds_one_again() {
    let source = r"
[TextureOverrideComponent0]
hash = 12345678
Resource\Sheets\Diffuse = ref ResourceBody
Resource\Sheets\Normalmap = ref ResourceBodyN
run = CommandList\Sheets\SetTextures
ps-t5 = ref ResourceBody
ps-t60 = ref ResourceBody
drawindexed = 1, 0, 0
run = CommandList\Sheets\Clear
drawindexed = 2, 0, 0
ps-t61 = ref ResourceHeelN
drawindexed = 3, 0, 0

[ResourceBody]
[ResourceBodyN]
[ResourceHeelN]
";
    let found = run_under(&SHEETED, &[source]).remove(0);
    let at = |draw: &str, slot: &str| held(&found, found.runs(found.entry("TextureOverrideComponent0"), line_of(source, draw)), slot);
    let both = |draw: &str| (at(draw, r"sheets\diffuse"), at(draw, r"sheets\normalmap"));
    let said = |a: &str, b: &str| (Some(a.to_string()), Some(b.to_string()));
    assert_eq!(both("drawindexed = 1, 0, 0"), said("resourcebody", "resourcebodyn"));
    assert_eq!(both("drawindexed = 2, 0, 0"), said("Null", "Null"));
    assert_eq!(both("drawindexed = 3, 0, 0"), said("Null", "resourceheeln"));
    assert_eq!((at("drawindexed = 2, 0, 0", "ps-t60"), at("drawindexed = 2, 0, 0", "ps-t5")), said("Null", "resourcebody"));
}

#[test]
fn a_role_is_left_at_the_register_a_list_that_binds_it_names_and_never_by_a_list_that_ends_it() {
    const ENDING: Framework = Framework {
        libraries: &[Library {
            namespace: "sheets",
            slot: None,
            spellings: &[("diffuse", DIFFUSE), ("normalmap", NORMAL)],
            lists: &[
                List { name: "settextures", sets: &[DIFFUSE, NORMAL], at: &[60, 61], reads: &[], numbers: &[], does: Does::Binds },
                List { name: "clear", sets: &[DIFFUSE], at: &[62], reads: &[], numbers: &[], does: Does::Ends },
            ],
        }],
        ..LOADER
    };
    let left = [(DIFFUSE, 60), (NORMAL, 61), (DIFFUSE, 61), (NORMAL, 60), (DIFFUSE, 62)].map(|(role, at)| ENDING.leaves_at(role, at));
    assert_eq!(left, [true, true, false, false, false]);
}

const GLOW: Role = Role::new("glow");

const READING: Framework = Framework {
    libraries: &[Library {
        namespace: "sheets",
        slot: None,
        spellings: &[],
        lists: &[
            List { name: "run", sets: &[GLOW], at: &[], reads: &[(17, GLOW)], numbers: &[], does: Does::Cuts(GLOW) },
            List { name: "settextures", sets: &[DIFFUSE], at: &[60], reads: &[], numbers: &[], does: Does::Binds },
        ],
    }],
    ..LOADER
};

#[test]
fn a_register_a_list_reads_is_its_role_only_in_a_draw_that_runs_that_list() {
    let host = Scene::at_rest(&READING);
    let passes = [(r"commandlist\sheets\run", 17), (r"commandlist\sheets\run", 18), (r"commandlist\sheets\settextures", 17), (r"commandlist\other\run", 17)];
    assert_eq!(passes.map(|(pass, at)| host.framework().sheet(pass, at)), [Some(GLOW), None, None, None]);
}

#[test]
fn a_role_a_list_reads_at_a_register_of_its_own_is_read_elsewhere_than_any_other() {
    let elsewhere = [(GLOW, 3), (GLOW, 17), (DIFFUSE, 3)].map(|(role, at)| READING.reads_elsewhere(role, at));
    assert_eq!(elsewhere, [true, false, false]);
}

fn library() -> Registry {
    let source = "namespace = Sheets\n[ResourceDiffuse]\n[ResourceNormalmap]\n[CommandListSetTextures]\n";
    let file = File { path: String::from("sheets.ini"), document: Document::parse(source.as_bytes(), Origin::Included), origin: Origin::Included };
    Registry::of(&LoadSet::new(vec![file]))
}

const AWAY_MINE: &str = r"
namespace = Mine
[TextureOverrideComponent0]
hash = 12345678
Resource\Sheets\Diffuse = ref ResourceOwn
run = CommandList\Sheets\SetTextures
drawindexed = 8, 0, 0
run = CommandList\Theirs\Wear
drawindexed = 9, 0, 0
Resource\Sheets\Diffuse = ref ResourceOwn
run = CommandList\Theirs\Name
run = CommandList\Bare\Set
drawindexed = 10, 0, 0
run = CommandList\Theirs\Other
run = CommandList\Sheets\SetTextures
drawindexed = 11, 0, 0

[ResourceOwn]
";

const AWAY_BARE: &str = "namespace = Bare\n[CommandListSet]\nrun = CommandList\\Sheets\\SetTextures\n";

const AWAY_THEIRS: &str = r"
namespace = Theirs
[CommandListWear]
Resource\Sheets\Diffuse = ref ResourceCloth
Resource\Sheets\Normalmap = ref ResourceClothN
run = CommandList\Sheets\SetTextures
drawindexed = 1, 0, 0
ps-t61 = ref ResourceHeelN
drawindexed = 2, 0, 0
ps-t60 = ref ResourceHeel
drawindexed = 3, 0, 0

[CommandListName]
Resource\Sheets\Normalmap = ref ResourceClothN

[CommandListOther]
Resource\Sheets\Normalmap = ref ResourceHeelN

[ResourceCloth]
[ResourceClothN]
[ResourceHeel]
[ResourceHeelN]
";

#[test]
fn a_list_sets_the_roles_any_ini_of_its_load_set_named_and_a_register_another_inis_list_binds_after_replaces_that_role() {
    let library = library();
    let programs = Program::read_beside(&[&library], &[("mine.ini", AWAY_MINE), ("theirs.ini", AWAY_THEIRS), ("bare.ini", AWAY_BARE)]);
    let inputs = inputs(&kinds(&SHEETED, &programs.iter().collect::<Vec<_>>()), &Scene::at_rest(&SHEETED));
    let found = xxmi_eval::load_set::read(&SHEETED, &programs, &inputs, &Default::default()).found.remove(0);
    let entry = found.entry("TextureOverrideComponent0");
    let run_at = line_of(AWAY_MINE, r"run = CommandList\Theirs\Wear");
    let own = held(&found, found.runs(entry, line_of(AWAY_MINE, "drawindexed = 8, 0, 0")), r"sheets\diffuse");
    assert_eq!(own.as_deref(), Some("resourceown"), "the list this ini holds sets its own roles beside another's");
    let at = |draw: &str, slot: &str| held(&found, found.runs_beside(entry, run_at, Some((1, line_of(AWAY_THEIRS, draw)))), slot);
    let both = |draw: &str| (at(draw, r"sheets\diffuse"), at(draw, r"sheets\normalmap"));
    let said = |a: &str, b: &str| (Some(a.to_string()), Some(b.to_string()));
    assert_eq!(both("drawindexed = 1, 0, 0"), said(r"resource\theirs\cloth", r"resource\theirs\clothn"));
    assert_eq!(both("drawindexed = 2, 0, 0"), said(r"resource\theirs\cloth", r"resource\theirs\heeln"));
    assert_eq!(both("drawindexed = 3, 0, 0"), said(r"resource\theirs\heel", r"resource\theirs\heeln"));
    let mine = |draw: &str| {
        let runs = || found.runs(entry, line_of(AWAY_MINE, draw));
        (held(&found, runs(), r"sheets\diffuse"), held(&found, runs(), r"sheets\normalmap"))
    };
    assert_eq!(mine("drawindexed = 10, 0, 0"), said("resourceown", r"resource\theirs\clothn"), "a list of an ini that names no role sets those the others named");
    assert_eq!(mine("drawindexed = 11, 0, 0"), said("Null", r"resource\theirs\heeln"), "this ini's run sets a role only another ini named");
}

#[test]
fn each_role_a_cutting_list_sets_is_an_effect_and_only_the_one_it_names_cuts() {
    const MASK: Role = Role::new("fx");
    const CUTTING: Framework = Framework {
        libraries: &[Library {
            namespace: "sheets",
            slot: None,
            spellings: &[("fxmap", MASK), ("diffuse", DIFFUSE)],
            lists: &[
                List { name: "run", sets: &[NORMAL, MASK], at: &[], reads: &[], numbers: &[], does: Does::Cuts(MASK) },
                List { name: "settextures", sets: &[DIFFUSE], at: &[60], reads: &[], numbers: &[], does: Does::Binds },
            ],
        }],
        ..LOADER
    };
    assert_eq!([MASK, NORMAL, DIFFUSE].map(|role| (CUTTING.effect(role), CUTTING.cuts_by(role))), [(true, true), (true, false), (false, false)]);
}

#[test]
fn a_sheet_a_list_sets_by_its_role_counts_toward_the_filter_a_part_draws_under() {
    let source = r"
[ShaderOverrideTail]
hash = 3df800c350681ec9
filter_index = 1000

[TextureOverrideComponent0]
hash = 12345678
match_first_index = 0
match_index_count = 100
Resource\Sheets\Diffuse = ref ResourceBody
Resource\Sheets\Normalmap = ref ResourceBodyN
if ps == 1000
    ps-t0 = ref ResourceBody
else
    run = CommandList\Sheets\SetTextures
endif
drawindexed = 1, 0, 0
if ps == 0
    drawindexed = 2, 0, 0
endif

[ResourceBody]
[ResourceBodyN]
";
    let drawn = |source: &str| {
        let found = run_under(&SHEETED, &[source]).remove(0);
        let (entry, line) = (found.entry("TextureOverrideComponent0"), line_of(source, "drawindexed = 2, 0, 0"));
        (found.at("TextureOverrideComponent0", line).is_always(), held(&found, found.runs(entry, line), r"sheets\diffuse"))
    };
    let base = (true, Some(String::from("resourcebody")));
    assert_eq!(drawn(source), base);
    let copied = source.replace("ps-t0 = ref ResourceBody\n", "ps-t0 = ref ResourceBody\n    ps-t1 = ref ResourceBodyN\n");
    assert_eq!(drawn(&copied), base, "the same sheets by register and by role tie, and the base is read");
    let each_build = copied.replace("ps-t1 = ref ResourceBodyN\n", "ps-t1 = ref ResourceBodyN\n    ps-t5 = ref ResourceBody\n");
    assert_eq!(drawn(&each_build), base, "a role is set once, whichever registers a build reads it at");
    let captured = copied.replace("ps-t1 = ref ResourceBodyN", "ps-t1 = ref ResourceHeel") + "[ResourceHeel]
";
    assert!(!drawn(&captured).0, "as many sheets by register as by role are the filter's own pass's");
}
