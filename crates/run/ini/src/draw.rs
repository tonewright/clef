// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a mod's ini says to *draw*, and out of which buffers.
//!
//! A second pass over the same text as [`crate::parse`], deliberately not
//! folded into it. That one runs over every ini in the library on every scan —
//! 1,089 files in 42 ms — and none of what is here is wanted until somebody
//! opens a preview. Keeping them apart means the scan does not pay for the
//! preview, and the preview gets the whole answer rather than the part a scan
//! could afford.
//!
//! Three things come out:
//!
//! - **[`BufferSet`]** — the `[Resource*Buffer]` declarations. Resolve buffers
//!   from these rather than from `Meshes/<Name>.buf`: one mod in a real library
//!   ships its buffers as GUID-named `.assets` files, and the conventional path
//!   misses 43 meshes in 912.
//! - **[`DrawCall`]** — every `drawindexed`, the component it belongs to, and
//!   the condition it hangs under.
//! - **[`Constant`]** — the `[Constants]` globals with their declared values,
//!   so a caller can seed a variable state correctly. 179 mods declare a
//!   non-zero default and drawing them as if it were zero shows the wrong
//!   variant.
//!
//! # Why the conditions matter
//!
//! They are not a toggles feature. 159 of 909 mods in a real library declare
//! `drawindexed` ranges that **overlap** — the worst covering 5.28 times its own
//! index buffer — because each branch of `if $skirt == 0 / elif … / else` draws
//! over the same geometry and only one branch runs. Anything that draws every
//! range it finds draws some triangles five times over.
//!
//! # What this deliberately does not collect
//!
//! `drawindexed` outside a `[TextureOverrideComponent*]` section. In a real
//! library that is 191 calls, every one of them in a `[CustomShader*]` section
//! re-drawing already-drawn geometry with alpha blending. They are an effect
//! applied to a component, not a component, and collecting them would
//! double-draw the parts that have one.

mod component;
#[cfg(test)]
mod captured_tests;
mod constants;
pub(crate) mod dressed;
mod sets;
pub mod texture;

pub use component::{ComponentInfo, Computes, Copied, Held, Merge, Params, Reached};
pub use xxmi_settle::Lane;
pub use constants::Constant;
pub use declared::{Array, Declared};
pub use xxmi_remaps::{Gather, Length, Remaps};
pub use sets::{prefix, BoundApart, VertexSet};
pub use xxmi_logic::{Compare, Condition, Term};
use xxmi_syntax::draw_lines;
pub use xxmi_syntax::draw_line_numbers;
pub use texture::{Placement, Role, Statement, TextureBinding, TextureSlot};
pub(crate) use xxmi_syntax::value::copy_source;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use xxmi_eval::Framework;
pub use xxmi_blend::Fade;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use xxmi_syntax::ascii::strip_prefix_ci;
use xxmi_syntax::kept;
use xxmi_syntax::{Register, SectionKind, Stage};

/// The buffers an ini declares: the vertex buffers by the slot its draws bind them to, the index buffer, and the
/// importer's tables by the register of the pass that reads them.
///
/// What a slot holds is the game's vertex format's to say, and nothing here opens any of them — a section name and a
/// filename is all an ini has to give, and reading them is the caller's half of the job.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BufferSet {
    pub index: Option<Buffer>,
    /// `vb0`, `vb1` and so on: each slot a draw binds a file to.
    pub vertex: BTreeMap<u32, Buffer>,
    /// The full bone ids, for a skeleton with more than 255 bones.
    ///
    /// The blend stream stores an id in one byte, so bone 261 is written as 5. A mod
    /// whose merged skeleton overflows that ships this alongside — sixteen bits
    /// per influence — and the game reconstructs the real buffer at draw time.
    /// 278 of 924 meshes in a real library have one, and reading their blend
    /// buffer without it puts every high-numbered bone on the wrong joint.
    pub blend_remap: Option<Buffer>,
    /// Which bone each slot of a remapped component's skeleton is drawn from.
    ///
    /// A component whose bones do not fit one byte is drawn against a
    /// *rebuilt* skeleton rather than the merged one, and this table is how it
    /// is rebuilt: one map per remapped component, each entry naming the merged
    /// skeleton's bone that slot takes. Which makes it the second place a
    /// vertex group is numbered, and the reason a renumbering has to reach it —
    /// see [`crate::draw::BufferSet::blend_remap`].
    pub blend_forward: Option<Buffer>,
    /// The other way through the same table: which slot of a rebuilt palette a merged bone sits in, which is what
    /// the pass rewriting a blend buffer looks each influence up in.
    pub blend_reverse: Option<Buffer>,
    /// Each blend file a remap pass rewrites through a table of full ids of its own, by its file as written,
    /// lowercased, with that table: a run's own blend stream is read through its table, not [`Self::blend_remap`].
    pub blend_remaps: BTreeMap<String, Buffer>,
    /// Each blend file a remap pass rewrites, keyed as [`Self::blend_remaps`], with the table of slots it reads it through.
    pub blend_reverses: BTreeMap<String, Option<Buffer>>,
    /// The three the morphs live in, declared by 685 of 927 inis.
    ///
    /// Read together or not at all: the offsets say where a key's entries
    /// begin, the ids say which vertex each moves, and the third says how far.
    /// Any one alone describes nothing.
    pub shape_offset: Option<Buffer>,
    pub shape_vertex_id: Option<Buffer>,
    pub shape_vertex_offset: Option<Buffer>,
}

/// One `[Resource*Buffer]` section.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Buffer {
    /// As written, relative to the ini's own folder. Forward slashes, usually.
    pub file: String,
    /// The DXGI name, verbatim. Not parsed here: what the names mean is
    /// `wwmi-mesh`'s subject, and this crate is about the text.
    pub format: String,
    /// Zero when the section declared none, which real inis do.
    pub stride: u32,
    /// The `type` it declares, verbatim; empty where it declares none.
    #[serde(default)]
    pub kind: String,
}

/// How many vertex buffers a draw is read with, `vb0` to `vb4`: the streams every XXMI exporter writes.
pub const STREAMS: usize = 5;

/// The buffers one draw reads, as the command lists that ran before it bound them.
///
/// `None` in a slot is a buffer no line bound to a file there: the game's own, or one a compute pass fills.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DrawSource {
    /// `ib`.
    pub index: Option<Buffer>,
    /// `vb0` to `vb4`, by slot.
    pub vertex: [Option<Buffer>; STREAMS],
}

/// Read one ini's draw calls, buffer declarations and constants, as the framework the mod is written for loads it.
///
/// Permissive in the same way [`crate::parse`] is: unknown sections and
/// directives are skipped rather than rejected. Each condition is over the
/// variables this ini moves; [`draws_of`] reads a mod's inis together.
pub fn draws(framework: &Framework, source: &str) -> Draws {
    draws_of(framework, &[source]).pop().unwrap_or_default()
}

/// Every ini of one mod, read together, so a variable one of them moves is an
/// input wherever another tests it.
pub fn draws_of(framework: &Framework, sources: &[&str]) -> Vec<Draws> {
    let sources: Vec<&str> = sources.iter().map(|s| s.strip_prefix('\u{feff}').unwrap_or(s)).collect();
    let set = linked(sources.iter().enumerate().map(|(at, source)| (format!("{at}.ini"), *source)));
    let documents: Vec<&xxmi_syntax::Document> = set.files().iter().map(|file| &file.document).collect();
    let programs = xxmi_eval::derived::shader_derived(sources.iter().zip(&documents).map(|(source, document)| xxmi_eval::read_document(source, document, &xxmi_syntax::Optimistic)).collect());
    let registered: Vec<kept::Registered> = (0..sources.len() as u32).map(|file| kept::registered(&set, file)).collect();
    let own = sources.len();
    let drawn = sources.iter().flat_map(|source| dressed::drawn(framework, source)).collect();
    together(framework, &sources, (&documents, &registered), &vec![""; own], programs, false, (own, &drawn), (&xxmi_eval::load_set::Worked::default(), None, &BTreeSet::new())).0.0
}

fn linked<'s>(files: impl Iterator<Item = (String, &'s str)>) -> xxmi_syntax::link::LoadSet<'s> {
    let origin = xxmi_syntax::Origin::Included;
    xxmi_syntax::link::LoadSet::new(files.map(|(path, source)| xxmi_syntax::link::File { path, document: xxmi_syntax::Document::parse(source.as_bytes(), origin), origin }).collect())
}

/// A mod's inis read together: what [`draws_of`] gives, and what it worked out on the way.
#[derive(Debug, Default)]
pub struct Together {
    pub draws: Vec<Draws>,
    /// Per ini, each position of each `[Key*]`, by lowercased section, where one is not always taken or runs a list.
    pub keys: Vec<BTreeMap<String, Vec<xxmi_eval::Taken>>>,
    /// Each ini as the program the loader runs, its variables named as the mod reads them.
    pub programs: Vec<xxmi_eval::Program>,
    /// Every variable of the mod, a detected one's default at rest.
    pub variables: Vec<xxmi_kinds::Variable>,
    /// Per ini, the menu the mod draws itself, a button at a time.
    pub menus: Vec<xxmi_eval::Menu>,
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
    seen: &xxmi_eval::Seen,
    drawn: &BTreeSet<String>,
) -> Together {
    read_together_named(framework, registries, (inis, beside), (seen, drawn), &|_, _| None, (&xxmi_eval::load_set::Worked::default(), None), &BTreeSet::new())
}

/// Inis as their paths and texts.
pub type Inis<'a> = &'a [(&'a str, &'a str)];

pub use lanes::{AtRest, Lanes, Laying, Lays, Proven, Refines};
pub use xxmi_eval::Weighs;
pub use named::{draws_together_named, read_together_named};

type Loaded<'a, 's> = (&'a [&'a xxmi_syntax::Document<'s>], &'a [kept::Registered]);

fn finish_together(framework: &Framework, sources: &[&str], documents: Loaded, paths: &[&str], programs: Vec<xxmi_eval::Program>, (own, drawn): (usize, &BTreeSet<String>), worked: (&xxmi_eval::load_set::Worked, Option<&Proven>, &BTreeSet<String>)) -> Together {
    let ((mut draws, programs, mut variables), mut menus) = together(framework, sources, documents, paths, programs, true, (own, drawn), worked);
    menus.truncate(own);
    for (read, menu) in draws.iter_mut().zip(&menus) {
        read.given_up.extend(menu.given_up.iter().cloned());
        read.given_up.sort_unstable();
        read.given_up.dedup();
    }
    let every: Vec<&xxmi_eval::Program> = programs.iter().map(|(p, _)| p).collect();
    xxmi_settle::at_rest(framework, &every, &mut variables);
    xxmi_settle::weights(framework, &every, &mut variables);
    let tagged = every.iter().flat_map(|program| program.tags_tested()).collect();
    let (programs, keys) = programs.into_iter().take(own).unzip();
    Together { draws, keys, programs, variables, menus, tagged }
}

type Keyed = (xxmi_eval::Program, BTreeMap<String, Vec<xxmi_eval::Taken>>);

type Told = (Vec<Draws>, Vec<Keyed>, Vec<xxmi_kinds::Variable>);

#[allow(clippy::too_many_arguments)]
fn together(
    framework: &Framework,
    sources: &[&str],
    (documents, registered): Loaded,
    paths: &[&str],
    programs: Vec<xxmi_eval::Program>,
    keyed: bool,
    (own, drawn): (usize, &BTreeSet<String>),
    (worked, rest, theirs): (&xxmi_eval::load_set::Worked, Option<&Proven>, &BTreeSet<String>),
) -> (Told, Vec<xxmi_eval::Menu>) {
    use xxmi_eval::Scene;
    use xxmi_kinds::inputs;
    let (variables, clicks) = lanes::clicked(framework, &programs.iter().collect::<Vec<_>>(), (documents, paths), (rest, theirs));
    let inputs = xxmi_eval::Inputs { theirs: variables.iter().map(|v| &v.name).filter(|name| xxmi_syntax::namespace::of_variable(name).is_some_and(|(ns, _)| theirs.contains(ns))).cloned().collect(), ..inputs(&variables, &Scene::at_rest(framework)) };
    let mut read = Vec::with_capacity(sources.len());
    let ((found, draws), buttons) = rested::chosen(framework, sources, (documents, registered), (&programs, paths), (own, drawn, keyed), (&variables, &clicks), (inputs, worked, rest));
    for (at, (program, conditions)) in programs.into_iter().zip(found).enumerate() {
        if at >= own {
            read.push((program, BTreeMap::new()));
            continue;
        }
        let keys = if keyed {
            program.keys().iter().map(|k| (k.section.clone(), conditions.taken(&k.section))).filter(|(_, c)| c.iter().any(|t| !t.guard.is_always() || !t.groups.is_empty() || !t.unsaid.is_empty() || t.on_screen || t.runs)).collect()
        } else {
            BTreeMap::new()
        };
        read.push((program, keys));
    }
    ((draws, read, variables), buttons)
}

/// What an ini declares to draw with no condition worked out: every call,
/// texture and removal reads as always, and a draw whose range a variable gives is left out. For a caller asking what
/// a folder holds rather than when any of it is drawn.
pub fn shape(framework: &Framework, source: &str) -> Draws {
    draws_with(framework, source, &xxmi_eval::Conditions::none())
}

/// [`draws`], each line under the condition `conditions` has for it.
pub fn draws_with(framework: &Framework, source: &str, conditions: &xxmi_eval::Conditions) -> Draws {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let document = xxmi_syntax::Document::parse(source.as_bytes(), xxmi_syntax::Origin::Included);
    draws_in(source, &document, conditions, &xxmi_eval::Scene::at_rest(framework), (&lists::Elsewhere::default(), 0), &BTreeSet::new())
}

/// [`draws_with`] over a document already parsed from `source`, which starts after any byte-order mark, beside the
/// lists the mod's inis declare in a namespace of their own.
fn draws_in(
    source: &str,
    document: &xxmi_syntax::Document,
    conditions: &xxmi_eval::Conditions,
    host: &dyn xxmi_eval::Host,
    (elsewhere, here): (&lists::Elsewhere, usize),
    repeated: &BTreeSet<u32>,
) -> Draws {
    // The lines the loader keeps, by number, once for every walk below; what it discards reads as empty.
    let (lines, namespace) = (kept::kept_beside(source, document, repeated), xxmi_syntax::namespace::of_document(document));

    // Ahead of the walk: a component's `run` routinely names a section
    // declared further down, and an ini is under no obligation to be in
    // dependency order.
    let (mut blending, mut claimed) = blending_sections(source, document, &lines, host.dresses());
    let own = elsewhere.resolve(lists::declared(source, document, repeated), namespace.as_deref(), &mut blending, &mut claimed);
    // Which override sections are this mesh's parts, and which part each is, before the walk reaches any of them.
    let merges = |name: &str| merges::merges(conditions, host, name);
    let followed = conditions.followed();
    let parts = blending::parts(&claimed, &blending, (elsewhere, &followed), &merges);
    let (dressed, swapping) = if host.dresses() { dressed::dressed(&claimed, &parts, &elsewhere.drawn) } else { Default::default() };
    let mut out = Draws { constants: constants::read(source, document), spaces: xxmi_texture::spaces::read(document), given_up: conditions.given_up().to_vec(), ..Draws::default() };
    let mut section = Section::Other;
    // Where the loader enters the section a line is in, for the conditions the line ran under there.
    let mut current = None;
    let hop = |entry: Option<usize>| move |run: &blending::Run| run.there.clone().unwrap_or_else(|| conditions.within(entry, run.at));
    let mut resource: Option<(Arc<str>, Buffer)> = None;
    let mut label: Option<String> = None;

    // Every `[Resource*]` filename, and every `[TextureOverride*]` that names
    // one. Joined at the end rather than as they are met, because an override
    // may name a resource the ini has not reached yet.
    let mut files: BTreeMap<Arc<str>, String> = BTreeMap::new();
    let mut overrides: Vec<Override> = Vec::new();
    // Resource name to every `(slot, component)` it was bound at, with the
    // branch the line sat in. A mod that binds one file in two components
    // states it twice, and keeping only the first left the second component
    // holding whatever was there.
    let mut slots: BTreeMap<String, Vec<(u32, u32, Condition)>> = BTreeMap::new();
    // The libraries each part runs, for the registers one of them declares. See [`xxmi_eval::Host::sheet`].
    let mut part_runs: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    let mut pending: Option<Override> = None;
    let mut components: BTreeMap<u32, ComponentInfo> = BTreeMap::new();
    // The section a `hash =` currently belongs to, for the ones a re-export
    // asks for by name.
    let mut named: Option<Arc<str>> = None;
    let mut listed: Option<Arc<str>> = None;
    // What authors declared about their resources, by the resource named.
    // Gathered across the whole file rather than per section: a mod may state a
    // role beside the draw call, at the top of a `[TextureOverride*]`, or at no
    // section depth at all, and all three appear in a real library.
    let mut roles = Roles::default();
    // Every `[Resource*]` that names a file, under its own name, so a binding
    // can be followed to it. Kept beside `finish_resource`'s filing rather than
    // instead of it: a mod may declare a buffer and never bind it in this file.
    let mut declared: BTreeMap<String, Buffer> = BTreeMap::new();
    // `ib = ResourceIndexBuffer`, `vb2 = Resource_66e5578f`.
    //
    // **The slot is the authority on what a buffer is.** `ib` and `vb0`..`vb4`
    // are the game's own input layout and 3DMigoto's own vocabulary; the
    // section's *name* is whatever an author or a packer chose. Over a real
    // library the two agree 6,345 times, the binding finds 19 buffers no name
    // does -- `Denia - Slap` ships every one of its under a content hash in
    // `Data/0f/d72ab396ae20.buf` -- and where they disagree, 22 times, the name
    // is wrong every time: a `[Resource...Color...]` naming a UI border PNG,
    // filed as the colour vertex buffer.
    //
    // `None` where the file binds one slot to two different resources: that is
    // two answers, and taking the textually last would be picking a branch of
    // an `if` at random. The role falls back to what the section names say.
    let mut bound: BTreeMap<(Register, u32), Vec<(String, u32)>> = BTreeMap::new();
    let mut fills = fills::Fills::default();
    // Every compute pass the file runs, with what each of its registers held: the importer's interfaces, which
    // the host reads the meaning of. See [`importer_buffers`].
    let mut passes: Vec<Pass> = Vec::new();
    // The file line each call was read from, in step with `out.calls`. Kept
    // beside them rather than in them because it is not what a caller wants —
    // the ordinal below is — and the two are only the same walk at the end.
    let mut read_at: Vec<usize> = Vec::new();
    // The section the loader entered to reach each call, in step with `read_at`, for the runs that bound its buffers.
    let mut entered: Vec<sourced::Entered> = Vec::new();
    let mut removing: Option<Removing> = None;
    let mut removed: Vec<removal::Read> = Vec::new();
    let mut handed = handed::Handed::default();
    let mut lists = lists::Lists::beside(elsewhere);
    let mut sets = sets::Sets::default();

    for (no, line) in lines.iter().copied().enumerate() {
        if line.is_empty() {
            continue;
        }
        // Split once, where the loader splits it: the document already holds the key and the value.
        let assign = match document.lines()[no].kind {
            xxmi_syntax::Kind::Entry { key, value } => {
                Some((&source[key.from as usize..key.to as usize], &source[value.from as usize..value.to as usize]))
            }
            _ => None,
        };
        // Anywhere at all. A binding sits in a `[CommandList*]` in every export
        // in a real library, and inside a conditional in most of them.
        if let Some((key, value)) = assign {
            passes.extend(fills.line((conditions, no), key, value.trim(), namespace.as_deref()));
        }
        if let Some((slot, target)) = assign.and_then(binding) {
            let named = bound.entry(slot).or_default();
            match named.iter_mut().find(|(had, _)| *had == target) {
                Some((_, times)) => *times += 1,
                None => named.push((target, 1)),
            }
        }

        let header = match document.lines()[no].kind {
            xxmi_syntax::Kind::Header { name } => Some(&source[name.from as usize..name.to as usize]),
            _ => None,
        };
        if let Some(name) = header {
            fills.section();
            finish_resource(&mut declared, resource.take());
            if let Some(done) = pending.take() {
                overrides.push(done);
            }
            removed.extend(removing.take().and_then(Removing::finish));
            let settings = overrides::Settings::of(document, no);
            current = conditions.entry(name);
            if SectionKind::of(name.as_bytes()) == SectionKind::TextureOverride {
                removing = Some(Removing::of(name, &settings, current));
            }
            handed = handed::Handed::default();
            label = None;
            // Folded once per section and *shared* by everything that keeps it: a header is read four ways
            // here and kept by three of them, and a fold apiece allocated four times a section over every ini
            // in a library.
            let lowered: Arc<str> = Arc::from(name.to_ascii_lowercase());
            lists.section(&lowered);
            section = match parts.get(&*lowered) {
                Some(&part) => Section::Component(part),
                None => match dressed.get(&*lowered) {
                    Some((id, _)) => Section::Component(*id),
                    None => Section::classify(lowered.clone()),
                },
            };
            out.merged_skeleton |= &*lowered == "resourcemergedskeleton";
            listed = Some(lowered.clone());
            let own = dressed.get(&*lowered).map(|(_, name)| name.clone());
            named = (SectionKind::of(lowered.as_bytes()) == SectionKind::TextureOverride).then_some(lowered);
            out.hashes.extend(named.as_ref().and_then(|name| Some((name.to_string(), settings.hash()?))));
            if let Section::Component(id) = section {
                settings.claim(components.entry(id).or_insert(ComponentInfo { id, own, ..Default::default() }));
            }
            match &section {
                Section::Resource(lowered) => {
                    let buffer = document.section_at(no as u32).map(|at| Buffer::declared(document, at)).unwrap_or_default();
                    if !buffer.file.is_empty() {
                        files.insert(lowered.clone(), buffer.file.clone());
                    }
                    resource = Some((lowered.clone(), buffer));
                }
                Section::TextureOverride => {
                    pending = Some(Override::new(name, &settings));
                }
                _ => {}
            }
            continue;
        }

        // A `; Draw Component …` comment names the draw below it, so comments
        // cannot simply be skipped the way the identity parser skips them.
        if let Some(comment) = line.strip_prefix(';') {
            if let Section::Component(_) = section {
                if let Some(rest) = strip_prefix_ci(comment.trim(), "Draw Component") {
                    label = part_label(rest);
                }
            }
            continue;
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        // Before the section match, because a role means the same thing
        // wherever it is written. *Which component* it is written in does not,
        // so the section is taken here too — see [`Declared::components`].
        let stated = assign.and_then(xxmi_eval::declared_role_of).and_then(|said| Some((host.role(&said.namespace, &said.spelled)?, said.target)));
        if let Some((role, target)) = stated {
            let home = match (&section, &lists.current) {
                (Section::Component(id), _) => Some(Home::Component(*id)),
                (_, Some(list)) => Some(Home::List(list.clone())),
                _ => None,
            };
            roles.declare(role, target, &conditions.line(no), home);
        }

        let drawing = counted::drawing(&section, (current, named.as_deref()), (&followed, &parts), conditions);
        let drew = (&mut out.calls, &mut read_at, &mut entered, &mut lists);
        counted::read(line, drawing, &mut label, (conditions, no), drew);
        match &section {
            Section::Resource(_) | Section::Constants => {}
            Section::Component(component) => {
                let component = *component;
                sets.part_line(component, assign);
                if let (Some(info), Some((key, value))) = (components.get_mut(&component), assign) {
                    component::claim(key, value, info, || conditions.within(current, no).is_always());
                }
                handed.line(assign, no);
                // `run = CustomShaderTransparency` where the component's own
                // `drawindexed` used to be. The draw lives in that section now,
                // so it is pulled back here — under this component, this
                // condition, and that section's opacity.
                if let Some((key, value)) = assign {
                    if xxmi_syntax::statement::run_phase(key.as_bytes()).is_some() {
                        let target = elsewhere.run_target(namespace.as_deref(), &own, value);
                        lists.run(&target, no, Some((component, current)), || conditions.within(current, no));
                        part_runs.entry(component).or_default().push(target.clone());
                        let composited = host.composites(&target).map(|opacity| handed.opacities(opacity, &conditions.within(current, no), |line| conditions.within(current, line)));
                        let (mut told, mut drew): (Option<(u32, u32, Option<String>)>, bool) = (None, false);
                        for (found, here) in elsewhere.reached(&blending, &target, conditions.within(current, no), hop(current)) {
                            if found.blends || composited.iter().flatten().any(|(fade, _)| fade.is_some()) {
                                if let Some(info) = components.get_mut(&component) {
                                    info.translucent = true;
                                }
                            }
                            drew |= !found.draws.is_empty();
                            for moved in &found.draws {
                                // A range this component hands the shader is drawn under the `run` that hands it: the
                                // shader's line is shared by every caller, each with its own range.
                                let by_variables = moved.handed();
                                let own = composited.is_none().then(|| moved.under(conditions, (current, no), &here)).flatten().map(|when| [(found.blends.then_some(found.fade), when)]);
                                for blending::Range { count, first: first_index, filed, when: ranged } in moved.ranges(conditions, current, no) {
                                    let mut named = None;
                                    for &(fade, ref condition) in composited.as_deref().or(own.as_ref().map(|one| &one[..])).unwrap_or_default() {
                                        let condition = &condition.and(&ranged);
                                        let told = told.get_or_insert_with(|| (first_index, count, label.take()));
                                        let label = named.get_or_insert_with(|| moved.label.clone().or_else(|| told.2.clone().filter(|_| (told.0, told.1) == (first_index, count)))).clone();
                                        let opacity = fade.and_then(Fade::opacity);
                                        out.calls.push(DrawCall { condition: condition.clone(), opacity, fade, base_vertex: moved.base, whole: moved.whole, composited: composited.is_some(), handed: (by_variables && !filed).then_some(entered.len()), ..DrawCall::drawn(component, first_index, count, label) });
                                        // The shader's own line, not the `run` that reached it. Changing this draw means
                                        // editing there, and two components running one section are two calls over one line.
                                        read_at.push(if moved.there.is_some() { no } else { moved.at });
                                        entered.push(moved.entered(conditions, current, no, filed));
                                        lists.drawn();
                                    }
                                }
                            }
                        }
                        label = label.filter(|_| !drew);
                    }
                }
                // `ps-t3 = ResourceTexture7` — the one place a mod states a
                // slot outright. 138 in a real library do.
                if let Some((slot, target)) = assign.and_then(slot_binding) {
                    lists::state(&mut slots, target, slot, component, conditions.within(current, no));
                }
            }
            Section::TextureOverride => {
                sets.line(named.as_deref().unwrap_or(""), assign);
                sets.run(named.as_deref().unwrap_or(""), assign);
                if let (Some(open), Some((key, value))) = (pending.as_mut(), assign) {
                    open.read(key, value, (current, no), &|| conditions.within(current, no));
                }
            }
            Section::Other => {
                sets.line(listed.as_deref().unwrap_or(""), assign);
                sets.index_line(assign);
                sets.run(listed.as_deref().unwrap_or(""), assign);
                if let Some((_, value)) = assign.filter(|(key, _)| xxmi_syntax::statement::run_phase(key.as_bytes()).is_some()) {
                    lists.run(&elsewhere.run_target(namespace.as_deref(), &own, value), no, None, || conditions.line(no));
                }
                lists.line(assign, no);
            }
        }
        if let (Some(open), Some((key, value))) = (removing.as_mut(), assign) {
            open.read(key, value, &|| conditions.within(current, no));
        }
    }
    finish_resource(&mut declared, resource.take());
    if let Some(done) = pending.take() {
        overrides.push(done);
    }
    removed.extend(removing.take().and_then(Removing::finish));
    lists.state_binds(&mut slots, &mut overrides, conditions);
    elsewhere.files_into(namespace.as_deref(), here, &mut files);
    let (reaching, armed) = (lists.reaching(&part_runs), repeated::reached(host, (document, namespace.as_deref()), &lists, (&parts, &dressed)));
    elsewhere.state_roles(host, &reaching, &mut roles);
    roles.reach(&reaching);
    out.captured = lists.captured(namespace.as_deref());
    lists.listed(host, &mut out.calls);
    let placed = |to: &str| elsewhere.run_target(namespace.as_deref(), &own, to);
    let declared_here = |to: &str| own.contains(to) || elsewhere.names.contains(&placed(to));
    let reached = |to: &str, when: &Condition, entry, leaf: &str| blending::ways(&placed(to), when.clone(), &blending, &elsewhere.lists, hop(entry)).into_iter().find(|(to, _)| *to == leaf).map_or_else(Condition::never, |(_, when)| when);
    let uncounted = |to: &str, when: &Condition, entry| reached(to, when, entry, blending::UNCOUNTED);
    let skips = |to: &str, when: &Condition, entry| reached(to, when, entry, blending::SKIPS);

    let (remapped, ran) = xxmi_remaps::read(source, document, &lines, conditions);
    let filled = fills.filled();
    // Only where a section states half a buffer. 927 of the library's inis state both for every one of
    // theirs, and building the table over them copied every buffer of every mod to answer nothing.
    let described = if declared.values().any(|b| b.format.is_empty() || b.stride == 0) { describes(&declared) } else { BTreeMap::new() };
    importer_buffers(&mut out, &passes, host, &declared, &filled, &described);

    // What each call draws from, and one call per buffers where its runs bind more than one.
    let beside = xxmi_shaded::beside(shaded::Placed { files: &files, filled: &filled, declared: &declared, namespace: namespace.as_deref(), inis: (elsewhere, here) }, (source, document), (conditions, &parts));
    let (calls, at, redrawn, (waiting, by)) = sourced::sourced(std::mem::take(&mut out.calls), &read_at, (&entered, &preceding::earlier(source, document, conditions)), conditions, host, &declared, (&filled, &ran), (&described, &beside, &parts, (elsewhere, here, namespace.as_deref())));
    out.redrawn = redrawn;
    out.remaps = Remaps { waiting, ..ran.drawn(remapped, &by, &sourced::worn(&calls)) };
    for gather in &mut out.remaps.gathers {
        gather.refines = gather.shader.as_deref().zip(gather.map).filter(|_| gather.slots.is_some()).and_then(|(shader, (map, _))| elsewhere.refines(here, shader, map));
    }
    let layered;
    (out.calls, read_at, out.layers, layered) = joined::joined(calls, at);
    let standing = removal::standing(removed, (&parts, &out.calls), &declared_here, (&uncounted, &skips));
    (out.removals, out.skipped, out.kept) = (standing.removals, standing.skipped, standing.kept);
    out.vertex_sets = sets.pair(&mut out.calls, &out.hashes, &declared, &filled, &described);
    out.apart = sets.apart(&out.hashes, &declared, &filled, &described);
    out.declared = declared::Declared::of(&declared);
    primary(&mut out, &bound, &declared, &filled, &described);
    out.resources = files.iter().map(|(name, file)| (name.to_string(), file.clone())).collect();
    out.composed = elsewhere.composes.read(here, (conditions, host), &beside);
    let files = elsewhere.composes.filed(here, &out.composed, &files);
    repeated::state(&mut slots, &mut out.calls, &files, &overrides, namespace.as_deref(), (&armed, &mut components));

    let mut claimed: BTreeSet<String> = BTreeSet::new();
    out.textures = overrides.into_iter().flat_map(|o| o.resolve(&files, &roles, &mut claimed, (conditions, namespace.as_deref()))).collect();

    // Every resource bound only through a shared library. Without these a
    // converted mod's textures are simply absent — 236 of 855 in a real
    // library — and the preview draws those components grey while the ini says
    // plainly what they are.
    //
    // Unconditional, because the assignment is what a caller is looking at: the
    // branch it sat under governs when the *draw* happens, and the same
    // resource is routinely assigned under several. Attributing one of them
    // would be picking a branch at random. The component section is not that
    // kind of fact — a branch says *when*, a component section says *which* —
    // so it is carried through.
    // Both in one pass, because both answer the same question about the same
    // resource and differ only in what they know: a role says what a texture is
    // and a `ps-tN` says which register it fills. A mod routinely says both
    // about one file, and `TextureBinding::key` keeps the two apart -- so
    // neither suppresses the other, and `claimed` is not consulted here for the
    // slot half. What it does still exclude is a resource an override already
    // accounted for, which would otherwise be read twice as a role.
    let named: BTreeSet<&String> = roles.targets().chain(slots.keys()).collect();
    for target in named {
        let Some(file) = texture::filed(target, files.get(target.as_str()).map(String::as_str)) else {
            continue;
        };

        // Every resource bound only through a shared library. Without these a
        // converted mod's textures are simply absent — 236 of 855 in a real
        // library — and the preview draws those components grey while the ini
        // says plainly what they are.
        //
        // Unconditional, because the assignment is what a caller is looking at:
        // the branch it sat under governs when the *draw* happens, and the same
        // resource is routinely assigned under several. Attributing one of them
        // would be picking a branch at random. The component section is not
        // that kind of fact — a branch says *when*, a component section says
        // *which* — so it is carried through.
        // The statements, whether or not an override already supplies the
        // file. These are the half that says what the slot *is*, and a mod
        // routinely says it once while switching the file underneath by hash
        // -- which is how most of a real library switches skins. Attaching a
        // role only to the variant that carried it left every other variant
        // unplaceable, with the answer sitting on the slot beside it.
        for declared in roles.of(target) {
            let components: Vec<u32> = declared.components.iter().copied().collect();
            out.statements.push(texture::Statement {
                resource: target.clone(),
                role: Some(declared.role),
                register: None,
                binds: texture::applied(&out.calls, declared.role, target, &components),
                components,
                condition: declared.when.clone(),
            });
        }
        for (slot, component, when) in slots.get(target).into_iter().flatten() {
            // A register RabbitFX's `Run` reads is a role, and the one the author
            // declared for the resource where there is one. Its own statement
            // either way: folded into the declaration it would move that
            // declaration's components and branch.
            // A register a library the part runs declares as a sheet is that sheet; one nobody speaks for is
            // stated as the register it is, and what the author said about the resource wins over both.
            let legacy = part_runs
                .get(component)
                .into_iter()
                .flatten()
                .find_map(|pass| host.sheet(pass, *slot)).or_else(|| roles.get(target).map_or_else(|| DrawCall::held(&out.calls, host.framework(), target, *component, *slot), |_| None))
                .map(|role| roles.get(target).map_or(role, |declared| declared.role));
            out.statements.push(texture::Statement {
                resource: target.clone(),
                role: legacy,
                register: legacy.is_none().then_some(*slot),
                // The section it was bound in, which is a fact about the draw
                // rather than a reading of the filename.
                components: vec![*component],
                condition: when.clone(),
                binds: true,
            });
        }

        // And the file itself, for a resource no `[TextureOverrideTexture*]`
        // accounts for. Without these a converted mod's textures are simply
        // absent -- 236 of 855 in a real library -- and the preview draws those
        // components grey while the ini says plainly what they are.
        //
        // Unconditional, because this binding is the resource's only file and
        // *when* it is live is the statement's question rather than its own.
        // A resource an override does claim gets its files from that override's
        // own branches; adding one here would be a second, always-live variant
        // that outranked every one of them.
        if let Some(declared) = roles.get(target) {
            if !claimed.contains(target) {
                out.textures.push(TextureBinding {
                    components: components_of(file, Some(declared)),
                    file: file.to_string(),
                    resource: target.clone(),
                    hash: None,
                    priority: 0,
                    section: String::new(),
                    role: Some(declared.role),
                    condition: Condition::always(),
                    // A role says what a texture is and the filename says where
                    // it is used. Neither states a register.
                    slot: None,
                });
            }
        }

        // RabbitFX's stable-slot wiring writes no `[TextureOverrideTexture*]`
        // at all -- `Rover - Black Stockings Alt` says so in a comment:
        // "Component 4 is bound by slot in [TextureOverrideComponent4] above".
        // Four of its textures were simply absent, and a slot the mod stated
        // outright is the least ambiguous thing an ini can say.
        for &(slot, component, _) in slots.get(target).into_iter().flatten() {
            out.textures.push(TextureBinding {
                // The section it was bound in, which is a fact about the draw
                // rather than a reading of the filename.
                components: vec![component],
                file: file.to_string(),
                resource: target.clone(),
                hash: None,
                priority: 0,
                section: String::new(),
                role: None,
                condition: Condition::always(),
                slot: Some(slot),
            });
        }
    }

    texture::held(&out.calls, &files, &claimed, namespace.as_deref(), (&mut out.statements, &mut out.textures));

    // Resolved now rather than inline, because a `ref` routinely names a
    // `[Resource*]` declared further down and an ini is under no obligation to
    // be in dependency order — the same reason the blending sections are
    // gathered in their own pass.
    let mapped = component::mapped(source, document, &parts, components.into_values().collect());
    (out.components, out.skeleton) = merges::merged(conditions, (&parts, host, &out.calls, &out.remaps.gathers), mapped);
    out.skeleton_before = out.skeleton.as_deref().and_then(|current| merges::before(conditions, (&parts, host), &out.components, current));
    out.merged_skeleton = out.merged_skeleton || out.skeleton.is_some() || crate::skeleton::reaches_another_namespace_s(source);
    texture::named::by_name(&mut out.textures, &mut out.statements, &parts, host);
    if let Some(id) = swapping {
        out.textures.iter_mut().filter(|bound| bound.components.is_empty()).for_each(|bound| bound.components = vec![id]);
    }

    unread::marked(&mut out, (&parts, &read_at, &layered), (draw_lines(source, document), (source, document)), (conditions, host, &beside), (elsewhere, here, &passes));
    sourced::settle_beside(&mut out);

    into_namespace(&mut out, document);

    out
}

/// The buffer a binding names, through whatever fills it where it holds no file of its own.
///
/// `vb0 = ResourceShapeKeyedPosition` binds an empty section: the mod's own vertices, with its shape keys applied by
/// a compute pass at load. What the mesh *is* is what that pass read, which is one `copy` and one register away.
/// What the ini says about each *file*, gathered from every declaration of it.
///
/// **A file declared twice is one file.** WWMI's blend remapper binds `[ResourceBlendBufferNoStride]` -- the same
/// `Blend.buf` with the stride left off, because a compute pass reads it raw -- and hands its output to the draw,
/// so reading the bound section alone reported 238 mods of a real library as having a blend buffer 0 bytes a
/// vertex; `[ResourceShapeKeyResult]` is `Position.buf` with no format, for the same kind of reason. Neither
/// changes what a vertex is, and the other declaration of that file says what it is.
fn describes(declared: &BTreeMap<String, Buffer>) -> BTreeMap<String, Buffer> {
    let mut out: BTreeMap<String, Buffer> = BTreeMap::new();
    for buffer in declared.values() {
        let said = out.entry(buffer.file.to_ascii_lowercase()).or_insert_with(|| buffer.clone());
        if said.format.is_empty() {
            said.format = buffer.format.clone();
        }
        if said.stride == 0 {
            said.stride = buffer.stride;
        }
    }
    out
}

/// The buffer a binding names, through whatever fills it, with whatever the ini states elsewhere about that file
/// where the section bound states nothing.
fn buffer_of(
    name: &str,
    declared: &BTreeMap<String, Buffer>,
    filled: &BTreeMap<String, String>,
    described: &BTreeMap<String, Buffer>,
) -> Option<Buffer> {
    let buffer = declared::file_of(name, declared, filled)?;
    if !buffer.format.is_empty() && buffer.stride != 0 {
        return Some(buffer.clone());
    }
    let mut buffer = buffer.clone();
    if let Some(said) = described.get(&buffer.file.to_ascii_lowercase()) {
        if buffer.format.is_empty() {
            buffer.format = said.format.clone();
        }
        if buffer.stride == 0 {
            buffer.stride = said.stride;
        }
    }
    Some(buffer)
}

/// What one override section says about being a part of the mesh. See [`parts`].
#[derive(Debug)]
pub(crate) struct Claimed {
    name: String,
    spelled: String,
    /// The number the mod wrote in the section's name, where it wrote one.
    numbered: Option<u32>,
    first: Option<u32>,
    /// Whether it states a range of the game's mesh it stands in for.
    claims: bool,
    /// Whether it skips the game's draw (`handling = skip`).
    skips: bool,
    hides: Option<bool>,
    draws: bool,
    hash: Option<String>,
    binds: bool,
    blocks: bool,
    swaps: bool,
    /// The sections it runs, which may draw on its behalf.
    runs: Vec<String>,
}

/// A file that declares a namespace declares its variables *into* it, and every
/// bare `$var` in it means that namespace's global.
///
/// Not cosmetic, and not the loader's problem alone: the same variable is
/// addressed both ways in one mod. `Camellya - Kanou` opens with
/// `namespace = by_KanouSakura`, so its `[Key_shoulder]` moves
/// `\by_kanousakura\shoulder` -- which is what a sibling folder compares
/// against, and what a host persists -- while every `if $shoulder` in that same
/// file went on reading a bare name nothing wrote. The press wrote one variable
/// and the draw read another: 24 draws before the key and the same 24 after,
/// over 26 switches in a real library and 20 of them on that one mod.
///
/// **Only the names this file declares.** A reference already carrying a
/// backslash is addressing some other namespace outright and is left exactly as
/// written; a bare name the file never declares is a global belonging to
/// whoever did.
fn into_namespace(out: &mut Draws, document: &xxmi_syntax::Document) {
    let Some(namespace) = xxmi_syntax::namespace::of_document(document) else {
        return;
    };
    let mine: BTreeSet<String> = out
        .constants
        .iter()
        .map(|c| c.name.to_ascii_lowercase())
        .collect();
    let qualify = |name: &mut String| {
        if let Some(named) = blending::into_namespace(&namespace, name, |low| mine.contains(low)) {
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

/// `ps-t3 = ResourceTexture7`, lowercased.
fn slot_binding((key, value): (&str, &str)) -> Option<(u32, String)> {
    let Some((Register::Texture(Stage::Pixel), Some(slot))) = xxmi_syntax::slot(key) else { return None };
    let target = copy_source(value).unwrap_or_default().to_ascii_lowercase();
    xxmi_eval::is_resource(&target).then_some((slot, target))
}

mod blending;
mod counted;
mod joined;
mod lists;
mod lanes;
mod waiting;
#[cfg(test)]
mod composed_tests;
mod rested;
mod declared;
mod fills;
use fills::filling;
mod draws;
pub use draws::{Draws, GameRange, Redrawn, Trim};
mod unread;
mod merges;
mod named;
mod importer;
mod overrides;
pub use overrides::Settings;
mod preceding;
mod repeated;
mod primary;
use primary::primary;
use importer::{importer_buffers, Pass};
pub use preceding::claims;
mod sourced;
mod shaded;
pub use xxmi_shaded::{Blend, Drawn, Input, Left, Param, Refused, Shaded, ShaderBuffer, MAX_SIDE};
mod call;
pub use call::{Bound, DrawCall, Over, Skeleton, Slot, Slots};
mod handed;
mod removal;
use overrides::Override;
use xxmi_texture::roles::{components_of, Home, Roles};
pub use removal::Removal;
use removal::Removing;
pub(crate) use blending::{blending_sections, Blending};

enum Section {
    Constants,
    Component(u32),
    Resource(Arc<str>),
    TextureOverride,
    Other,
}

impl Section {
    fn classify(lowered: Arc<str>) -> Self {
        match SectionKind::of(lowered.as_bytes()) {
            SectionKind::Constants => Self::Constants,
            SectionKind::TextureOverride => Self::TextureOverride,
            SectionKind::Resource => Self::Resource(lowered),
            _ => Self::Other,
        }
    }
}

fn binding((key, value): (&str, &str)) -> Option<((Register, u32), String)> {
    // The first byte before anything else: this runs on every line of every ini that holds an `=`, and `hash`,
    // `filename` and `drawindexed` are rejected without reading a slot. A lowercase copy of every key here was 143 ms
    // of a real library's 877.
    if !matches!(key.as_bytes().first().map(u8::to_ascii_lowercase), Some(b'i' | b'v')) {
        return None;
    }
    let slot = match xxmi_syntax::slot(key)? {
        (held @ (Register::Index | Register::Vertex), Some(at)) => (held, at),
        _ => return None,
    };
    Some((slot, copy_source(value)?.to_ascii_lowercase()))
}

/// Keep the finished `[Resource*Buffer]` under its own name, for a binding to find.
///
/// It used to be filed by role here as well, by matching the section's name against the seven the community's
/// exporter writes. Every one of those roles is now the buffer some pass or draw *binds*: the mesh's own five and
/// its index buffer come from what its draws read (see [`primary`]), and the importer's tables from the registers
/// the pass that reads them declares (see [`importer_buffers`]).
fn finish_resource(
    declared: &mut BTreeMap<String, Buffer>,
    resource: Option<(Arc<str>, Buffer)>,
) {
    let Some((section, buffer)) = resource else {
        return;
    };
    if buffer.file.is_empty() {
        return;
    }
    declared.insert(section.to_string(), buffer);
}

/// The part name out of a `; Draw Component …` comment.
///
/// The comment repeats the component number and then, usually, says something:
/// of 16,877 in a real library, 11,370 carry a real name (`0.原前发`,
/// `1.后脑勺.大长发` — much of the scene writes in Chinese), 2,866 are a bare
/// Blender duplicate suffix (`1.002`) and 2,641 are the number alone.
///
/// So: the name after the component number and its dot, else the whole text, which is the object's name
/// as the author sees it. `1.002` is kept whole: Blender's duplicate suffix is the only thing telling four
/// draws of component 1 apart, and `1` alone is the object called `Component 1`.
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
mod tests;
#[cfg(test)]
mod value_tests;
