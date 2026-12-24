// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a component reaches through the `[CommandList*]` sections it runs: the roles and registers a list states, which
//! are the components' that run it, whichever ini of the mod declares the list. `Danjin - Waves of Style` states every sheet and
//! both of its FX maps this way.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::blending::Run;
use xxmi_captured::{Arms, Bound};
use super::overrides::Override;
use xxmi_texture::roles::{Home, Roles};
use super::{blending_sections, copy_source, kept, slot_binding, Blending, Condition, DrawCall};
use xxmi_eval::Host;
use xxmi_syntax::link::registered;
use xxmi_syntax::{Referent, SectionKind};

enum What {
    Slot(u32),
    Role(String, String),
}

struct Stated {
    list: String,
    target: String,
    what: What,
    when: Condition,
}

#[derive(Default)]
pub(super) struct Elsewhere {
    pub(super) lists: BTreeMap<String, Blending>,
    pub(super) names: BTreeSet<String>,
    stated: Vec<Stated>,
    files: BTreeMap<String, (usize, String)>,
    buffers: BTreeMap<String, (usize, super::Buffer)>,
    sizes: BTreeMap<String, super::Array>,
    rows: BTreeMap<String, (String, xxmi_program::Rows)>,
    passes: BTreeMap<(usize, usize), super::component::Passed>,
    folders: Vec<String>,
    pub(super) drawn: BTreeSet<String>,
    pub(super) owns: Vec<xxmi_shaded::Own>,
    pub(super) written: BTreeSet<String>,
    captures: Vec<(String, String)>,
    binds: Vec<(String, Bound)>,
    swaps: Vec<(String, String, Condition)>,
    paths: Vec<String>,
    shapes: BTreeMap<String, super::Buffer>,
    copies: BTreeMap<String, String>,
    described: BTreeMap<String, String>,
    proven: Option<super::Proven>,
    pub(super) composes: xxmi_shaded::Composes,
}

impl Elsewhere {
    pub(super) fn held_at_rest(&self, ini: usize, shader: &str, output: &str) -> Option<xxmi_rest::Holds> {
        (self.proven.as_ref()?.at_rest.as_ref()?)(self.paths.get(ini)?, shader, output)
    }

    pub(super) fn lay(&self, ini: usize, laying: &super::Laying<'_>) -> Option<super::Buffer> {
        (self.proven.as_ref()?.lays.as_ref()?)(self.paths.get(ini)?, laying)
    }

    pub(super) fn refines(&self, ini: usize, shader: &str, map: u32) -> Option<String> {
        (self.proven.as_ref()?.refines.as_ref()?)(self.paths.get(ini)?, shader, map)
    }

    pub(super) fn shape(&self, resource: &str) -> Option<&super::Buffer> {
        let stated = |name: &str| self.shapes.get(name).filter(|shape| shape.stride != 0);
        let shape = |name: &str| stated(name).or_else(|| stated(self.described.get(name)?));
        self.copies.get(resource).and_then(|target| shape(target)).or_else(|| shape(resource))
    }

    pub(super) fn shader_away(&self, away: &xxmi_eval::Away<'_>, here: usize) -> Option<String> {
        let cs = self.passes.get(&(away.program, away.section))?.shader.as_deref()?;
        Some(self.moved_here(away.program, here, cs))
    }

    pub(super) fn pass_named(&self, pass: (usize, usize)) -> Option<&str> {
        self.passes.get(&pass).map(|passed| passed.pass.as_str())
    }

    pub(super) fn alone(&self, pass: (usize, usize)) -> bool {
        self.pass_named(pass).is_some_and(|name| self.passes.iter().all(|(at, passed)| *at == pass || !passed.pass.eq_ignore_ascii_case(name)))
    }

    pub(super) fn shader_here(&self, pass: &str, here: usize) -> Option<&str> {
        self.passes.iter().find(|((file, _), passed)| *file == here && passed.pass.eq_ignore_ascii_case(pass)).and_then(|(_, passed)| passed.shader.as_deref())
    }

    pub(super) fn files_into(&self, namespace: Option<&str>, here: usize, files: &mut BTreeMap<Arc<str>, String>) {
        for (name, (at, file)) in &self.files {
            let file = self.moved_here(*at, here, file);
            if let Some(own) = xxmi_syntax::namespace::own_resource(namespace, name) {
                files.entry(Arc::from(own)).or_insert_with(|| file.clone());
            }
            files.entry(Arc::from(name.as_str())).or_insert(file);
        }
    }

    pub(super) fn is_beside(&self, name: &str, here: usize) -> bool {
        self.files.get(name).is_some_and(|(at, _)| *at != here)
    }

    pub(super) fn buffer(&self, name: &str, here: usize) -> Option<super::Buffer> {
        self.is_beside(name, here).then_some(())?;
        let (at, buffer) = self.buffers.get(name)?;
        Some(super::Buffer { file: self.moved_here(*at, here, &buffer.file), ..buffer.clone() })
    }

    pub(super) fn declared(&self, name: &str, namespace: Option<&str>) -> Option<&super::Buffer> {
        let own = |held: &&String| xxmi_syntax::namespace::own_resource(namespace, held).as_deref() == Some(name);
        self.buffers.get(name).or_else(|| self.buffers.keys().find(own).and_then(|held| self.buffers.get(held))).map(|(_, buffer)| buffer)
    }

    pub(super) fn moved_here(&self, at: usize, here: usize, file: &str) -> String {
        match (self.folders.get(at), self.folders.get(here)) {
            (Some(there), Some(here)) => relative(there, here, file),
            _ => file.to_string(),
        }
    }

    pub(super) fn pass_reached(&self, away: &xxmi_eval::Away<'_>, here: usize) -> super::Reached {
        let passed = self.passes.get(&(away.program, away.section));
        let held = |resource: &str| self.buffers.get(resource).map(|(at, buffer)| super::Buffer { file: self.moved_here(*at, here, &buffer.file), ..buffer.clone() });
        super::Reached {
            pass: passed.map_or_else(String::new, |passed| passed.pass.clone()),
            shader: passed.and_then(|passed| passed.shader.as_deref()).map(|cs| self.moved_here(away.program, here, cs)),
            dispatch: passed.and_then(|passed| passed.dispatch),
            ways: away.bound.iter().map(|way| way.iter().map(|&(at, resource)| (at.to_string(), resource.to_string(), held(resource))).collect()).collect(),
            ran: Vec::new(),
            others: Vec::new(),
            sizes: away.bound.iter().flatten().filter_map(|&(_, resource)| Some((resource.to_string(), self.sizes.get(resource)?.clone()))).collect::<BTreeMap<_, _>>().into_iter().collect(),
            rows: Vec::new(),
            writes: away.writes.iter().map(|slot| slot.to_string()).collect(),
        }
    }

    pub(super) fn rows_reached(&self, away: &xxmi_eval::Away<'_>, namespace: Option<&str>) -> Vec<(String, String, xxmi_program::Rows)> {
        if !self.alone((away.program, away.section)) {
            return Vec::new();
        }
        let spelled = |key: &str| xxmi_syntax::namespace::unqualified(key);
        let written = away.bound.iter().flatten().filter(|(at, _)| away.writes.contains(at)).filter_map(|&(at, resource)| {
            let across = xxmi_eval::across(namespace, resource);
            let (name, rows) = self.rows.get(&across)?;
            let one = self.shapes.keys().all(|key| *key == across || spelled(key) != spelled(&across));
            one.then_some(((at, name), rows))
        });
        written.collect::<BTreeMap<_, _>>().into_iter().map(|((at, name), rows)| (at.to_string(), name.clone(), rows.clone())).collect()
    }

    pub(super) fn run_target(&self, namespace: Option<&str>, own: &BTreeSet<String>, value: &str) -> String {
        let target = value.trim().to_ascii_lowercase();
        match namespace.filter(|_| !own.contains(&target)) {
            Some(space) => self.named(space, target),
            None => target,
        }
    }

    pub(super) fn reached<'a>(&'a self, blending: &'a BTreeMap<String, Blending>, target: &str, from: Condition, hop: impl Fn(&Run) -> Condition) -> Vec<(&'a Blending, Condition)> {
        super::blending::chain(target, from, blending, &self.lists, hop)
    }

    pub(super) fn state_roles(&self, host: &dyn Host, reaching: &BTreeMap<u32, BTreeSet<String>>, roles: &mut Roles) {
        for Stated { list, target, what, when } in &self.stated {
            let What::Role(namespace, spelled) = what else { continue };
            if reaching.values().all(|reached| !reached.contains(list)) {
                continue;
            }
            if let Some(role) = host.role(namespace, spelled) {
                roles.declare(role, target.clone(), when, Some(Home::List(list.clone())));
            }
        }
    }

    pub(super) fn resolve(&self, own: BTreeSet<String>, namespace: Option<&str>, blending: &mut BTreeMap<String, Blending>, claimed: &mut [super::Claimed]) -> BTreeSet<String> {
        for to in blending.values_mut().flat_map(|list| list.runs.iter_mut().map(|run| &mut run.to)).chain(claimed.iter_mut().flat_map(|one| one.runs.iter_mut())) {
            *to = self.run_target(namespace, &own, to);
        }
        own
    }

    fn named(&self, space: &str, target: String) -> String {
        Some(registered(&target, space)).filter(|named| self.names.contains(named)).unwrap_or(target)
    }
}

enum Said {
    Captured(String),
    Bound(String, String),
}

fn captured_or_bound((key, value): (&str, &str)) -> Option<Said> {
    let (key, source) = (key.trim().to_ascii_lowercase(), copy_source(value).unwrap_or(value).trim().to_ascii_lowercase());
    match (xxmi_eval::is_resource(&key), xxmi_eval::is_resource(&source)) {
        (true, false) if xxmi_captured::GAME_BONES.contains(&source.as_str()) => Some(Said::Captured(key)),
        (false, true) if xxmi_syntax::slot(&key).is_some() => Some(Said::Bound(key, source)),
        _ => None,
    }
}

fn relative(there: &str, here: &str, file: &str) -> String {
    if there.eq_ignore_ascii_case(here) {
        return file.to_string();
    }
    let split = |path: &str| path.split(['\\', '/']).filter(|part| !part.is_empty() && *part != ".").map(str::to_string).collect::<Vec<_>>();
    let (there, here) = (split(there), split(here));
    let common = there.iter().zip(&here).take_while(|(a, b)| a.eq_ignore_ascii_case(b)).count();
    let mut out: Vec<String> = vec![String::from(".."); here.len() - common];
    for part in there[common..].iter().cloned().chain(split(file)) {
        match out.last() {
            Some(last) if part == ".." && last != ".." => _ = out.pop(),
            _ => out.push(part),
        }
    }
    out.join("/")
}

pub(super) fn declared(source: &str, document: &xxmi_syntax::Document, repeated: &BTreeSet<u32>) -> BTreeSet<String> {
    let kept = document.sections().iter().filter(|s| matches!(s.fate, xxmi_syntax::Fate::Kept | xxmi_syntax::Fate::Merged { .. }) && !repeated.contains(&s.header));
    kept.map(|s| source[s.name.from as usize..s.name.to as usize].to_ascii_lowercase()).filter(|name| SectionKind::of(name.as_bytes()).run().is_some()).collect()
}

pub(super) fn elsewhere(sources: &[&str], documents: &[&xxmi_syntax::Document], (programs, paths): (&[xxmi_eval::Program], &[&str]), found: &[xxmi_eval::Conditions], drawn: &BTreeSet<String>, linked: &[kept::Registered], proven: Option<super::Proven>) -> Elsewhere {
    let folders = paths.iter().map(|path| path.rsplit_once(['\\', '/']).map_or("", |(folder, _)| folder).to_string()).collect();
    let written = found.iter().zip(linked).flat_map(|(found, file)| found.written().into_iter().map(|name| xxmi_eval::across(file.namespace.as_deref(), name))).collect();
    let mut out = Elsewhere { drawn: drawn.clone(), written, folders, paths: paths.iter().map(ToString::to_string).collect(), proven, ..Elsewhere::default() };
    let shades = |program: &xxmi_eval::Program| program.sections.iter().any(|section| !section.shading.is_empty());
    out.composes = xxmi_shaded::Composes::of(sources, documents, programs, linked);
    out.owns = sources.iter().zip(documents).zip(programs).map(|((source, document), program)| if shades(program) { xxmi_shaded::own(source, document) } else { Default::default() }).collect();
    for ((source, document), file) in sources.iter().zip(documents).zip(linked) {
        for (at, section) in document.sections().iter().enumerate().filter(|(_, section)| matches!(section.fate, xxmi_syntax::Fate::Kept | xxmi_syntax::Fate::Merged { .. })) {
            let name = &source[section.name.from as usize..section.name.to as usize];
            if matches!(SectionKind::of(name.as_bytes()), SectionKind::Resource | SectionKind::Pool) {
                out.shapes.entry(xxmi_eval::across(file.namespace.as_deref(), &name.to_ascii_lowercase())).or_insert_with(|| super::Buffer::declared(document, at as u32));
            }
        }
        for line in document.lines() {
            let xxmi_syntax::Kind::Entry { key, value } = line.kind else { continue };
            let (key, value) = (source[key.from as usize..key.to as usize].trim(), source[value.from as usize..value.to as usize].trim());
            if let (SectionKind::Resource, Some(copied)) = (SectionKind::of(key.as_bytes()), xxmi_syntax::value::copied(value)) {
                let [from, to] = [copied.source, key].map(|name| xxmi_eval::across(file.namespace.as_deref(), &name.to_ascii_lowercase()));
                match copied.hands {
                    xxmi_syntax::statement::Hands::Description => out.described.entry(to).or_insert(from),
                    _ => out.copies.entry(from).or_insert(to),
                };
            }
        }
        let Some(namespace) = file.namespace.as_deref() else { continue };
        for name in declared(source, document, &file.repeated) {
            out.names.insert(registered(&name, namespace));
        }
    }
    for (file, ((((source, document), program), conditions), linked)) in sources.iter().zip(documents).zip(programs).zip(found).zip(linked).enumerate() {
        for (at, section) in program.sections.iter().enumerate().filter(|(_, section)| section.computes) {
            out.passes.insert((file, at), super::component::Passed::of(document, &section.name));
        }
        let Some(namespace) = linked.namespace.as_deref() else { continue };
        let lines = kept::kept_beside(source, document, &linked.repeated);
        for (name, mut list) in blending_sections(source, document, &lines, false).0 {
            if SectionKind::of(name.as_bytes()).run().is_none() {
                continue;
            }
            for moved in list.draws.iter_mut() {
                moved.there = Some(conditions.line(moved.at));
                moved.beside = Some(file);
            }
            for run in list.runs.iter_mut() {
                run.to = out.named(namespace, std::mem::take(&mut run.to));
                run.there = Some(conditions.line(run.at));
            }
            out.lists.entry(registered(&name, namespace)).or_insert(list);
        }
        let mut section = String::new();
        let mut arms = Arms::default();
        for no in (0..lines.len()).filter(|&no| !lines[no].is_empty()) {
            let text = document.lines()[no].text;
            arms.step(&source[text.from as usize..text.to as usize]);
            let (key, value) = match document.lines()[no].kind {
                xxmi_syntax::Kind::Header { name } => {
                    section = source[name.from as usize..name.to as usize].to_ascii_lowercase();
                    arms = Arms::default();
                    continue;
                }
                xxmi_syntax::Kind::Entry { key, value } => (&source[key.from as usize..key.to as usize], &source[value.from as usize..value.to as usize]),
                _ => continue,
            };
            if matches!(SectionKind::split(&section), (kind, list) if kind.run() == Some(Referent::CommandList) && !list.contains('\\')) {
                let list = registered(&section, namespace);
                match captured_or_bound((key, value)) {
                    Some(Said::Captured(resource)) => out.captures.push((list.clone(), xxmi_eval::across(Some(namespace), &resource))),
                    Some(Said::Bound(register, resource)) => out.binds.push((register, Bound { list: list.clone(), branches: arms.here(), line: no, resource: xxmi_eval::across(Some(namespace), &resource) })),
                    None => {}
                }
                let said = slot_binding((key, value)).map(|(slot, target)| (What::Slot(slot), target));
                let said = said.or_else(|| xxmi_eval::declared_role_of((key, value)).map(|said| (What::Role(said.namespace, said.spelled), said.target)));
                if let Some((what, target)) = said {
                    let target = xxmi_eval::across(Some(namespace), &target);
                    out.stated.push(Stated { list: registered(&section, namespace), target, what, when: conditions.line(no) });
                }
                if key.trim().eq_ignore_ascii_case("this") {
                    let target = copy_source(value).unwrap_or_default().to_ascii_lowercase();
                    out.swaps.push((registered(&section, namespace), xxmi_eval::across(Some(namespace), &target), conditions.line(no)));
                }
            } else if matches!(SectionKind::of(section.as_bytes()), SectionKind::Resource | SectionKind::Pool) && key.trim().eq_ignore_ascii_case("array") {
                let Some(at) = document.section_holding(no as u32) else { continue };
                if let Some(array) = super::Array::declared(document, at) {
                    out.sizes.entry(xxmi_eval::across(Some(namespace), &section)).or_insert(array);
                }
                if let Some((name, rows)) = super::declared::named(document, at, xxmi_program::Resource::rows) {
                    out.rows.entry(xxmi_eval::across(Some(namespace), &section)).or_insert((name, rows));
                }
            } else if SectionKind::of(section.as_bytes()) == SectionKind::Resource && key.trim().eq_ignore_ascii_case("filename") {
                let across = xxmi_eval::across(Some(namespace), &section);
                let Some(declared) = document.section_holding(no as u32).map(|at| xxmi_program::Resource::declared(document, at)) else { continue };
                if let Some(buffer) = super::Buffer::declared_by(document, &section) {
                    out.buffers.entry(across.clone()).or_insert((file, buffer));
                }
                if let Some(named) = declared.file {
                    out.files.entry(across).or_insert((file, named));
                }
            }
        }
    }
    out
}

pub(super) struct Lists<'e> {
    pub(super) current: Option<String>,
    here: Vec<(String, Condition)>,
    before: Vec<Vec<(String, Condition)>>,
    ran: Vec<(u32, Option<usize>, String, Condition, usize)>,
    nested: Vec<(String, String, usize)>,
    binds: Vec<(String, u32, String, usize)>,
    swaps: Vec<(String, String, usize)>,
    elsewhere: &'e Elsewhere,
}

impl<'e> Lists<'e> {
    pub(super) fn beside(elsewhere: &'e Elsewhere) -> Self {
        Self { current: None, here: Vec::new(), before: Vec::new(), ran: Vec::new(), nested: Vec::new(), binds: Vec::new(), swaps: Vec::new(), elsewhere }
    }

    fn reach<'a>(&'a self, from: &'a str, when: Condition, own: impl Fn(usize) -> Condition) -> Vec<(&'a str, Condition)> {
        super::blending::walk(from, when, |list| {
            let nested = self.nested.iter().filter(|(nested, ..)| nested == list).map(|(_, to, at)| (to.as_str(), own(*at)));
            let onward = self.elsewhere.lists.get(list).into_iter().flat_map(|list| &list.runs).map(|run| (run.to.as_str(), run.there.clone().unwrap_or_else(Condition::always)));
            nested.chain(onward).collect()
        })
    }

    pub(super) fn captured(&self, namespace: Option<&str>) -> xxmi_captured::Captured {
        let mut out = xxmi_captured::Captured::default();
        if self.elsewhere.captures.is_empty() {
            return out;
        }
        let named = |list: &str| match namespace.filter(|_| !list.contains('\\')) {
            Some(space) => registered(list, space),
            None => list.to_string(),
        };
        let reached: Vec<(u32, Vec<String>)> = self.ran.iter().map(|(component, _, ran, when, _)| (*component, self.reach(ran, when.clone(), |_| Condition::always()).into_iter().map(|(list, _)| named(list)).collect())).collect();
        for (list, resource) in &self.elsewhere.captures {
            let by = reached.iter().filter(|(_, lists)| lists.contains(list)).map(|(component, _)| *component);
            out.resources.entry(resource.clone()).or_default().extend(by);
        }
        for (register, bound) in &self.elsewhere.binds {
            if !reached.iter().any(|(_, lists)| lists.contains(&bound.list)) {
                continue;
            }
            out.arms.entry(register.clone()).or_default().insert(bound.clone());
            if out.resources.get(&bound.resource).is_some_and(|by| !by.is_empty()) {
                out.banks.entry(register.clone()).or_default().insert(bound.resource.clone());
            }
        }
        out
    }

    pub(super) fn ran_by(&self, component: u32) -> impl Iterator<Item = (&str, usize)> {
        self.ran.iter().filter(move |ran| ran.0 == component).map(|ran| (ran.2.as_str(), ran.4))
    }

    pub(super) fn onward<'a>(&'a self, list: &'a str) -> impl Iterator<Item = (&'a str, Option<usize>)> {
        let nested = self.nested.iter().filter(move |(from, ..)| from == list).map(|(_, to, at)| (to.as_str(), Some(*at)));
        nested.chain(self.elsewhere.lists.get(list).into_iter().flat_map(|list| &list.runs).map(|run| (run.to.as_str(), None)))
    }

    pub(super) fn section(&mut self, lowered: &str) {
        self.current = (SectionKind::of(lowered.as_bytes()).run() == Some(Referent::CommandList)).then(|| lowered.to_string());
        self.here.clear();
    }

    pub(super) fn run(&mut self, target: &str, at: usize, component: Option<(u32, Option<usize>)>, when: impl FnOnce() -> Condition) {
        if SectionKind::of(target.as_bytes()).run() != Some(Referent::CommandList) {
            return;
        }
        match (&self.current, component) {
            (Some(list), None) => self.nested.push((list.clone(), target.to_string(), at)),
            (_, Some((component, entry))) => {
                let when = when();
                self.ran.push((component, entry, target.to_string(), when.clone(), at));
                self.here.push((target.to_string(), when));
            }
            (None, None) => {}
        }
    }

    pub(super) fn line(&mut self, assign: Option<(&str, &str)>, no: usize) {
        let (Some(list), Some((key, value))) = (&self.current, assign) else { return };
        if let Some((slot, target)) = slot_binding((key, value)) {
            self.binds.push((list.clone(), slot, target, no));
        } else if key.trim().eq_ignore_ascii_case("this") {
            self.swaps.push((list.clone(), copy_source(value).unwrap_or_default().to_ascii_lowercase(), no));
        }
    }

    fn swaps(&self, from: &str, entry: Option<usize>, at: usize, conditions: &xxmi_eval::Conditions) -> Vec<(String, Condition)> {
        if self.swaps.is_empty() && self.elsewhere.swaps.is_empty() {
            return Vec::new();
        }
        let reached = self.reach(from, conditions.within(entry, at), |line| conditions.within(entry, line));
        let swapped = self.swaps.iter().filter(|(list, ..)| reached.iter().any(|(had, _)| had == list));
        let own = swapped.map(|(_, resource, no)| (resource.clone(), conditions.within(entry, *no)));
        let beside = self.elsewhere.swaps.iter().flat_map(|(list, resource, when)| reached.iter().filter(move |(had, _)| had == list).map(move |(_, way)| (resource.clone(), way.and(when))));
        own.chain(beside).filter(|(_, when)| !when.is_never()).collect()
    }

    pub(super) fn state_binds(&self, slots: &mut BTreeMap<String, Vec<(u32, u32, Condition)>>, overrides: &mut [Override], conditions: &xxmi_eval::Conditions) {
        for one in overrides {
            one.follow(|from, entry, at| self.swaps(from, entry, at, conditions));
        }
        for (component, entry, ran, when, _) in &self.ran {
            let reached = self.reach(ran, when.clone(), |at| conditions.within(*entry, at));
            for (_, slot, target, no) in self.binds.iter().filter(|(list, ..)| reached.iter().any(|(had, _)| had == list)) {
                state(slots, target.clone(), *slot, *component, conditions.within(*entry, *no));
            }
            for Stated { list, target, what, when: bound } in &self.elsewhere.stated {
                let What::Slot(slot) = what else { continue };
                for (_, way) in reached.iter().filter(|(had, _)| had == list) {
                    state(slots, target.clone(), *slot, *component, way.and(bound));
                }
            }
        }
    }

    pub(super) fn reaching(&self, runs: &BTreeMap<u32, Vec<String>>) -> BTreeMap<u32, BTreeSet<String>> {
        let reach = |to: &String| self.reach(to, Condition::always(), |_| Condition::always()).into_iter().map(|(list, _)| list.to_string()).collect::<Vec<_>>();
        runs.iter().map(|(component, ran)| (*component, ran.iter().flat_map(reach).collect())).collect()
    }

    pub(super) fn drawn(&mut self) {
        self.before.push(self.here.clone());
    }

    pub(super) fn listed(self, host: &dyn Host, calls: &mut [DrawCall]) {
        let Some(framework) = host.framework() else { return };
        let mut reached: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (call, lists) in calls.iter_mut().zip(&self.before) {
            for (list, _) in lists.iter().filter(|(_, when)| !when.is_never()) {
                let listed = reached.entry(list).or_insert_with(|| self.reach(list, Condition::always(), |_| Condition::always()).into_iter().map(|(to, _)| to).filter(|to| framework.list_of(to).is_some() && !framework.ends(to)).collect());
                for to in listed.iter() {
                    if !call.listed.iter().any(|had| had == to) {
                        call.listed.push(to.to_string());
                    }
                }
            }
        }
    }
}

pub(super) fn state(slots: &mut BTreeMap<String, Vec<(u32, u32, Condition)>>, target: String, slot: u32, component: u32, when: Condition) {
    if when.is_never() {
        return;
    }
    let at = slots.entry(target).or_default();
    match at.iter_mut().find(|(s, c, _)| *s == slot && *c == component) {
        Some(seen) => seen.2 = seen.2.or(&when),
        None => at.push((slot, component, when)),
    }
}

pub(super) fn state_bound(slots: &mut BTreeMap<String, Vec<(u32, u32, Condition)>>, calls: &[DrawCall], files: &BTreeMap<Arc<str>, String>, swapped: &BTreeSet<&str>, namespace: Option<&str>) {
    let written: BTreeSet<(String, u32, u32)> = slots.iter().flat_map(|(r, at)| at.iter().map(move |(s, c, _)| (xxmi_eval::across(namespace, r), *s, *c))).collect();
    for call in calls {
        for way in call.bound.iter().flatten() {
            for (slot, resource) in &way.registers {
                let Some(resource) = resource.as_ref().filter(|r| (files.contains_key(r.as_str()) || r.as_str() == super::texture::NULL) && !swapped.contains(r.as_str())) else { continue };
                if !written.contains(&(xxmi_eval::across(namespace, resource), *slot, call.component)) {
                    state(slots, resource.clone(), *slot, call.component, way.condition.clone());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::fixture::draws_of;

    const PART: &str = "namespace = Mine\n[Constants]\nglobal persist $top = 0\n[KeyTop]\nkey = VK_F1\ntype = cycle\n$top = 0,1\n[TextureOverrideComponent4]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nif $top == 0\n    run = CommandList\\Theirs\\DrawComp4\nendif\n";

    #[test]
    fn a_part_draws_what_a_list_another_ini_of_the_mod_declares_in_its_namespace_draws() {
        let lists = "namespace = Theirs\n[CommandListDrawComp4]\nif ps == 1001\n    ps-t1 = ResourceFace\nendif\ndrawindexed = 30, 100, 0\nrun = CustomShaderLace\n[CustomShaderLace]\ndrawindexed = 6, 130, 0\n[ResourceFace]\n";
        let read = draws_of(&[PART, lists]);
        let calls: Vec<_> = read[0].calls.iter().map(|c| (c.component, c.first_index, c.count)).collect();
        assert_eq!(calls, [(4, 100, 30), (4, 130, 6)]);
        let at = |top: i32| read[0].calls[0].condition.holds(&BTreeMap::from([(String::from(r"\mine\top"), top)]));
        assert!(at(0) && !at(1));
        assert!(read[1].calls.is_empty());
        assert!(draws_of(&[PART, &lists.replace("namespace = Theirs", "namespace = Other")])[0].calls.is_empty());
        let body = format!("{PART}[TextureOverrideComponent4.Body]\nhash = aa\nmatch_first_index = 100\nmatch_priority = 10\nrun = CommandList\\Theirs\\Body\n");
        let read = draws_of(&[&body, &format!("{lists}[CommandListBody]\nrun = CommandListBodyDraw\n[CommandListBodyDraw]\ndrawindexed = 12, 200, 0\n")]);
        assert!(read[0].calls.iter().any(|c| (c.first_index, c.count) == (200, 12)));
    }

    const SKIN: &str = "[Constants]\nglobal persist $skin = 0\n[KeySkin]\nkey = VK_F1\ntype = cycle\n$skin = 0,1\n";

    #[test]
    fn a_role_a_list_states_is_every_part_whose_section_reaches_that_list_and_its_draws_wear_it() {
        let part = format!(
            "namespace = Mine\n{SKIN}global $layout = 0\n\
             [TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandListProbe\nrun = CommandListDrawUpper\n\
             [TextureOverrideComponent5]\nhash = aa\nmatch_first_index = 200\nhandling = skip\nrun = CommandListMaterialUpper\ndrawindexed = 30, 200, 0\n\
             [TextureOverrideComponent6]\nhash = aa\nmatch_first_index = 300\nhandling = skip\nrun = CommandListBind\ndrawindexed = 30, 300, 0\n\
             [CommandListProbe]\n$layout = 0\nif ps-t1 == 83.5\n    $layout = 1\nendif\n\
             [CommandListDrawUpper]\nrun = CommandListMaterialUpper\ndrawindexed = 30, 100, 0\n\
             [CommandListMaterialUpper]\nif $skin == 0\n    Resource\\RabbitFX\\Diffuse = ref Resource\\Shared\\Blue\nelse\n    Resource\\RabbitFX\\Diffuse = ref Resource\\Shared\\White\nendif\nrun = CommandListBind\n\
             [CommandListBind]\nif $layout == 1\n    ps-t3 = ref Resource\\RabbitFX\\Diffuse\nendif\nrun = CommandList\\RabbitFX\\SetTextures\n"
        );
        let tags = "namespace = Tags\n[TextureOverrideUpperBC3]\nmatch_first_index = 100\nmatch_index_count = 30\nmatch_type = Texture2D\nmatch_format = BC3_UNORM\nfilter_index = 83.5\n";
        let sheets = "namespace = Shared\n[ResourceBlue]\nfilename = blue.dds\n[ResourceWhite]\nfilename = white.dds\n";
        let read = &draws_of(&[&part, tags, sheets])[0];
        let worn = |resource: &str, skin: i32| {
            let at = BTreeMap::from([(String::from(r"\mine\skin"), skin)]);
            let stated = read.statements.iter().filter(|s| s.resource == resource && s.role == Some(xxmi_eval::Role::new("diffuse")));
            stated.map(|s| (s.components.clone(), s.binds && s.condition.holds(&at))).collect::<Vec<_>>()
        };
        assert_eq!(worn(r"resource\shared\blue", 0), [(vec![3, 5], true)]);
        assert_eq!(worn(r"resource\shared\blue", 1), [(vec![3, 5], false)]);
        assert_eq!(worn(r"resource\shared\white", 1), [(vec![3, 5], true)]);
    }

    #[test]
    fn a_role_a_list_sets_through_a_resource_it_points_is_stated_as_the_file_that_resource_points_at() {
        let ini = format!(
            "{SKIN}[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandListDress\ndrawindexed = 3, 100, 0\n\
             [CommandListDress]\nif $skin == 0\n    ResourceHeld = ref ResourceA\nelse\n    ResourceHeld = ref ResourceB\nendif\nResource\\RabbitFX\\Diffuse = ref ResourceHeld\nrun = CommandList\\RabbitFX\\SetTextures\n\
             [ResourceHeld]\n[ResourceA]\nfilename = a.dds\n[ResourceB]\nfilename = b.dds\n"
        );
        let read = &draws_of(&[&ini])[0];
        let worn = |resource: &str, skin: i32| {
            let at = BTreeMap::from([(String::from("skin"), skin)]);
            read.statements.iter().filter(|s| s.resource == resource && s.binds && s.condition.holds(&at)).map(|s| (s.role.map(|r| r.word()), s.components.clone())).collect::<Vec<_>>()
        };
        let diffuse = vec![(Some("diffuse"), vec![3])];
        assert_eq!((worn("resourcea", 0), worn("resourcea", 1)), (diffuse.clone(), vec![]));
        assert_eq!((worn("resourceb", 0), worn("resourceb", 1)), (vec![], diffuse));
        assert!(read.textures.iter().any(|t| t.file == "a.dds" && t.components == [3]));
    }

    fn stated(read: &crate::Draws, resource: &str, component: u32, at: &[(&str, i32)]) -> bool {
        let at: BTreeMap<String, i32> = at.iter().map(|(k, v)| (k.to_string(), *v)).collect();
        read.statements.iter().any(|s| s.resource == resource && s.register == Some(0) && s.components == [component] && s.condition.holds(&at))
    }

    #[test]
    fn a_register_a_list_binds_is_its_runners_statement_under_the_lists_branch() {
        let ini = format!(
            "{SKIN}[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nps-t0 = ResourceOwn\ndrawindexed = 3, 100, 0\nrun = CommandListMaterials\ndrawindexed = 3, 103, 0\n\
             [CommandListMaterials]\nif $skin == 0\n    ps-t0 = ResourceA\nelse\n    ps-t0 = ResourceB\nendif\n\
             [ResourceOwn]\nfilename = own.dds\n[ResourceA]\nfilename = a.dds\n[ResourceB]\nfilename = b.dds\n"
        );
        let read = &draws_of(&[&ini])[0];
        assert!(stated(read, "resourcea", 3, &[("skin", 0)]) && !stated(read, "resourcea", 3, &[("skin", 1)]));
        assert!(stated(read, "resourceb", 3, &[("skin", 1)]) && !stated(read, "resourceb", 3, &[("skin", 0)]));
        assert!(stated(read, "resourceown", 3, &[("skin", 0)]) && stated(read, "resourceown", 3, &[("skin", 1)]));
    }

    #[test]
    fn a_hash_swap_swaps_in_what_a_list_its_run_reaches_sets_this_to_under_both_branches() {
        let ini = format!(
            "{SKIN}[TextureOverrideHair]\nhash = 263b6f70\nif $skin == 0\n    run = CommandListHair\nendif\n\
             [CommandListHair]\nrun = CommandListPick\n\
             [CommandListPick]\nif $skin == 0\n    this = ResourceA\nelse\n    this = ResourceB\nendif\n\
             [ResourceA]\nfilename = a.dds\n[ResourceB]\nfilename = b.dds\n"
        );
        let read = &draws_of(&[&ini])[0];
        let swapped = |file: &str, skin: i32| {
            let at = BTreeMap::from([(String::from("skin"), skin)]);
            read.textures.iter().any(|t| t.file == file && t.hash.as_deref() == Some("263b6f70") && t.condition.holds(&at))
        };
        assert!(swapped("a.dds", 0) && !swapped("a.dds", 1));
        assert!(!read.textures.iter().any(|t| t.file == "b.dds"), "{:?}", read.textures);
    }

    #[test]
    fn a_hash_swap_swaps_in_what_a_list_another_ini_declares_sets_this_to() {
        let mine = format!("namespace = Mine\n{SKIN}[TextureOverrideEyes]\nhash = 58329a59\nrun = CommandList\\Theirs\\SetEyes\n");
        let theirs = "namespace = Theirs\n[CommandListSetEyes]\nif $\\mine\\skin == 1\n    this = Resource\\Img\\Heart\nelse\n    this = ResourceEyes\nendif\n[ResourceEyes]\nfilename = eyes.dds\n";
        let img = "namespace = Img\n[ResourceHeart]\nfilename = heart.dds\n";
        let read = &draws_of(&[&mine, theirs, img])[0];
        let swapped = |file: &str, skin: i32| {
            let at = BTreeMap::from([(String::from(r"\mine\skin"), skin)]);
            read.textures.iter().any(|t| t.file == file && t.hash.as_deref() == Some("58329a59") && t.condition.holds(&at))
        };
        assert!(swapped("eyes.dds", 0) && !swapped("eyes.dds", 1), "{:?}", read.textures);
        assert!(swapped("heart.dds", 1) && !swapped("heart.dds", 0), "{:?}", read.textures);
    }

    #[test]
    fn a_register_bound_through_a_resource_a_list_points_is_the_file_it_points_at() {
        let ini = format!(
            "{SKIN}[TextureOverrideComponent3]
hash = aa
match_first_index = 100
handling = skip
run = CommandListPick
drawindexed = 3, 100, 0
             [CommandListPick]
ResourceHeld = ref ps-t0
run = CommandListResolve
ps-t0 = ref ResourceHeld
             [CommandListResolve]
if $skin == 0
    ResourceHeld = ref ResourceA
else
    ResourceHeld = ref ResourceB
endif
             [ResourceHeld]
[ResourceA]
filename = a.dds
[ResourceB]
filename = b.dds
"
        );
        let read = &draws_of(&[&ini])[0];
        assert!(stated(read, "resourcea", 3, &[("skin", 0)]) && !stated(read, "resourcea", 3, &[("skin", 1)]));
        assert!(stated(read, "resourceb", 3, &[("skin", 1)]) && !stated(read, "resourceb", 3, &[("skin", 0)]));
        let swapped = format!("{ini}[TextureOverrideSwap]\nhash = bbbbbbbb\nthis = ResourceA\n");
        let read = &draws_of(&[&swapped])[0];
        assert!(!stated(read, "resourcea", 3, &[("skin", 0)]) && stated(read, "resourceb", 3, &[("skin", 1)]));
    }

    #[test]
    fn a_list_binds_for_each_runner_under_the_values_that_runner_sets() {
        let part = |n: u32, tex: u32| format!("[TextureOverrideComponent{n}]\nhash = aa\nmatch_first_index = {n}00\nhandling = skip\n$tex = {tex}\nrun = CommandListPick\ndrawindexed = 3, {n}00, 0\n");
        let ini = format!(
            "[Constants]\nglobal $tex = 0\n{}{}[CommandListPick]\nif $tex == 0\n    ps-t0 = ResourceA\nelse\n    ps-t0 = ResourceB\nendif\n[ResourceA]\nfilename = a.dds\n[ResourceB]\nfilename = b.dds\n",
            part(1, 0),
            part(2, 1)
        );
        let read = &draws_of(&[&ini])[0];
        assert!(stated(read, "resourcea", 1, &[]) && !stated(read, "resourceb", 1, &[]));
        assert!(stated(read, "resourceb", 2, &[]) && !stated(read, "resourcea", 2, &[]));
        assert!(!read.textures.iter().any(|t| t.file == "a.dds" && t.components == [2]));
    }

    #[test]
    fn a_list_another_ini_declares_binds_its_sheets_for_the_parts_that_run_it() {
        let lists = "namespace = Theirs\n[CommandListDrawComp4]\nps-t1 = ResourceHair\ndrawindexed = 30, 100, 0\n[ResourceHair]\nformat = BC7_UNORM\nfilename = Textures/hair.dds\n";
        let read = &draws_of(&[PART, lists])[0];
        let hair =read.statements.iter().find(|s| s.resource == r"resource\theirs\hair").expect("stated for the part");
        assert_eq!((hair.register, hair.components.as_slice()), (Some(1), &[4][..]));
        let at = |top: i32| hair.condition.holds(&BTreeMap::from([(String::from(r"\mine\top"), top)]));
        assert!(at(0) && !at(1));
        assert!(read.textures.iter().any(|t| t.file == "Textures/hair.dds" && t.slot == Some(1) && t.components == [4]));
    }

    #[test]
    fn a_bare_name_reaches_the_lists_and_resources_another_ini_of_its_namespace_declares() {
        let part = "namespace = Mine\n[TextureOverrideComponent4]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nps-t0 = ref ResourceFace\nrun = CommandListDrawComp4\n";
        let lists = "namespace = Mine\n[CommandListDrawComp4]\nps-t1 = ResourceHair\ndrawindexed = 30, 100, 0\n[ResourceHair]\nfilename = Textures/hair.dds\n[ResourceFace]\nfilename = Textures/face.dds\n";
        let read = &draws_of(&[part, lists])[0];
        assert_eq!(read.calls.iter().map(|c| (c.component, c.first_index, c.count)).collect::<Vec<_>>(), [(4, 100, 30)]);
        for (file, slot) in [("Textures/face.dds", 0), ("Textures/hair.dds", 1)] {
            assert!(read.textures.iter().any(|t| t.file == file && t.slot == Some(slot) && t.components == [4]), "{file}: {:?}", read.textures);
        }
        assert!(!draws_of(&[part, &lists.replace("namespace = Mine", "namespace = Other")])[0].textures.iter().any(|t| t.file.ends_with("face.dds")));
        let through = "namespace = Mine\n[TextureOverrideComponent4]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandListOwn\nrun = CommandListFace\n[CommandListOwn]\nrun = CommandListDrawComp4\n";
        let more = format!("{lists}[CommandListFace]\nps-t0 = ResourceFace\n");
        let read = &draws_of(&[through, &more])[0];
        assert_eq!(read.calls.iter().map(|c| (c.component, c.first_index, c.count)).collect::<Vec<_>>(), [(4, 100, 30)]);
        for (file, slot) in [("Textures/face.dds", 0), ("Textures/hair.dds", 1)] {
            assert!(read.textures.iter().any(|t| t.file == file && t.slot == Some(slot) && t.components == [4]), "{file}: {:?}", read.textures);
        }
    }

    #[test]
    fn a_list_another_ini_declares_draws_and_binds_under_every_run_on_the_way_to_it() {
        let part = "namespace = Mine\n[Constants]\nglobal persist $x = 0\n[KeyX]\nkey = VK_F1\ntype = cycle\n$x = 0,1\n[TextureOverrideComponent4]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandListOwn\n[CommandListOwn]\nif $x == 1\n    run = CommandListDrawComp4\nendif\n";
        let lists = "namespace = Mine\n[CommandListDrawComp4]\nps-t0 = ResourceHair\ndrawindexed = 30, 100, 0\nrun = CommandListMore\n[CommandListMore]\nif $x == 1\n    ps-t1 = ResourceHair\nendif\n[ResourceHair]\nfilename = hair.dds\n";
        let read = &draws_of(&[part, lists])[0];
        let at = |x: i32| BTreeMap::from([(String::from(r"\mine\x"), x)]);
        let calls: Vec<_> = read.calls.iter().map(|c| (c.first_index, c.count, c.condition.holds(&at(0)), c.condition.holds(&at(1)))).collect();
        assert_eq!(calls, [(100, 30, false, true)]);
        for slot in [0, 1] {
            let hair = read.statements.iter().find(|s| s.resource == r"resource\mine\hair" && s.register == Some(slot)).expect("stated for the part");
            assert!(!hair.condition.holds(&at(0)) && hair.condition.holds(&at(1)), "t{slot}");
        }
    }

    #[test]
    fn of_one_section_two_inis_of_a_namespace_declare_the_first_loaded_holds_it() {
        let part = "namespace = Mine\n[TextureOverrideComponent4]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nps-t0 = ref ResourceFace\nrun = CommandListDraw\n[ResourceFace]\nfilename = own.dds\n";
        let first = "namespace = Mine\n[ResourceFace]\nfilename = first.dds\n[CommandListDraw]\nps-t1 = ResourceFace\ndrawindexed = 30, 100, 0\n";
        let second = "namespace = Mine\n[ResourceFace]\nfilename = second.dds\n[CommandListDraw]\nps-t2 = ResourceFace\ndrawindexed = 6, 130, 0\n";
        let read = &draws_of(&[first, part, second])[1];
        assert_eq!(read.calls.iter().map(|c| (c.component, c.first_index, c.count)).collect::<Vec<_>>(), [(4, 100, 30)]);
        let mut bound: Vec<_> = read.textures.iter().filter_map(|t| Some((t.file.as_str(), t.slot?))).collect();
        bound.sort();
        assert_eq!(bound, [("first.dds", 0), ("first.dds", 1)], "{:?}", read.textures);
    }
}
