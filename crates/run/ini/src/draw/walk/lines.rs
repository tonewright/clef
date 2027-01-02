// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The walk of an ini's lines: the section each stands in, and what each says there.

use std::sync::Arc;

use xxmi_handed::Handed;
use xxmi_syntax::{ascii::strip_prefix_ci, statement::unphased, Kind, SectionKind};
use xxmi_texture::roles::Home;

use super::super::overrides::{Override, Settings};
use super::super::removal::Removing;
use super::super::walked::{Entered, Walked};
use super::super::{binding, component, counted, lists, part_label, slot_binding, Buffer, ComponentInfo, Section};
use super::{Ini, Walk};

#[derive(Default)]
pub(super) struct At {
    pub(super) section: Section,
    pub(super) entry: Option<usize>,
    pub(super) label: Option<String>,
    pub(super) handed: Handed,
    name: Arc<str>,
    declaring: Option<Buffer>,
    swapping: Option<Override>,
    removing: Option<Removing>,
}

impl Walk<'_> {
    pub(super) fn lines(&mut self, lines: &[&str]) {
        let Ini { source, document, .. } = self.ini;
        for (no, line) in lines.iter().copied().enumerate().filter(|(_, line)| !line.is_empty()) {
            match document.lines()[no].kind {
                Kind::Header { name } => {
                    self.leave();
                    self.enter(no, &source[name.from as usize..name.to as usize]);
                }
                Kind::Entry { key, value } => self.line(no, line, Some((unphased(&source[key.from as usize..key.to as usize]), &source[value.from as usize..value.to as usize]))),
                _ => self.line(no, line, None),
            }
        }
        self.leave();
    }

    fn leave(&mut self) {
        if let Some(buffer) = self.at.declaring.take().filter(|buffer| !buffer.file.is_empty()) {
            self.declared.insert(self.at.name.to_string(), buffer);
        }
        self.overrides.extend(self.at.swapping.take());
        self.removed.extend(self.at.removing.take().and_then(Removing::finish));
    }

    fn enter(&mut self, no: usize, spelled: &str) {
        let Ini { document, conditions, host, parts, .. } = self.ini;
        self.fills.section();
        let (settings, entry) = (Settings::of(document, no), conditions.entry(spelled));
        let name: Arc<str> = Arc::from(spelled.to_ascii_lowercase());
        self.lists.section(&name);
        let dressed = self.sections.dressed.get(&*name);
        let section = match parts.get(&*name).or(dressed.map(|(id, _)| id)) {
            Some(&part) => Section::Component(part),
            None => Section::classify(&name),
        };
        self.out.merged_skeleton |= host.framework().merger.as_ref().is_some_and(|merger| merger.is_skeleton(&name));
        let overrides = SectionKind::of(name.as_bytes()) == SectionKind::TextureOverride;
        if let Some(hash) = settings.hash().filter(|_| overrides) {
            self.out.hashes.insert(name.to_string(), hash);
        }
        if let Section::Component(id) = section {
            settings.claim(self.components.entry(id).or_insert(ComponentInfo { id, own: dressed.map(|(_, own)| own.clone()), ..Default::default() }));
        }
        let declaring = (section == Section::Resource).then(|| document.section_at(no as u32).map(|at| xxmi_world::buffer_at(document, at)).unwrap_or_default());
        if let Some(buffer) = declaring.as_ref().filter(|buffer| !buffer.file.is_empty()) {
            self.files.insert(name.clone(), buffer.file.clone());
        }
        let swapping = (section == Section::TextureOverride).then(|| Override::new(spelled, &settings));
        let removing = overrides.then(|| Removing::of(spelled, &settings, entry));
        self.at = At { section, entry, name, declaring, swapping, removing, ..At::default() };
    }

    fn line(&mut self, no: usize, line: &str, assign: Option<(&str, &str)>) {
        let Ini { conditions, namespace, .. } = self.ini;
        if let Some((key, value)) = assign {
            self.passes.extend(self.fills.line((conditions, no), key, value.trim(), namespace));
        }
        if let Some((slot, target)) = assign.and_then(binding) {
            let named = self.bound.entry(slot).or_default();
            match named.iter_mut().find(|(had, _)| *had == target) {
                Some((_, times)) => *times += 1,
                None => named.push((target, 1)),
            }
        }
        if let Some(comment) = line.strip_prefix(';') {
            if let (Section::Component(_), Some(named)) = (self.at.section, strip_prefix_ci(comment.trim(), "Draw Component")) {
                self.at.label = part_label(named);
            }
            return;
        }
        if line.starts_with('#') {
            return;
        }
        self.role(no, assign);
        self.at.handed.line(assign, no);
        self.effect(no, assign);
        for (entry, component) in counted::drawing(self.at.section, (self.at.entry, &self.at.name), self.sections.followed, self.ini) {
            let Some(drawn) = assign else { continue };
            for call in counted::drawn(drawn, component, &mut self.at.label, (conditions, entry, no)) {
                self.sighted += 1;
                self.walked.push(Walked::new(call, (no, self.sighted), Entered { entry, line: no, beside: None, filed: None }, self.lists.here.clone()));
            }
        }
        match self.at.section {
            Section::Resource | Section::Constants => {}
            Section::Component(component) => self.part_line(no, component, assign),
            Section::TextureOverride => {
                self.sets.line(&self.at.name, assign);
                self.sets.run(&self.at.name, assign);
                if let (Some(open), Some((key, value))) = (self.at.swapping.as_mut(), assign) {
                    open.read(key, value, (self.at.entry, no), &|| conditions.within(self.at.entry, no));
                }
            }
            Section::Other => {
                self.sets.line(&self.at.name, assign);
                self.sets.index_line(assign);
                self.sets.run(&self.at.name, assign);
                if let Some((_, value)) = assign.filter(|(key, _)| xxmi_syntax::statement::run_phase(key.as_bytes()).is_some()) {
                    self.lists.run(&self.target(value), no, None, || conditions.line(no));
                }
                self.lists.line(assign, no);
            }
        }
        if let (Some(open), Some((key, value))) = (self.at.removing.as_mut(), assign) {
            open.read(key, value, &|| conditions.within(self.at.entry, no));
        }
    }

    fn role(&mut self, no: usize, assign: Option<(&str, &str)>) {
        let Ini { conditions, host, .. } = self.ini;
        if let Some((slot, target)) = assign.and_then(slot_binding) {
            if let Some(role) = host.framework().numbered_at(slot) {
                self.at.handed.says(xxmi_handed::sheet(role), &target, no);
            }
            return;
        }
        let Some(said) = assign.and_then(xxmi_program::declared_role_of) else { return };
        let Some(role) = host.framework().role_of(&said.namespace, &said.spelled) else { return };
        let home = self.home();
        self.at.handed.says(xxmi_handed::sheet(role), &said.target, no);
        self.roles.declare(role, said.target, &conditions.line(no), home);
    }

    fn effect(&mut self, no: usize, assign: Option<(&str, &str)>) {
        let (ini, entry) = (self.ini, self.at.entry);
        let Some((_, value)) = assign.filter(|(key, _)| xxmi_syntax::statement::run_phase(key.as_bytes()).is_some()) else { return };
        let target = self.target(value);
        if ini.host.framework().numbers(&target).is_empty() {
            return;
        }
        let home = self.home();
        match home {
            Some(Home::Component(_)) => self.effects.run(ini.host.framework(), (&target, no), home.as_ref(), &mut self.at.handed, |line| ini.conditions.within(entry, line)),
            _ => self.effects.run(ini.host.framework(), (&target, no), home.as_ref(), &mut self.at.handed, |line| ini.conditions.line(line)),
        }
    }

    fn home(&self) -> Option<Home> {
        match (self.at.section, &self.lists.current) {
            (Section::Component(id), _) => Some(Home::Component(id)),
            (_, Some(list)) => Some(Home::List(list.clone())),
            _ => None,
        }
    }

    fn part_line(&mut self, no: usize, component: u32, assign: Option<(&str, &str)>) {
        let (conditions, entry) = (self.ini.conditions, self.at.entry);
        self.sets.part_line(component, assign);
        let Some((key, value)) = assign else { return };
        if let Some(info) = self.components.get_mut(&component) {
            component::claim((key, value), self.ini.host.framework().merger.as_ref(), info, || conditions.within(entry, no).is_always());
        }
        if xxmi_syntax::statement::run_phase(key.as_bytes()).is_some() {
            self.run(no, component, value);
        }
        if let Some((slot, target)) = slot_binding((key, value)) {
            lists::state(&mut self.slots, target, slot, component, conditions.within(entry, no));
        }
    }
}
