// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the resources of every ini read beside one declare, by the name each is registered by.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use xxmi_syntax::{statement::Hands, Document, Fate, Kind, SectionKind, Span};

use super::loaded::Loaded;

#[derive(Default)]
pub(super) struct Resources {
    folders: Vec<String>,
    files: BTreeMap<String, (usize, String)>,
    buffers: BTreeMap<String, (usize, super::Buffer)>,
    sizes: BTreeMap<String, super::Array>,
    rows: BTreeMap<String, (String, xxmi_syntax::Rows)>,
    shapes: BTreeMap<String, super::Buffer>,
    copies: BTreeMap<String, String>,
    described: BTreeMap<String, String>,
}

impl Resources {
    pub(super) fn of(loaded: Loaded) -> Self {
        let folders = loaded.paths.iter().map(|path| path.rsplit_once(['\\', '/']).map_or("", |(folder, _)| folder).to_string()).collect();
        let mut out = Self { folders, ..Self::default() };
        for (at, ((source, document), file)) in loaded.sources.iter().zip(loaded.documents).zip(loaded.registered).enumerate() {
            let namespace = file.namespace.as_deref();
            out.shaped(source, document, namespace);
            if let Some(namespace) = namespace {
                out.declares(at, (source, document), (namespace, &file.repeated));
            }
        }
        out
    }

    fn shaped(&mut self, source: &str, document: &Document, namespace: Option<&str>) {
        let across = |name: &str| xxmi_program::across(namespace, &name.to_ascii_lowercase());
        let text = |span: Span| &source[span.from as usize..span.to as usize];
        for (at, section) in document.sections().iter().enumerate().filter(|(_, section)| matches!(section.fate, Fate::Kept | Fate::Merged { .. })) {
            if matches!(SectionKind::of(text(section.name).as_bytes()), SectionKind::Resource | SectionKind::Pool) {
                self.shapes.entry(across(text(section.name))).or_insert_with(|| xxmi_world::buffer_at(document, at as u32));
            }
        }
        for line in document.lines() {
            let Kind::Entry { key, value } = line.kind else { continue };
            let key = xxmi_syntax::statement::unphased(text(key)).trim();
            if let (SectionKind::Resource, Some(copied)) = (SectionKind::of(key.as_bytes()), xxmi_syntax::value::copied(text(value).trim())) {
                let [from, to] = [copied.source, key].map(across);
                match copied.hands {
                    Hands::Description => self.described.entry(to).or_insert(from),
                    _ => self.copies.entry(from).or_insert(to),
                };
            }
        }
    }

    fn declares(&mut self, file: usize, (source, document): (&str, &Document), (namespace, repeated): (&str, &BTreeSet<u32>)) {
        let text = |span: Span| &source[span.from as usize..span.to as usize];
        for (at, section) in document.sections().iter().enumerate().filter(|(_, section)| section.fate == Fate::Kept && !repeated.contains(&section.header)) {
            let (at, name) = (at as u32, text(section.name).to_ascii_lowercase());
            let kind = SectionKind::of(name.as_bytes());
            if !matches!(kind, SectionKind::Resource | SectionKind::Pool) {
                continue;
            }
            let (declared, across) = (xxmi_syntax::resource_at(document, at), xxmi_program::across(Some(namespace), &name));
            if document.setting(at, "array").is_some() {
                if let Some(array) = super::Array::of(&declared) {
                    self.sizes.entry(across.clone()).or_insert(array);
                }
                if let Some(rows) = super::declared::named(document, at, xxmi_syntax::Resource::rows) {
                    self.rows.entry(across.clone()).or_insert(rows);
                }
            }
            if let (SectionKind::Resource, Some(_)) = (kind, document.setting(at, "filename")) {
                let buffer = super::Buffer::from(&declared);
                if !buffer.file.is_empty() {
                    self.buffers.entry(across.clone()).or_insert((file, buffer));
                }
                if let Some(named) = declared.file {
                    self.files.entry(across).or_insert((file, named));
                }
            }
        }
    }

    pub(super) fn shape(&self, resource: &str) -> Option<&super::Buffer> {
        let stated = |name: &str| self.shapes.get(name).filter(|shape| shape.stride != 0);
        let shape = |name: &str| stated(name).or_else(|| stated(self.described.get(name)?));
        self.copies.get(resource).and_then(|target| shape(target)).or_else(|| shape(resource))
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
        self.is_beside(name, here).then(|| self.moved(name, here))?
    }

    pub(super) fn declared(&self, name: &str, namespace: Option<&str>) -> Option<&super::Buffer> {
        self.buffers.get(name).or_else(|| self.buffers.get(&xxmi_program::across(namespace, name))).map(|(_, buffer)| buffer)
    }

    pub(super) fn moved_here(&self, at: usize, here: usize, file: &str) -> String {
        match (self.folders.get(at), self.folders.get(here)) {
            (Some(there), Some(here)) => xxmi_syntax::link::moved(there, here, file),
            _ => file.to_string(),
        }
    }

    pub(super) fn moved(&self, name: &str, here: usize) -> Option<super::Buffer> {
        let (at, buffer) = self.buffers.get(name)?;
        Some(super::Buffer { file: self.moved_here(*at, here, &buffer.file), ..buffer.clone() })
    }

    pub(super) fn size(&self, name: &str) -> Option<&super::Array> {
        self.sizes.get(name)
    }

    pub(super) fn rows(&self, name: &str) -> Option<&(String, xxmi_syntax::Rows)> {
        let spelled = |key: &str| xxmi_syntax::namespace::unqualified(key);
        self.rows.get(name).filter(|_| self.shapes.keys().all(|key| key == name || spelled(key) != spelled(name)))
    }
}
