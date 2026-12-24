// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the sections of a mod's inis that draw no mesh bind for a draw before the section drawing it runs. The loader
//! runs every section claiming one draw, the mod's inis together, in rising `match_priority`, and a sheet one binds
//! stays bound for the sections after it: `Aemeth - Starlight Rabbit`'s `Textures/テ.ini` binds the body's sheets at
//! -15 for the body its mesh ini draws at -10.

use std::collections::{BTreeMap, BTreeSet};

use super::texture::{self, At, Statement, TextureBinding};
use super::{kept, slot_binding, Bound, Condition, Draws};
use xxmi_syntax::link::run_target;
use xxmi_syntax::SectionKind;

struct Bind {
    at: At,
    resource: String,
    file: String,
    condition: Condition,
}

pub(super) struct Dressing {
    claim: (String, u32, u32),
    priority: i32,
    binds: Vec<Bind>,
}

struct Entry<'s> {
    no: usize,
    key: &'s str,
    value: &'s str,
}

struct Sections<'s> {
    order: Vec<String>,
    entries: BTreeMap<String, Vec<Entry<'s>>>,
    settings: BTreeMap<String, super::overrides::Settings<'s>>,
    files: BTreeMap<String, String>,
}

impl<'s> Sections<'s> {
    fn read(source: &'s str, document: &xxmi_syntax::Document<'s>) -> Self {
        let lines = kept::kept(source, document);
        let mut out = Sections { order: Vec::new(), entries: BTreeMap::new(), settings: BTreeMap::new(), files: BTreeMap::new() };
        let mut section: Option<String> = None;
        for (no, line) in document.lines().iter().enumerate() {
            if lines[no].is_empty() {
                continue;
            }
            match line.kind {
                xxmi_syntax::Kind::Header { name } => {
                    let name = source[name.from as usize..name.to as usize].to_ascii_lowercase();
                    let kind = SectionKind::of(name.as_bytes());
                    if kind == SectionKind::TextureOverride {
                        out.settings.insert(name.clone(), super::overrides::Settings::of(document, no));
                    }
                    if let Some(file) = document.section_at(no as u32).filter(|_| kind == SectionKind::Resource).and_then(|at| xxmi_program::Resource::declared(document, at).file) {
                        out.files.insert(name.clone(), file);
                    }
                    out.order.push(name.clone());
                    section = Some(name);
                }
                xxmi_syntax::Kind::Entry { key, value } => {
                    let Some(name) = section.as_ref() else { continue };
                    let (key, value) = (source[key.from as usize..key.to as usize].trim(), source[value.from as usize..value.to as usize].trim());
                    out.entries.entry(name.clone()).or_default().push(Entry { no, key, value });
                }
                _ => {}
            }
        }
        out
    }

    fn files(&self) -> BTreeMap<&str, &str> {
        self.files.iter().map(|(name, file)| (name.as_str(), file.as_str())).collect()
    }

    fn mesh(&self) -> bool {
        let draws = |e: &Entry| ["drawindexed", "draw", "drawindexedinstanced", "drawinstanced", "drawauto"].iter().any(|k| e.key.eq_ignore_ascii_case(k));
        self.entries.values().flatten().any(draws) || self.files().values().any(|file| !texture::is_image(file))
    }

    fn claims(&self) -> impl Iterator<Item = (&String, (String, u32, u32), i32)> + '_ {
        self.order.iter().filter_map(|name| {
            let settings = self.settings.get(name)?;
            Some((name, (settings.hash()?, settings.first()?, settings.count()?), settings.priority()))
        })
    }
}

/// The draws an ini's sections claim, each its hash and index range, and whether the ini draws a mesh of its own.
pub fn claims(source: &str) -> (bool, BTreeSet<(String, u32, u32)>) {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    if !has(source, "match_first_index") {
        return (has(source, "drawindexed"), BTreeSet::new());
    }
    let document = xxmi_syntax::Document::parse(source.as_bytes(), xxmi_syntax::Origin::Included);
    let sections = Sections::read(source, &document);
    (sections.mesh(), sections.claims().map(|(_, claim, _)| claim).collect())
}

pub(super) fn of<'s>(source: &'s str, document: &xxmi_syntax::Document<'s>, conditions: &xxmi_eval::Conditions, host: &dyn xxmi_eval::Host) -> Vec<Dressing> {
    if !has(source, "match_first_index") {
        return Vec::new();
    }
    let sections = Sections::read(source, document);
    if sections.mesh() {
        return Vec::new();
    }
    let files = sections.files();
    let namespace = xxmi_syntax::namespace::of_document(document);
    let mut out = Vec::new();
    for (name, claim, priority) in sections.claims() {
        let mut binds = Vec::new();
        let mut reached = vec![name.clone()];
        let mut passes: Vec<String> = Vec::new();
        let mut next = 0;
        while let Some(list) = reached.get(next).cloned() {
            next += 1;
            for entry in sections.entries.get(&list).into_iter().flatten() {
                if xxmi_syntax::statement::run_phase(entry.key.as_bytes()).is_some() {
                    let target = run_target(entry.value, namespace.as_deref());
                    if sections.entries.contains_key(&target) && !reached.contains(&target) && reached.len() < xxmi_eval::DEPTH {
                        reached.push(target.clone());
                    }
                    passes.push(target);
                    continue;
                }
                let at = match xxmi_eval::declared_role_of((entry.key, entry.value)).and_then(|said| Some((host.role(&said.namespace, &said.spelled)?, said.target))) {
                    Some((role, target)) => Some((At::Role(role), target)),
                    None => slot_binding((entry.key, entry.value)).map(|(slot, target)| (At::Register(slot), target)),
                };
                let Some((at, resource)) = at else { continue };
                let Some(file) = files.get(resource.as_str()).filter(|file| texture::is_image(file)) else { continue };
                binds.push(Bind { at, resource, file: file.to_string(), condition: conditions.at(name, entry.no) });
            }
        }
        for bind in &mut binds {
            if let At::Register(slot) = bind.at {
                if let Some(role) = passes.iter().find_map(|pass| host.sheet(pass, slot)) {
                    bind.at = At::Role(role);
                }
            }
        }
        if !binds.is_empty() {
            out.push(Dressing { claim, priority, binds });
        }
    }
    out
}

pub(super) fn earlier(source: &str, document: &xxmi_syntax::Document<'_>, conditions: &xxmi_eval::Conditions) -> BTreeMap<usize, Vec<usize>> {
    if !has(source, "match_first_index") {
        return BTreeMap::new();
    }
    let sections = Sections::read(source, document);
    let claims: Vec<(usize, (String, u32, u32), i32)> = sections.claims().filter_map(|(name, claim, priority)| Some((conditions.entry(name)?, claim, priority))).collect();
    let mut out = BTreeMap::new();
    for (entry, claim, priority) in &claims {
        let mut before: Vec<(i32, usize)> = claims.iter().filter(|(_, other, below)| other == claim && below < priority).map(|&(at, _, below)| (below, at)).collect();
        before.sort_by_key(|&(below, _)| std::cmp::Reverse(below));
        if !before.is_empty() {
            out.insert(*entry, before.into_iter().map(|(_, at)| at).collect());
        }
    }
    out
}

fn has(source: &str, key: &str) -> bool {
    source.as_bytes().windows(key.len()).any(|w| w.eq_ignore_ascii_case(key.as_bytes()))
}

pub(super) fn dress(draws: &mut Draws, at: usize, paths: &[&str], dressings: &[Vec<Dressing>]) {
    let here = folder(paths.get(at).copied().unwrap_or(""));
    let mut stated: Vec<Statement> = Vec::new();
    let mut bound: Vec<TextureBinding> = Vec::new();
    for call in &mut draws.calls {
        let Some(info) = draws.components.iter().find(|c| c.id == call.component) else { continue };
        let Some(hash) = info.hash.as_deref() else { continue };
        let claim = (hash.to_string(), info.match_first_index, info.match_index_count);
        let mut before: Vec<(i32, usize, usize, &Bind)> = Vec::new();
        for (from, list) in dressings.iter().enumerate().filter(|(from, _)| *from != at) {
            for dressing in list.iter().filter(|d| d.claim == claim && d.priority < info.priority) {
                before.extend(dressing.binds.iter().enumerate().map(|(n, bind)| (dressing.priority, from, n, bind)));
            }
        }
        if before.is_empty() {
            continue;
        }
        before.sort_by_key(|a| std::cmp::Reverse((a.0, a.1, a.2)));
        let mut ways = match call.bound.take() {
            Some(ways) if !ways.is_empty() => ways,
            _ => vec![Bound::none(call.condition.clone())],
        };
        let mut ats: Vec<At> = before.iter().map(|(_, _, _, bind)| bind.at).collect();
        ats.sort();
        ats.dedup();
        for at_one in ats {
            let mut split = Vec::with_capacity(ways.len());
            for way in ways {
                if holds(&way, at_one) {
                    split.push(way);
                    continue;
                }
                let mut rest = way.condition.clone();
                for (priority, from, _, bind) in before.iter().filter(|(_, _, _, bind)| bind.at == at_one) {
                    let part = rest.and(&bind.condition);
                    if !part.is_never() {
                        let resource = format!("{}\\{}", paths.get(*from).copied().unwrap_or("").to_ascii_lowercase(), bind.resource);
                        let mut worn = Bound { condition: part.clone(), ..way.clone() };
                        let file = relative(&here, &folder(paths.get(*from).copied().unwrap_or("")), &bind.file);
                        texture::bind(&mut worn, at_one, (&resource, &file, *priority), call.component, (&mut stated, &mut bound));
                        split.push(worn);
                    }
                    rest = rest.and(&bind.condition.not());
                    if rest.is_never() {
                        break;
                    }
                }
                if !rest.is_never() {
                    split.push(Bound { condition: rest, ..way });
                }
            }
            ways = split;
        }
        call.bound = Some(ways);
    }
    draws.statements.extend(stated);
    draws.textures.extend(bound);
}

fn holds(way: &Bound, at: At) -> bool {
    match at {
        At::Role(role) => way.roles.iter().any(|(had, _)| *had == role),
        At::Register(register) => way.registers.iter().any(|(had, _)| *had == register),
    }
}

fn folder(path: &str) -> Vec<String> {
    let mut parts: Vec<String> = path.split(['\\', '/']).filter(|p| !p.is_empty()).map(str::to_string).collect();
    parts.pop();
    parts
}

fn relative(from: &[String], to: &[String], file: &str) -> String {
    let shared = from.iter().zip(to).take_while(|(a, b)| a.eq_ignore_ascii_case(b)).count();
    let up = std::iter::repeat_n("..", from.len() - shared).map(str::to_string);
    up.chain(to[shared..].iter().cloned()).chain([file.replace('\\', "/")]).collect::<Vec<_>>().join("/")
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use crate::fixture::{draws_of, WWMI};
    use crate::Draws;

    const CLAIM: &str = "hash = aa\nmatch_first_index = 0\nmatch_index_count = 30\n";

    fn mesh() -> String {
        format!("[TextureOverrideComponent3]\n{CLAIM}match_priority = -20\nhandling = skip\ndrawindexed = 30, 0, 0\n[TextureOverrideComponent3.Body]\n{CLAIM}match_priority = -10\ndrawindexed = 12, 30, 0\n")
    }

    fn sheets() -> String {
        format!(
            "[TextureOverrideComponent3]\n{CLAIM}match_priority = -25\nrun = CommandListThree\n\
             [TextureOverrideBody]\n{CLAIM}match_priority = -15\nResource\\RabbitFX\\Diffuse = ref ResourceBody\nps-t17 = ResourceGlow\nrun = CommandList\\RabbitFX\\Run\n\
             [TextureOverrideLate]\n{CLAIM}match_priority = 5\nResource\\RabbitFX\\NormalMap = ref ResourceLate\n\
             [CommandListThree]\nResource\\RabbitFX\\Diffuse = ref ResourceThree\n\
             [ResourceThree]\nfilename = Three.dds\n[ResourceBody]\nfilename = Body.dds\n[ResourceGlow]\nfilename = Glow.dds\n[ResourceLate]\nfilename = Late.dds\n"
        )
    }

    fn wears(read: &Draws, first: u32) -> BTreeSet<(&'static str, String)> {
        let call = read.calls.iter().find(|c| c.first_index == first).expect("the draw");
        let file = |resource: &str| read.textures.iter().find(|t| t.resource == resource).map(|t| t.file.clone()).unwrap_or_default();
        call.bound.iter().flatten().flat_map(|way| way.roles.iter()).filter_map(|(role, held)| Some((role.word(), file(held.as_deref()?)))).collect()
    }

    #[test]
    fn a_draw_wears_what_the_last_section_before_its_own_binds_in_an_ini_that_draws_no_mesh() {
        let read = draws_of(&[&mesh(), &sheets()]);
        assert_eq!(wears(&read[0], 0), BTreeSet::from([("diffuse", String::from("Three.dds"))]));
        assert_eq!(wears(&read[0], 30), BTreeSet::from([("diffuse", String::from("Body.dds")), ("glow", String::from("Glow.dds"))]));
        let drawing = format!("{}[TextureOverrideOther]\nhash = bb\ndrawindexed = 3, 0, 0\n", sheets());
        assert!(wears(&draws_of(&[&mesh(), &drawing])[0], 0).is_empty());
    }

    #[test]
    fn a_draw_keeps_what_its_own_ini_binds_beside_what_an_earlier_section_binds() {
        let own = mesh().replace("drawindexed = 12, 30, 0", "ps-t0 = ResourceOwn\ndrawindexed = 12, 30, 0\n[ResourceOwn]\nfilename = Own.dds");
        let read = draws_of(&[&own, &sheets()]);
        let call = read[0].calls.iter().find(|c| c.first_index == 30).expect("the draw");
        let registers: Vec<&(u32, Option<String>)> = call.bound.iter().flatten().flat_map(|way| &way.registers).collect();
        assert_eq!(registers, [&(0, Some(String::from("resourceown")))]);
        assert_eq!(wears(&read[0], 30), BTreeSet::from([("diffuse", String::from("Body.dds")), ("glow", String::from("Glow.dds"))]));
    }

    #[test]
    fn a_bind_an_earlier_section_makes_under_a_condition_is_worn_and_stated_under_it_alone() {
        let sheets = format!("[Constants]\nglobal persist $x = 0\n[KeyX]\nkey = VK_F1\ntype = cycle\n$x = 0,1\n{}", sheets().replace("Resource\\RabbitFX\\Diffuse = ref ResourceBody\n", "if $x == 1\n    Resource\\RabbitFX\\Diffuse = ref ResourceBody\nendif\n"));
        let read = draws_of(&[&mesh(), &sheets]);
        let call = read[0].calls.iter().find(|c| c.first_index == 30).expect("the draw");
        let worn: Vec<bool> = call.bound.iter().flatten().filter(|way| way.roles.iter().any(|(role, _)| role.word() == "diffuse")).map(|way| way.condition.is_always()).collect();
        let stated: Vec<bool> = read[0].statements.iter().filter(|s| s.binds && s.resource.ends_with("resourcebody")).map(|s| s.condition.is_always()).collect();
        assert!(!worn.is_empty() && !stated.is_empty() && worn.iter().chain(&stated).all(|always| !always), "{worn:?} {stated:?}");
    }

    #[test]
    fn a_sheet_of_an_ini_in_another_folder_is_named_from_the_drawing_ini_s_folder() {
        let (mesh, sheets) = (mesh(), sheets());
        let read = crate::read_together_beside(&WWMI, &[(WWMI.names)()], &[(r"Mods\A\Meshes\LOD0\mesh.ini", &mesh)], &[(r"Mods\A\Textures\tex.ini", &sheets)], &Default::default(), &Default::default());
        assert_eq!(wears(&read.draws[0], 0), BTreeSet::from([("diffuse", String::from("../../Textures/Three.dds"))]));
    }
}
