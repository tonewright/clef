// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the custom shaders a draw is reached under draw it with: the files of
//! their stages, their blend, depth and sides, and what each register of a stage they name a file for holds there,
//! read off the loader model's way to the draw, never off a section's name.

use std::collections::{BTreeMap, BTreeSet};

use xxmi_blend::{Factors, Target, TARGETS};
use xxmi_eval::{Binding, Conditions, Run};
use xxmi_host::Host;
use xxmi_logic::Rows;
use xxmi_syntax::{Register, Stage};

pub use xxmi_blend::Blend;

type Outside = Vec<(String, Left)>;

/// What the ways to a draw under the same shaders bind besides its own way: each slot's one binding, each slot holding
/// what other texture registers hold, by those registers, and each register's bindings by rows, `None` where they meet.
pub type Besides<'a, 'b> = (&'a [(u32, Binding<'b>)], &'a [(u32, Vec<String>)], &'a [(String, Option<Rows<Binding<'b>>>)]);

/// How a draw's vertices or indices make triangles, as its ini's `topology` says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topology {
    List,
    Strip,
    /// Six indices a triangle, its neighbours' far vertices between its own: `triangle_list_adj`.
    ListAdjacent,
}

impl Topology {
    /// The topology a `topology` value names; `None` for any other, a point or a line.
    pub fn of(value: &str) -> Option<Topology> {
        match value.to_ascii_lowercase().as_str() {
            "triangle_list" => Some(Topology::List),
            "triangle_strip" => Some(Topology::Strip),
            "triangle_list_adj" => Some(Topology::ListAdjacent),
            _ => None,
        }
    }
}

/// What one ini of a mod says for its custom shaders wherever they draw: its sections' names as it spells them.
#[derive(Debug, Default)]
pub struct Own {
    spelled: BTreeMap<String, String>,
    set: BTreeSet<String>,
}

/// What the ini `source`, parsed as `document`, says for its custom shaders.
pub fn own(source: &str, document: &xxmi_syntax::Document) -> Own {
    let text = |span: xxmi_syntax::Span| &source[span.from as usize..span.to as usize];
    let spelled = document.sections().iter().map(|at| text(at.name)).map(|name| (name.to_ascii_lowercase(), name.to_string())).collect();
    let entries = document.lines().iter().filter_map(|line| if let xxmi_syntax::Kind::Entry { key, .. } = line.kind { Some(text(key)) } else { None });
    let set = entries.map(|key| xxmi_syntax::statement::unphased(key).trim()).filter_map(|key| xxmi_syntax::ini_param_name(key.as_bytes())).collect();
    Own { spelled, set }
}

/// What only the walk over a mod's inis knows: where its files lie and what its other inis say.
pub trait Place: Sync {
    /// The file a resource, lowercased, holds, from the read ini's folder; `None` where it holds none.
    fn file(&self, resource: &str) -> Option<String>;
    /// The buffer a resource, lowercased, declares, where its `type` is a buffer's.
    fn buffer(&self, resource: &str) -> Option<ShaderBuffer>;
    /// `file` as the ini at `program` among those run together names it, from the read ini's folder.
    fn file_in(&self, program: usize, file: &str) -> String;
    /// What the ini at `program` among those run together says for its custom shaders.
    fn own_of(&self, program: usize) -> Option<&Own>;
    /// A resource, lowercased, then each resource the one before holds a copy of.
    fn copied(&self, resource: &str) -> Vec<String>;
    /// Each texture a pass among those inis composes, a resource lowercased, by the name its reader gives it.
    fn composed(&self) -> BTreeMap<String, String> {
        BTreeMap::new()
    }
}

/// What a draw's shaders are read beside: where the mod's files lie, what its compute passes write, and the parts
/// each override row is.
pub struct Beside<'a> {
    place: Box<dyn Place + 'a>,
    computed: BTreeSet<String>,
    drawn: BTreeMap<String, String>,
    own: Own,
    parts: BTreeMap<usize, u32>,
}

/// What the draws of the ini `source`, parsed as `document`, are read beside, with `parts` its override sections'
/// part numbers by name, lowercased.
pub fn beside<'a>(place: impl Place + 'a, (source, document): (&str, &xxmi_syntax::Document), (conditions, parts): (&Conditions, &BTreeMap<String, u32>)) -> Beside<'a> {
    if !conditions.shaded() {
        return Beside { place: Box::new(place), computed: BTreeSet::new(), drawn: BTreeMap::new(), own: Own::default(), parts: BTreeMap::new() };
    }
    let drawn = conditions.drawn_targets().into_iter().chain(place.composed()).collect();
    let computed = conditions.dispatched().into_iter().map(str::to_string).collect();
    let parts = parts.iter().filter_map(|(name, &part)| Some((conditions.entry(name)?, part))).collect();
    Beside { place: Box::new(place), computed, drawn, own: own(source, document), parts }
}

impl Beside<'_> {
    /// The file of the mod a resource, lowercased, holds, from the read ini's folder; `None` where it holds none.
    pub fn file(&self, resource: &str) -> Option<String> {
        self.place.file(resource)
    }

    /// Whether a resource, lowercased, declares a buffer: an input of a shader wherever it is bound, never a sheet.
    pub fn buffer(&self, resource: &str) -> bool {
        self.place.buffer(resource).is_some()
    }

    fn file_in(&self, program: usize, file: &str) -> String {
        match program {
            HOME => file.to_string(),
            at => self.place.file_in(at, file),
        }
    }

    fn own_of(&self, program: usize) -> &Own {
        self.place.own_of(program).filter(|_| program != HOME).unwrap_or(&self.own)
    }

    fn set_in(&self, program: usize) -> &BTreeSet<String> {
        &self.own_of(program).set
    }
}

// The mod's own ini, where a program of the load set is given by its place.
const HOME: usize = usize::MAX;

// D3D's colour write mask: a bit for each of red, green, blue and alpha.
const CHANNELS: u8 = 0xF;
const ALPHA: u8 = 0x8;

/// What the custom shaders of `run` draw it with, `skins` the resources a skin of the mod binds and `tracked` the
/// slots whose sheet the draw's own reading follows, none of them a buffer's, `besides` what the ways to the draw
/// under its shaders bind besides; `None` where none names a file of a stage or turns culling off.
pub fn shaded(run: &Run, conditions: &Conditions, host: &dyn Host, beside: &Beside, (skins, tracked): (&BTreeSet<String>, &[Option<u32>]), besides: Besides) -> Option<Shaded> {
    let (mut shaded, _) = read(run, conditions, host, beside, (skins, tracked), besides)?;
    let sets = |name: &str| run.shaders.iter().map(|s| s.program).chain([HOME]).any(|program| beside.set_in(program).contains(name));
    shaded.params.retain(|(name, rows)| sets(name) || rows.rows().iter().any(|(_, held)| *held != Param::Unknown));
    Some(shaded)
}

fn said<'a>(run: &Run<'a>, key: &str) -> Option<(usize, &'a str)> {
    run.shaders.iter().rev().find_map(|s| s.settings.iter().rev().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| (s.program, v.trim())))
}

fn read(run: &Run, conditions: &Conditions, host: &dyn Host, beside: &Beside, (skins, tracked): (&BTreeSet<String>, &[Option<u32>]), (agreed, worn, rowed): Besides) -> Option<(Shaded, Outside)> {
    let inner = run.shaders.last()?;
    let said = |key: &str| said(run, key);
    let file = |key: &str| said(key).map(|(program, value)| beside.file_in(program, value));
    let named = |stage: Stage| said(stage.key()).filter(|(_, value)| !value.eq_ignore_ascii_case("null")).map(|(program, value)| beside.file_in(program, value));
    let (vertex, pixel, geometry) = (file("vs"), file("ps"), named(Stage::Geometry));
    let two_sided = run.shaders.iter().rev().find_map(|shader| shader.sides()).unwrap_or(false);
    let section = beside.own_of(inner.program).spelled.get(&inner.section).cloned().unwrap_or_else(|| inner.section.clone());
    if vertex.is_none() && pixel.is_none() && geometry.is_none() {
        return two_sided.then(|| (Shaded { section, two_sided, ..Shaded::default() }, Vec::new()));
    }
    let unrun = [Stage::Hull, Stage::Domain].into_iter().filter_map(|stage| Some((stage, named(stage)?)));
    let adjacent = said("topology").and_then(|(_, value)| Topology::of(value)) == Some(Topology::ListAdjacent);
    let mut out = Shaded { section, vertex, pixel, geometry, adjacent, two_sided, unrun: unrun.collect(), ..Shaded::default() };
    out.depth_write = said("depth_write_mask").and_then(|(_, value)| match value.to_ascii_lowercase().as_str() {
        "zero" | "0" => Some(false),
        "all" | "1" => Some(true),
        _ => None,
    });
    out.depth = match (said("depth_enable"), said("depth_func")) {
        (Some((_, off)), _) if off.eq_ignore_ascii_case("false") || off == "0" => Some(String::from("off")),
        (_, Some((_, func))) => Some(func.to_ascii_lowercase()).filter(|func| DEPTHS.contains(&func.as_str())),
        _ => None,
    };
    if let Some((_, func)) = said("depth_func").filter(|_| out.depth.is_none()) {
        out.unstated.push(format!("depth_func = {func}"));
    }
    out.overlays = layer(run);
    out.apart = apart(run, conditions);
    let (write, unread) = masked(&said);
    out.write = write;
    unread.into_iter().for_each(|line| said_once(&mut out.unstated, line));
    for target in run.bound.iter().filter(|(_, held)| *held == Binding::Null).filter_map(|(slot, _)| target(conditions.named(*slot)?)) {
        out.write.get_or_insert([CHANNELS; TARGETS])[target] = 0;
    }
    blended(&mut out, &said);
    for (n, line) in per_target(&said, "alpha").into_iter().enumerate().filter(|(n, _)| out.blend[*n].is_some()).collect::<Vec<_>>() {
        if line.and_then(|(_, value)| Factors::read(value)).is_some_and(|alpha| alpha.keeps()) {
            out.write.get_or_insert([CHANNELS; TARGETS])[n] &= !ALPHA;
        }
    }
    let writes_alpha = |n: usize| out.write.is_none_or(|w| w[n] & ALPHA != 0);
    let alpha_own: [bool; TARGETS] = std::array::from_fn(|n| said(&format!("alpha[{n}]")).is_some());
    let mut lines = Vec::new();
    for shader in &run.shaders {
        for (key, value) in &shader.settings {
            let alpha = match Target::of(key, "alpha") {
                Some(Target::One(n)) => Some(writes_alpha(n)),
                Some(Target::Every) => Some((0..TARGETS).any(|n| !alpha_own[n] && writes_alpha(n))),
                None => None,
            };
            if alpha.unwrap_or_else(|| unstated(key, value)) {
                lines.push(format!("{key} = {}", value.trim()));
            }
        }
    }
    out.unstated.extend(lines);
    let (vertex, pixel, geometry) = (out.vertex.is_some(), out.pixel.is_some(), out.geometry.is_some());
    let stages = |stage: Stage| match stage {
        Stage::Vertex => vertex,
        Stage::Pixel => pixel,
        Stage::Geometry => geometry,
        _ => false,
    };
    let tracked = |slot: u32| tracked.get(slot as usize).is_some_and(Option::is_some);
    let bound = run.bound.iter().map(|(slot, held)| (slot, held, tracked(*slot))).chain(agreed.iter().map(|(slot, held)| (slot, held, false)));
    let mut outside = Vec::new();
    for (slot, held, tracked) in bound {
        let Some(register) = conditions.named(*slot) else { continue };
        match input(register, held, (&stages, tracked), host, (beside, skins)) {
            Some(Held::Stated(input)) => out.inputs.push((register.to_string(), input)),
            Some(Held::Outside(why)) => {
                outside.push((register.to_string(), why));
                if why == Left::Library {
                    out.inputs.push((register.to_string(), Input::Off));
                }
            }
            None => {}
        }
    }
    let shaded = out.pixel.is_some();
    let mirrored: Vec<(String, Input)> = worn.iter().filter(|_| shaded).filter_map(|(slot, from)| conditions.named(*slot).map(|register| (register.to_string(), Input::Worn(from.clone())))).collect();
    out.inputs.extend(mirrored);
    for (register, rows) in rowed.iter().filter(|_| shaded) {
        let Some(rows) = rows else {
            out.differs.push(register.clone());
            continue;
        };
        let held = rows.map(|held| input(register, held, (&stages, false), host, (beside, skins)));
        if let [(_, Some(Held::Outside(why)))] = held.rows() {
            outside.push((register.clone(), *why));
            if *why == Left::Library {
                out.inputs.push((register.clone(), Input::Off));
            }
            continue;
        }
        let stated = |held: &Option<Held>| match held {
            None | Some(Held::Outside(Left::Game)) => Ok(None),
            Some(Held::Stated(Input::Computed(_) | Input::Unknown)) => Err(()),
            Some(Held::Stated(input)) => Ok(Some(input.clone())),
            Some(Held::Outside(Left::Library)) => Ok(Some(Input::Off)),
            Some(Held::Outside(_)) => Err(()),
        };
        match held.try_map(stated) {
            Ok(rows) => {
                let kept = rows.kept(Option::is_some).map(|input| input.clone().unwrap_or(Input::Off));
                if !kept.rows().is_empty() {
                    out.rows.push((register.clone(), kept));
                }
            }
            Err(()) => out.differs.push(register.clone()),
        }
    }
    out.params = run.params.iter().map(|(name, rows)| (name.to_string(), rows.map(param))).collect();
    Some((out, outside))
}

fn target(register: &str) -> Option<usize> {
    match xxmi_syntax::slot(register)? {
        (Register::Output, Some(n)) => Some(n as usize).filter(|n| *n < TARGETS),
        _ => None,
    }
}

fn setting<'s>(shader: &'s xxmi_eval::Shader, key: &str) -> Option<&'s str> {
    shader.settings.iter().rev().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.trim())
}

/// Whether `shader` names a file of a stage and blends or leaves depth unwritten: it draws over what is drawn.
pub fn overlays(shader: &xxmi_eval::Shader) -> bool {
    let blend = |key: &str| Target::of(key, "blend").is_some();
    let blends = shader.settings.iter().filter(|(key, _)| blend(key)).filter_map(|(_, value)| Factors::read(value.trim())).any(|f| Blend::of(&f).is_some());
    shader.files() && (blends || setting(shader, "depth_write_mask").is_some_and(|v| v.eq_ignore_ascii_case("zero") || v == "0"))
}

/// Whether `run` draws a layer: some shader it is reached under draws over what is drawn.
pub fn layer(run: &Run) -> bool {
    run.shaders.iter().copied().any(overlays)
}

fn unstated(key: &str, value: &str) -> bool {
    let key = key.trim().to_ascii_lowercase();
    match key.as_str() {
        "cull" => !["none", "back"].iter().any(|v| value.trim().eq_ignore_ascii_case(v)),
        "fill" | "alpha_to_coverage" => true,
        _ => key.starts_with("stencil") || key.starts_with("blend_factor"),
    }
}

fn per_target<'s>(said: &dyn Fn(&str) -> Option<(usize, &'s str)>, word: &str) -> [Option<(String, &'s str)>; TARGETS] {
    Target::each(|target| {
        let key = match target {
            Target::Every => word.to_string(),
            Target::One(n) => format!("{word}[{n}]"),
        };
        said(&key).map(|(_, value)| (key, value))
    })
}

fn blended<'s>(out: &mut Shaded, said: &dyn Fn(&str) -> Option<(usize, &'s str)>) {
    for (n, line) in per_target(said, "blend").into_iter().enumerate() {
        let Some((key, value)) = line else { continue };
        match Factors::read(value) {
            Some(factors) => out.blend[n] = Blend::of(&factors),
            None => said_once(&mut out.unstated, format!("{key} = {value}")),
        }
    }
}

fn said_once(lines: &mut Vec<String>, line: String) {
    if !lines.contains(&line) {
        lines.push(line);
    }
}

const DEPTHS: [&str; 8] = ["never", "less", "equal", "less_equal", "greater", "not_equal", "greater_equal", "always"];

fn masked<'s>(said: &dyn Fn(&str) -> Option<(usize, &'s str)>) -> (Option<[u8; TARGETS]>, Vec<String>) {
    let number = |value: &str| match value.get(..2).is_some_and(|x| x.eq_ignore_ascii_case("0x")) {
        true => u8::from_str_radix(&value[2..], 16).ok(),
        false => value.parse().ok(),
    };
    let lines = per_target(said, "mask");
    if lines.iter().all(Option::is_none) {
        return (None, Vec::new());
    }
    let mut write = [CHANNELS; TARGETS];
    let mut unread = Vec::new();
    for (n, (key, value)) in lines.into_iter().enumerate().filter_map(|(n, line)| Some((n, line?))) {
        match number(value).filter(|bits| *bits <= CHANNELS) {
            Some(bits) => write[n] = bits,
            None => said_once(&mut unread, format!("{key} = {value}")),
        }
    }
    (unread.is_empty().then_some(write), unread)
}

/// Whether `run` lands in none of the game's targets: it draws into a colour target of the mod's own, or into a depth
/// of the mod's own with every target its `mask` lines write null or bound by the mod.
pub fn lands_elsewhere(run: &Run, conditions: &Conditions) -> bool {
    let held = |register: Register, n: usize| conditions.held(run, register, n as u32);
    let own = |register: Register| matches!(held(register, 0), Some(Binding::Resource(_)));
    let elsewhere = |n: usize| matches!(held(Register::Output, n), Some(Binding::Null | Binding::Resource(_) | Binding::Unknown));
    let written = || masked(&|key| said(run, key)).0;
    let null = || matches!(held(Register::Output, 0), Some(Binding::Null));
    own(Register::Output) || own(Register::Depth) && (null() || written().is_some_and(|write| (0..TARGETS).filter(|&n| write[n] != 0).all(elsewhere)))
}

/// Whether `run` draws in a shader of the mod's into a colour target of the mod's own past the first, over a depth of
/// the mod's own, every other target null: cloth the mod lays over the frame later.
pub fn apart(run: &Run, conditions: &Conditions) -> bool {
    let held = |register: Register, n: usize| conditions.held(run, register, n as u32);
    let own = |register: Register, n: usize| matches!(held(register, n), Some(Binding::Resource(_)));
    let null = |n: usize| matches!(held(Register::Output, n), Some(Binding::Null));
    run.shaders.iter().any(|shader| shader.files()) && own(Register::Depth, 0) && null(0) && (1..TARGETS).any(|n| own(Register::Output, n)) && (1..TARGETS).all(|n| null(n) || own(Register::Output, n))
}

enum Held {
    Stated(Input),
    Outside(Left),
}

/// Whether the shaders of a draw, whichever stages they name, read nothing of the sheet `held` puts at the pixel texture
/// `register`, where the draw's own reading follows that slot.
pub fn unread_sheet(register: &str, held: &Binding, host: &dyn Host, (beside, skins): (&Beside, &BTreeSet<String>)) -> bool {
    matches!(held, Binding::Resource(_)) && input(register, held, (&|_| true, true), host, (beside, skins)).is_none()
}

fn input(register: &str, held: &Binding, (named, tracked): (&dyn Fn(Stage) -> bool, bool), host: &dyn Host, (beside, skins): (&Beside, &BTreeSet<String>)) -> Option<Held> {
    let (kind, Some(_)) = xxmi_syntax::slot(register)? else { return None };
    if host.framework().merger.as_ref().is_some_and(|merger| merger.read_at == register) {
        return None;
    }
    if !matches!(kind, Register::Texture(stage) | Register::Constants(stage) if named(stage)) {
        return None;
    }
    let library = |name: &str| host.framework().libraries.iter().any(|l| name.starts_with(&format!("resource\\{}\\", l.namespace)));
    let held = match held {
        Binding::Game if xxmi_syntax::params_slot(register) => return None,
        Binding::Saved(from, _) | Binding::Kept(from, _) if xxmi_syntax::params_slot(register) && xxmi_syntax::params_slot(from) => return None,
        Binding::Game => return Some(Held::Outside(Left::Game)),
        Binding::Merged { .. } => return None,
        Binding::Null => Input::Off,
        Binding::Saved(from, row) | Binding::Kept(from, row) => Input::Game(from.to_string(), row.filter(|_| matches!(xxmi_syntax::slot(from), Some((Register::Texture(_), _)))).and_then(|row| beside.parts.get(&row).copied())),
        Binding::Resource(name) if skins.contains(*name) => return None,
        Binding::Resource(name) if library(name) => return Some(Held::Outside(Left::Library)),
        Binding::Resource(name) if let Some(written) = beside.place.copied(name).into_iter().find(|at| beside.computed.contains(at)) => Input::Computed(written),
        Binding::Resource(name) if let Some(picture) = beside.drawn.get(&name.to_ascii_lowercase()) => Input::Picture(picture.clone()),
        Binding::Resource(name) => match beside.place.file(name) {
            Some(_) if tracked && kind == Register::Texture(Stage::Pixel) => return None,
            Some(file) => match beside.place.buffer(name).filter(|_| matches!(kind, Register::Texture(_))) {
                Some(buffer) => Input::Buffer(file, buffer),
                None => Input::File(file),
            },
            None => Input::Unknown,
        },
        Binding::Unknown => Input::Unknown,
    };
    Some(Held::Stated(held))
}

/// What an ini parameter the loader model read at a draw or a pass holds.
pub fn param(held: &xxmi_eval::Param) -> Param {
    match held {
        xxmi_eval::Param::Number(n) => Param::Number(*n),
        xxmi_eval::Param::Variable(variable) => Param::Variable(variable.to_string()),
        xxmi_eval::Param::Time(scale) => Param::Time(*scale),
        xxmi_eval::Param::Screen(side) => Param::Screen(*side),
        xxmi_eval::Param::Unknown => Param::Unknown,
    }
}

mod placed;
mod rowed;
#[cfg(test)]
mod rowed_tests;
pub use rowed::{by_way, Left, Way};
#[cfg(test)]
mod placed_tests;
mod composed;
mod composes;
mod render;
mod whole;
#[cfg(test)]
mod render_tests;

pub use composed::{composing, drawn_in, Composed, Composing, Made};
pub use composes::Composes;
pub use placed::{after_scene, placed, Placed};
pub use render::{render, Drawn, Refused, Render, Wearing};
pub use whole::MAX_SIDE;
pub use xxmi_answer::shaded::{Shaded, Input, Scene, ShaderBuffer, Param};

#[cfg(test)]
mod tests;
