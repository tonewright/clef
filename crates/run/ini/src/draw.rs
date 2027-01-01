// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a mod's ini says to *draw*, and out of which buffers.
//!
//! Apart from what a scan reads of a mod, which every ini of a library pays for and none of what is here is needed in.
//!
//! Three things come out: the buffers its `[Resource*]` sections declare ([`BufferSet`]), whatever their files are called;
//! every `drawindexed` of a component, with the condition it hangs under ([`DrawCall`]); and the `[Constants]` globals
//! with their declared values ([`xxmi_answer::draws::Constant`]), so that a caller can seed a state.
//!
//! The conditions are no feature of toggles: the branches of one `if` draw over the same triangles, so whoever draws every
//! range it finds draws some of them several times.

mod component;
#[cfg(test)]
mod captured_tests;
mod constants;
pub(crate) mod dressed;
mod scenes;
mod sets;
mod texture;

#[cfg(test)]
use xxmi_logic::{Compare, Term};
#[cfg(test)]
use xxmi_answer::{draws::Constant, component::Held, shaded::{Input, Param, ShaderBuffer}};

pub(crate) use xxmi_answer::component::{ComponentInfo, Computes, Reached};
pub(crate) use xxmi_answer::call::{Bound, DrawCall, Over, Skeleton, Slot, Slots, Stood};
pub(crate) use xxmi_answer::draws::{BufferSet, DrawSource, Draws, GameRange, Redrawn, Trim, STREAMS};
pub(crate) use xxmi_answer::draws::Array;
pub(crate) use xxmi_remaps::{Gather, Remaps};
pub(crate) use xxmi_logic::Condition;
use xxmi_world::{Asking, Silent};
use xxmi_syntax::draw_lines;
pub(crate) use texture::TextureBinding;
pub(crate) use xxmi_syntax::value::copy_source;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use xxmi_framework_table::Framework;
pub(crate) use xxmi_blend::Fade;

use xxmi_syntax::{ascii::strip_prefix_ci, kept, Register, SectionKind, Stage};

pub(crate) use xxmi_world::Buffer;

/// Read one ini's draw calls, buffer declarations and constants, as the framework the mod is written for loads it.
///
/// Permissive: unknown sections and
/// directives are skipped rather than rejected. Each condition is over the
/// variables this ini moves; [`draws_of`] reads a mod's inis together.
pub fn draws(framework: &Framework, source: &str) -> Draws {
    draws_of(framework, &[source]).pop().unwrap_or_default()
}

/// Every ini of one mod, read together, so a variable one of them moves is an
/// input wherever another tests it.
pub fn draws_of(framework: &Framework, sources: &[&str]) -> Vec<Draws> {
    let sources: Vec<Cow<str>> = sources.iter().map(|s| s.strip_prefix('\u{feff}').unwrap_or(s)).map(|s| xxmi_syntax::repeats::apart(s).map_or(Cow::Borrowed(s), Cow::Owned)).collect();
    let sources: Vec<&str> = sources.iter().map(|s| &**s).collect();
    let set = linked(sources.iter().enumerate().map(|(at, source)| (format!("{at}.ini"), *source)));
    let documents: Vec<&xxmi_syntax::Document> = set.files().iter().map(|file| &file.document).collect();
    let programs = xxmi_program::derived::shader_derived(sources.iter().zip(&documents).map(|(source, document)| xxmi_program::read_document(source, document, &xxmi_syntax::Optimistic)).collect());
    let registered: Vec<kept::Registered> = (0..sources.len() as u32).map(|file| kept::registered(&set, file)).collect();
    let loaded = loaded::Loaded {
        framework,
        sources: &sources,
        documents: &documents,
        registered: &registered,
        paths: &vec![""; sources.len()],
        own: sources.len(),
        drawn: &sources.iter().flat_map(|source| dressed::drawn(framework, source)).collect(),
        worked: &xxmi_eval::load_set::Worked::default(),
        asking: &Asking::new(&Silent),
        theirs: &BTreeSet::new(),
    };
    loaded.draws(programs)
}

fn linked<'s>(files: impl Iterator<Item = (String, &'s str)>) -> xxmi_syntax::link::LoadSet<'s> {
    let origin = xxmi_syntax::Origin::Included;
    xxmi_syntax::link::LoadSet::new(files.map(|(path, source)| xxmi_syntax::link::File { path, document: xxmi_syntax::Document::parse(source.as_bytes(), origin), origin }).collect())
}

/// A mod's inis read together: what [`draws_of`] gives, and what it worked out on the way.
#[derive(Debug, Default)]
pub struct Together {
    /// Per ini, assignments resolved with the other loaded programs.
    pub assignments: Vec<xxmi_answer::stated::Assignments>,
    pub draws: Vec<Draws>,
    /// Per ini, each position of each `[Key*]`, by lowercased section, where one is not always taken or runs a list.
    pub keys: Vec<BTreeMap<String, Vec<xxmi_eval::Taken>>>,
    /// Each ini as the program the loader runs, its variables named as the mod reads them.
    pub programs: Vec<xxmi_program::Program>,
    /// Every variable of the mod, a detected one's default at rest.
    pub variables: Vec<xxmi_kinds::Variable>,
    /// Per ini, the menu the mod draws itself, a button at a time.
    pub menus: Vec<xxmi_menu::Menu>,
    /// Each texture an ini, or one read beside it, tags by hash, at each register it tests the tag at.
    pub tagged: BTreeSet<(u32, u32)>,
}

/// [`draws_of`], with every variable of the mod and when each key can be pressed, read as the loader reads the mod
/// beside `registries`: a name neither the mod's inis nor any of them holds is missing, and the line reading it refused.
///
/// `inis` are each ini's path relative to the loader's folder, which is its namespace where it declares none,
/// and its text; `beside` are the mod's other inis that write into them, read for what they write and never drawn.
/// `seen` is what the game binds at each register of the parts they draw, which a `ps-tN` test reads.
pub fn read_together_beside(
    framework: &Framework,
    registries: &[&xxmi_syntax::link::Registry],
    inis: &[(&str, &str)],
    beside: &[(&str, &str)],
    seen: &xxmi_facts::Seen,
    drawn: &BTreeSet<String>,
) -> Together {
    read_together_named(framework, registries, (inis, beside), (&Asking::new(seen), drawn), &|_, _| None, &xxmi_eval::load_set::Worked::default(), &BTreeSet::new())
}

/// Inis as their paths and texts.
pub type Inis<'a> = &'a [(&'a str, &'a str)];

pub use named::{draws_together_named, programs_named, read_together_named};

/// What an ini declares to draw with no condition worked out: every call,
/// texture and removal reads as always, and a draw whose range a variable gives is left out. For a caller asking what
/// a folder holds rather than when any of it is drawn.
pub fn shape(framework: &Framework, source: &str) -> Draws {
    draws_with(framework, source, &xxmi_eval::Conditions::none())
}

fn draws_with(framework: &Framework, source: &str, conditions: &xxmi_eval::Conditions) -> Draws {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let document = xxmi_syntax::Document::parse(source.as_bytes(), xxmi_syntax::Origin::Included);
    draws_in(source, &document, conditions, &xxmi_host::Scene::at_rest(framework), (&lists::Elsewhere::default(), 0), &BTreeSet::new())
}

#[derive(Debug)]
pub(crate) struct Claimed {
    name: String,
    spelled: String,
    numbered: Option<u32>,
    first: Option<u32>,
    claims: bool,
    skips: bool,
    hides: Option<bool>,
    draws: bool,
    hash: Option<String>,
    binds: bool,
    blocks: bool,
    swaps: bool,
    runs: Vec<String>,
}

// A bare `$var` is the file's namespace's global, and another ini or a host reads it by its full name. One the file
// never declares is a global of whoever did, and stays as written.
fn into_namespace(out: &mut Draws, namespace: Option<&str>) {
    let Some(namespace) = namespace else { return };
    let mine: BTreeSet<String> = out.constants.iter().map(|c| c.name.to_ascii_lowercase()).collect();
    let qualify = |name: &mut String| {
        if let Some(named) = blending::into_namespace(namespace, name, |low| mine.contains(low)) {
            *name = named;
        }
    };
    let qualify_condition = |c: &mut Condition| {
        *c = c.renamed(|name| {
            let mut name = name.to_string();
            qualify(&mut name);
            name
        });
    };

    for call in &mut out.calls {
        qualify_condition(&mut call.condition);
        if let Some(cut) = call.cut.as_mut() {
            qualify_condition(cut);
        }
        call.bound.iter_mut().flatten().for_each(|b| qualify_condition(&mut b.condition));
    }
    for statement in &mut out.statements {
        qualify_condition(&mut statement.condition);
    }
    for binding in &mut out.textures {
        qualify_condition(&mut binding.condition);
    }
    for removal in out.removals.iter_mut().chain(&mut out.skipped) {
        qualify_condition(&mut removal.condition);
    }
    // The declarations themselves last, because `mine` is read from them.
    for constant in &mut out.constants {
        qualify(&mut constant.name);
    }
}

fn slot_binding((key, value): (&str, &str)) -> Option<(u32, String)> {
    let Some((Register::Texture(Stage::Pixel), Some(slot))) = xxmi_syntax::slot(key) else { return None };
    let target = copy_source(value).unwrap_or_default().to_ascii_lowercase();
    xxmi_syntax::is_resource(&target).then_some((slot, target))
}

mod arms;
mod blending;
mod buffers;
mod counted;
mod joined;
mod lists;
mod loaded;
mod waiting;
#[cfg(test)]
mod composed_tests;
mod rested;
mod declared;
mod fills;
mod unread;
mod merges;
mod named;
mod importer;
mod ini;
mod overrides;
pub use overrides::ranges;
mod preceding;
mod repeated;
mod resources;
mod primary;
use importer::Pass;
pub use preceding::claims;
mod sourced;
mod shaded;
mod walk;
use walk::draws_in;
mod walked;
mod weighed;
pub(crate) use xxmi_shaded::Shaded;
mod handed;
mod removal;
pub(crate) use blending::{blending_sections, Blending};

#[derive(Clone, Copy, Default, PartialEq)]
enum Section {
    Constants,
    Component(u32),
    Resource,
    TextureOverride,
    #[default]
    Other,
}

impl Section {
    fn classify(name: &str) -> Self {
        match SectionKind::of(name.as_bytes()) {
            SectionKind::Constants => Self::Constants,
            SectionKind::TextureOverride => Self::TextureOverride,
            SectionKind::Resource => Self::Resource,
            _ => Self::Other,
        }
    }
}

fn binding((key, value): (&str, &str)) -> Option<((Register, u32), String)> {
    // Every line of every ini runs this: the first byte tells most of them without a copy.
    if !matches!(key.as_bytes().first().map(u8::to_ascii_lowercase), Some(b'i' | b'v')) {
        return None;
    }
    let slot = match xxmi_syntax::slot(key)? {
        (held @ (Register::Index | Register::Vertex), Some(at)) => (held, at),
        _ => return None,
    };
    Some((slot, copy_source(value)?.to_ascii_lowercase()))
}

pub(super) fn part_label(rest: &str) -> Option<String> {
    let rest = rest.trim();
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let tail = match rest[digits..].strip_prefix('.') {
        Some(tail) if tail.bytes().all(|b| b.is_ascii_digit()) => rest,
        Some(tail) => tail.trim_start_matches('.').trim_start(),
        None => rest,
    };

    (!tail.is_empty()).then(|| tail.to_string())
}

#[cfg(test)]
mod removal_tests;
#[cfg(test)]
mod repeats_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod value_tests;
