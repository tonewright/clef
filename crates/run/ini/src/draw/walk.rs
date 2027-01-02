// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! One ini read for what it draws: its lines walked in the order they are written, then what the walk gathered settled
//! into the draws, a phase at a time.

use std::collections::{BTreeMap, BTreeSet};
use std::mem::take;
use std::sync::Arc;

use xxmi_eval::Conditions;
use xxmi_host::Host;
use xxmi_shaded::Beside;
use xxmi_syntax::{kept, Document, Register};
use xxmi_texture::roles::Roles;

use super::blending::{self, blending_sections, Blending};
use super::buffers::Buffers;
use super::importer::{importer_buffers, Pass};
use super::ini::Ini;
use super::lists::{Elsewhere, Lists, Slotted};
use super::overrides::Override;
use super::removal;
use super::sourced;
use super::walked::{self, Walked};
use super::{component, constants, declared, dressed, fills, into_namespace, joined, merges, preceding, primary, repeated, scenes, sets, shaded, texture, unread, Buffer, ComponentInfo, Condition, Draws, Remaps};

mod lines;
mod run;

pub(super) fn draws_in(source: &str, document: &Document, conditions: &Conditions, host: &dyn Host, (elsewhere, here): (&Elsewhere, usize), repeated: &BTreeSet<u32>) -> Draws {
    let (lines, namespace) = (kept::kept_beside(source, document, repeated), xxmi_syntax::namespace::of_document(document));
    let (mut blending, mut claimed) = blending_sections(source, document, &lines, host.framework().dresses);
    let own = elsewhere.resolve(super::lists::declared(source, document, repeated), namespace.as_deref(), &mut blending, &mut claimed);
    let followed = conditions.followed();
    let parts = blending::parts(&claimed, &blending, (elsewhere, &followed), &|name| merges::merges(conditions, host, name));
    let (dressed, swapping) = if host.framework().dresses { dressed::dressed(&claimed, &parts, &elsewhere.drawn) } else { Default::default() };
    let ini = Ini { source, document, namespace: namespace.as_deref(), conditions, host, elsewhere, here, parts: &parts };
    Walk::of(ini, Sections { own: &own, blending: &blending, dressed: &dressed, followed: &followed, swapping }).draws(&lines)
}

#[derive(Clone, Copy)]
struct Sections<'a> {
    own: &'a BTreeSet<String>,
    blending: &'a BTreeMap<String, Blending>,
    dressed: &'a BTreeMap<String, (u32, String)>,
    followed: &'a [(&'a str, &'a str)],
    swapping: Option<u32>,
}

struct Walk<'a> {
    ini: Ini<'a>,
    sections: Sections<'a>,
    at: lines::At,
    out: Draws,
    files: BTreeMap<Arc<str>, String>,
    overrides: Vec<Override>,
    slots: Slotted,
    part_runs: BTreeMap<u32, Vec<String>>,
    components: BTreeMap<u32, ComponentInfo>,
    roles: Roles,
    declared: BTreeMap<String, Buffer>,
    // The slot a line binds says what a buffer is, never its section's name: a packer names a section by a hash, and a
    // picture's may read like a vertex buffer's. Each name is counted, as two branches may bind one slot apart.
    bound: BTreeMap<(Register, u32), Vec<(String, u32)>>,
    fills: fills::Fills,
    passes: Vec<Pass>,
    walked: Vec<Walked>,
    sighted: usize,
    removed: Vec<removal::Read>,
    lists: Lists<'a>,
    sets: sets::Sets,
    effects: xxmi_handed::Effects,
}

impl<'a> Walk<'a> {
    fn of(ini: Ini<'a>, sections: Sections<'a>) -> Self {
        let Ini { source, document, conditions, .. } = ini;
        let out = Draws { constants: constants::read(source, document), spaces: xxmi_texture::spaces::read(document), given_up: conditions.given_up().to_vec(), ..Draws::default() };
        Walk {
            ini,
            sections,
            at: lines::At::default(),
            out,
            files: BTreeMap::new(),
            overrides: Vec::new(),
            slots: Slotted::new(),
            part_runs: BTreeMap::new(),
            components: BTreeMap::new(),
            roles: Roles::default(),
            declared: BTreeMap::new(),
            bound: BTreeMap::new(),
            fills: fills::Fills::default(),
            passes: Vec::new(),
            walked: Vec::new(),
            sighted: 0,
            removed: Vec::new(),
            lists: Lists::beside(ini.elsewhere),
            sets: sets::Sets::default(),
            effects: Default::default(),
        }
    }

    fn draws(mut self, lines: &[&str]) -> Draws {
        self.lines(lines);
        let armed = self.listed();
        let (files, buffers) = (take(&mut self.files), Buffers::new(take(&mut self.declared), take(&mut self.fills).filled()));
        let Ini { source, document, conditions, parts, .. } = self.ini;
        let beside = xxmi_shaded::beside(shaded::Placed { files: &files, buffers: &buffers, ini: self.ini }, (source, document), (conditions, parts));
        let layers = self.sourced(lines, &buffers, &beside);
        self.worn(&files, &armed, &beside);
        self.given_out(layers, &beside);
        into_namespace(&mut self.out, self.ini.namespace);
        self.out
    }

    fn target(&self, to: &str) -> String {
        self.ini.elsewhere.run_target(self.ini.namespace, self.sections.own, to)
    }

    fn listed(&mut self) -> BTreeMap<u32, repeated::Reach> {
        let Ini { conditions, host, elsewhere, namespace, here, .. } = self.ini;
        self.lists.state_binds(&mut self.slots, &mut self.overrides, conditions);
        elsewhere.resources.files_into(namespace, here, &mut self.files);
        let reaching = self.lists.reaching(&self.part_runs);
        elsewhere.state_roles(host, &reaching, &mut self.roles);
        self.roles.reach(&reaching);
        self.out.effects = take(&mut self.effects).read((self.ini.source, self.ini.document), &elsewhere.starts, &reaching);
        self.out.captured = self.lists.captured(namespace);
        self.lists.listed(host, &mut self.walked);
        repeated::reached(self.ini, &self.lists, self.sections.dressed)
    }

    fn sourced(&mut self, lines: &[&str], buffers: &Buffers, beside: &Beside) -> Vec<Walked> {
        let Ini { source, document, conditions, host, elsewhere, here, .. } = self.ini;
        let (remapped, ran) = xxmi_remaps::read(source, document, lines, (conditions, host.framework().remapper.as_ref()));
        let earlier = preceding::earlier(source, document, conditions);
        let (walked, redrawn, (waiting, by)) = sourced::sourced(take(&mut self.walked), &earlier, self.ini, buffers, &ran, beside);
        let out = &mut self.out;
        out.redrawn = redrawn;
        out.remaps = Remaps { waiting, ..ran.drawn(remapped, &by, &sourced::worn(&walked)) };
        for gather in &mut out.remaps.gathers {
            gather.refines = gather.shader.as_deref().zip(gather.map).filter(|_| gather.slots.is_some()).and_then(|(shader, (map, _))| elsewhere.refines(here, shader, map));
        }
        let layers;
        (self.walked, layers) = joined::joined(walked);
        self.standing();
        let out = &mut self.out;
        out.vertex_sets = self.sets.pair(&mut self.walked, &out.hashes, buffers);
        out.apart = self.sets.apart(&out.hashes, buffers);
        out.declared = declared::Declared::of(buffers.every());
        importer_buffers(out, &self.passes, host, buffers);
        primary::primary(out, &self.walked, &self.bound, buffers);
        layers
    }

    fn standing(&mut self) {
        let Ini { elsewhere, parts, .. } = self.ini;
        let Sections { own, blending, .. } = self.sections;
        let declared_here = |to: &str| own.contains(to) || elsewhere.names.contains(&self.target(to));
        let reached = |to: &str, when: &Condition, entry, leaf: &str| blending::ways(&self.target(to), when.clone(), blending, &elsewhere.lists, self.ini.hop(entry)).into_iter().find(|(to, _)| *to == leaf).map_or_else(Condition::never, |(_, when)| when);
        let uncounted = |to: &str, when: &Condition, entry| reached(to, when, entry, blending::UNCOUNTED);
        let skips = |to: &str, when: &Condition, entry| reached(to, when, entry, blending::SKIPS);
        let standing = removal::standing(&self.removed, (parts, &self.walked), &declared_here, (&uncounted, &skips));
        (self.out.removals, self.out.skipped, self.out.kept) = (standing.removals, standing.skipped, standing.kept);
    }

    fn worn(&mut self, files: &BTreeMap<Arc<str>, String>, armed: &BTreeMap<u32, repeated::Reach>, beside: &Beside) {
        let Ini { conditions, host, elsewhere, here, .. } = self.ini;
        let out = &mut self.out;
        out.resources = files.iter().map(|(name, file)| (name.to_string(), file.clone())).collect();
        out.composed = elsewhere.composes.read(here, (conditions, host), beside);
        let files = &*elsewhere.composes.filed(here, &out.composed, files);
        repeated::state(&mut self.slots, &mut self.walked, files, &self.overrides, self.ini.namespace, (armed, &mut self.components));
        texture::Stating { ini: self.ini, walked: &self.walked, files, roles: &self.roles, slots: &self.slots, runs: &self.part_runs }.state(out, take(&mut self.overrides));
    }

    fn given_out(&mut self, mut layers: Vec<Walked>, beside: &Beside) {
        let Ini { source, host, parts, .. } = self.ini;
        let out = &mut self.out;
        let mapped = component::mapped(self.ini, take(&mut self.components).into_values().collect());
        (out.components, out.skeleton) = merges::merged(self.ini, (&self.walked, &out.remaps.gathers), mapped);
        out.skeleton_before = out.skeleton.as_deref().and_then(|current| merges::before(self.ini, &out.components, current));
        out.merged_skeleton = out.merged_skeleton || out.skeleton.is_some() || host.framework().merger.as_ref().is_some_and(|merger| merger.named_away(source));
        texture::named::by_name(&mut out.textures, &mut out.statements, parts, host);
        if let Some(id) = self.sections.swapping {
            out.textures.iter_mut().filter(|bound| bound.components.is_empty()).for_each(|bound| bound.components = vec![id]);
        }
        let placed = unread::marked(out, self.ini, (&mut self.walked, &mut layers), beside, &self.passes);
        let scene = scenes::read(out, self.ini, &self.walked, beside, &self.passes);
        walked::given_out(out, take(&mut self.walked), layers);
        out.layers.extend(placed.into_iter().chain(scene));
    }
}
