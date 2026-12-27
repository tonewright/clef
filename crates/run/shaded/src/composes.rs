// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The passes of a mod's inis that compose textures of its own, each ini's parts reading those any of them declares.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use xxmi_eval::Conditions;
use xxmi_host::Host;
use xxmi_program::Program;
use xxmi_syntax::kept::Registered;

use super::{Beside, Composed, Composing, Refused};

/// The passes composing textures each ini of a load set holds, beside the namespace it is registered under.
#[derive(Default)]
pub struct Composes(Vec<(Option<String>, Vec<Composing>)>);

impl Composes {
    /// Those `programs` hold, each read from its source, its document and its place in the load set.
    pub fn of(sources: &[&str], documents: &[&xxmi_syntax::Document], programs: &[Program], linked: &[Registered]) -> Self {
        let each = sources.iter().zip(documents).zip(programs).zip(linked);
        Self(each.map(|(((source, document), program), file)| (file.namespace.clone(), super::composing(program, (source, document)))).collect())
    }

    /// The name of each texture they draw into, by the resource as ini `here` spells it.
    pub fn textures(&self, here: usize) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        let space = self.0.get(here).and_then(|(namespace, _)| namespace.as_deref());
        let mut bare = BTreeMap::new();
        for (ini, (namespace, passes)) in self.0.iter().enumerate() {
            for (resource, name) in passes.iter().flat_map(Composing::textures) {
                out.insert(xxmi_program::across(namespace.as_deref(), resource), name.to_string());
                if ini == here {
                    bare.insert(resource.to_string(), name.to_string());
                } else if namespace.is_some() && namespace.as_deref() == space {
                    bare.entry(resource.to_string()).or_insert_with(|| name.to_string());
                }
            }
        }
        out.extend(bare);
        out
    }

    /// `files`, with each texture a pass of `read` draws under the resource holding it.
    pub fn filed<'f>(&self, here: usize, read: &[(String, Result<Composed, Refused>)], files: &'f BTreeMap<Arc<str>, String>) -> Cow<'f, BTreeMap<Arc<str>, String>> {
        let made = |name: &str| read.iter().filter_map(|(_, read)| read.as_ref().ok()).flat_map(|one| &one.into).any(|(_, made)| made.name == name);
        let mut out = Cow::Borrowed(files);
        for (resource, name) in self.textures(here).into_iter().filter(|(_, name)| made(name)) {
            if !out.contains_key(resource.as_str()) {
                out.to_mut().insert(resource.into(), xxmi_texture::spelled(&name));
            }
        }
        out
    }

    /// Each pass as the parts of ini `here` read it, by its section, or why it is not read.
    pub fn read(&self, here: usize, at: (&Conditions, &dyn Host), beside: &Beside) -> Vec<(String, Result<Composed, Refused>)> {
        let passes = self.0.iter().enumerate().flat_map(|(ini, (_, passes))| passes.iter().map(move |pass| (Some(ini).filter(|ini| *ini != here), pass)));
        let reached: Vec<(Option<usize>, &Composing)> = passes.filter(|(away, pass)| pass.reached(*away, at.0)).collect();
        let read = side_by_side::side_by_side(&reached, |&(away, pass)| Some((pass.section.clone(), pass.read(away, at, beside)?)));
        read.into_iter().flatten().collect()
    }
}
