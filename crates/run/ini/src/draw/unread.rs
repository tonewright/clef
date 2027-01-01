// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the loader does with a part that the reading lost, held against the loader model's conditions rather than the
//! draw walk's own result: a draw it reaches that no call came from, bones a forward
//! map gathers through a table that is none of its files, and a pass of the mod's own changing what a draw binds; a
//! draw of no buffer it reaches is placed beside the part, and any other is lost.

use std::collections::{BTreeMap, BTreeSet};

use xxmi_eval::{Binding, Conditions};
use xxmi_syntax::{Document, Register, Stage};

use super::ini::Ini;
use super::walked::{self, Walked};
use super::{DrawCall, Draws};

pub(super) fn marked(out: &mut Draws, ini: Ini, (drawn, layers): (&mut [Walked], &mut [Walked]), shading: &xxmi_shaded::Beside, passes: &[super::Pass]) -> Vec<DrawCall> {
    let Ini { source, document, conditions, host, parts, .. } = ini;
    let addressable = super::draw_lines(source, document);
    super::sourced::claimed(&mut out.redrawn, &out.components);
    let lines = drawn.iter().chain(&*layers).filter(|one| one.call.layer != Some(super::Over::Apart));
    let read: BTreeSet<usize> = lines.flat_map(|one| one.call.ordinals.iter().chain([&one.line])).copied().collect();
    for Walked { call, line, .. } in drawn.iter_mut().chain(&mut *layers) {
        call.ordinal = addressable.binary_search(line).ok();
        call.ordinals = call.ordinals.iter().filter_map(|line| addressable.binary_search(line).ok()).collect();
        if let Some(super::Over::Run(_, _, line)) = call.layer.as_mut() {
            *line = line.and_then(|line| addressable.binary_search(&line).ok());
        }
    }
    let (drawn, layers) = (&*drawn, &*layers);
    let spelled = |at: Option<u32>| at.map_or_else(String::new, |at| String::from_utf8_lossy(document.text(document.sections()[at as usize].name)).into_owned());
    let mut reaching: BTreeMap<String, Vec<(Option<usize>, usize)>> = BTreeMap::new();
    let mut placing: Vec<DrawCall> = Vec::new();
    let skins = ini.skins();
    for (name, &id) in parts {
        let entry = conditions.entry(name);
        let Some(info) = out.components.iter_mut().find(|c| c.id == id) else { continue };
        let mut into: Vec<String> = Vec::new();
        let mut beside: Vec<DrawCall> = Vec::new();
        if !out.redrawn.covers(id) && info.lost.is_none() {
            for line in conditions.drawn_from(entry).into_iter().filter(|line| !read.contains(line)) {
                let at = document.section_holding(line as u32);
                if out.composed.iter().any(|(section, read)| read.is_ok() && *section == spelled(at)) {
                    continue;
                }
                if conditions.renders(&spelled(at).to_ascii_lowercase()).is_some() {
                    if !into.contains(&spelled(at)) {
                        into.push(spelled(at));
                        reaching.entry(spelled(at)).or_default().push((entry, line));
                    }
                    continue;
                }
                let runs = conditions.runs(entry, line);
                if !runs.is_empty() && runs.iter().all(|run| xxmi_shaded::lands_elsewhere(run, conditions)) {
                    let pass = runs.iter().find_map(|run| run.shaders.last()).map_or_else(|| spelled(at), |shader| spelled(document.section_named(shader.section.as_bytes())));
                    if !into.contains(&pass) {
                        into.push(pass);
                    }
                    continue;
                }
                let part = walked::calls(drawn).find(|call| call.component == id);
                if let Some((placed, part)) = part.and_then(|part| Some((xxmi_shaded::placed((&spelled(at), line), &conditions.runs(entry, line), (conditions, host), (shading, &skins), (source, document))?, part))) {
                    let call = |(condition, shaded)| DrawCall { condition, shaded: Some(shaded), layer: Some(super::Over::Placed(placed.drawn)), source: part.source.clone(), skeleton: part.skeleton.clone(), palettes: part.palettes.clone(), ..DrawCall::drawn(id, 0, 0, None) };
                    beside.extend(placed.ways.into_iter().map(call));
                    continue;
                }
                let from = document.section_named(name.as_bytes());
                info.lost = Some(format!("draws in [{}], reached from [{}], which is not read yet", spelled(at), spelled(from)));
                break;
            }
        }
        if info.lost.is_none() {
            placing.extend(beside);
        }
        let unread = out.remaps.unread_gathers.iter().find(|palette| walked::calls(drawn).any(|call| call.component == id && call.skeleton.as_deref() == Some(palette.as_str())));
        if let (None, Some(palette)) = (&info.unread_bones, unread) {
            info.unread_bones = Some(format!("a forward map of its own gathers {palette} through a table that is none of its files"));
        }
        let computed = conditions.computed_into(entry).into_iter().map(|target| spelled(document.section_named(target.as_bytes())));
        info.computed = computed.filter(|name| !name.is_empty()).chain(into).collect();
        let lines: Vec<(Option<usize>, usize)> = drawn.iter().chain(layers).filter(|one| one.call.component == id).map(|one| (entry, one.line)).collect();
        let own = conditions.computes(entry);
        let read = conditions.computes_read(&lines).into_iter().filter(|c| !own.iter().any(|had| had.run == c.run));
        let of = |c: &xxmi_eval::Computed<'_>, present| computes_of(c, ini, passes, (id, present));
        info.computes = own.iter().map(|c| of(c, false)).chain(read.map(|c| of(&c, true))).collect();
        info.reached = conditions
            .computes_away(entry)
            .iter()
            .map(|away| super::Reached {
                ran: away.when.iter().zip(&away.params).map(|(when, params)| (conditions.condition(when), super::component::params_of(params))).collect(),
                others: away.others.iter().map(|others| super::component::held_of(others, id, ini)).collect(),
                rows: if conditions.wrote_away((away.program, away.section)) { ini.elsewhere.rows_reached(away, ini.namespace) } else { Vec::new() },
                ..ini.elsewhere.pass_reached(away, ini.here)
            })
            .collect();
    }
    let entries: BTreeMap<u32, Option<usize>> = parts.iter().map(|(name, &id)| (id, conditions.entry(name))).collect();
    for (section, by) in reaching {
        let Some(rendered) = conditions.renders(&section.to_ascii_lowercase()) else { continue };
        let runs: Vec<xxmi_eval::Run> = by.iter().flat_map(|&(entry, line)| conditions.runs(entry, line)).collect();
        let wearing = wearing(drawn.iter().chain(layers), &entries, rendered, (conditions, shading));
        let render = xxmi_shaded::render(&runs, rendered, (conditions, host), shading, (source, document), &wearing);
        out.renders.push((section, render));
    }
    out.remaps.built = built(out, drawn, &ini.elsewhere.written, ini.namespace);
    out.parts = parts.clone();
    placing
}

fn computes_of(c: &xxmi_eval::Computed<'_>, ini: Ini, passes: &[super::Pass], (id, present): (u32, bool)) -> super::Computes {
    let Ini { document, conditions, .. } = ini;
    let passed = super::component::Passed::of(document, c.pass);
    super::Computes {
        pass: passed.pass,
        run: Some(c.run),
        shader: passed.shader,
        dispatch: passed.dispatch,
        bound: c.bound.iter().map(|&(at, held)| (at.to_string(), held.to_string(), xxmi_world::buffer_named(document, held))).collect(),
        ways: c.ways.iter().zip(&c.params).map(|((when, _), params)| (conditions.condition(when), super::component::params_of(params))).collect(),
        each: each(document, c),
        others: c.others.iter().map(|others| super::component::held_of(others, id, ini)).collect(),
        sizes: c.bound.iter().filter_map(|&(_, held)| Some((held.to_string(), super::Array::of(&xxmi_syntax::resource_named(document, held)?)?))).collect::<BTreeMap<_, _>>().into_iter().collect(),
        lanes: Vec::new(),
        copies: copies(document, passes, c.pass, &c.others),
        textures: c.bound.iter().filter(|(at, _)| c.writes.contains(at)).filter_map(|&(at, held)| written(document, at, held, xxmi_syntax::Resource::texture)).collect(),
        rows: c.bound.iter().filter(|(at, _)| c.writes.contains(at)).filter_map(|&(at, held)| written(document, at, held, xxmi_syntax::Resource::rows)).collect(),
        writes: c.writes.iter().map(|slot| slot.to_string()).collect(),
        present,
    }
}

fn written<T>(document: &Document, at: &str, held: &str, declares: fn(&xxmi_syntax::Resource) -> Option<T>) -> Option<(String, String, T)> {
    let (name, declared) = super::declared::named(document, document.section_named(held.as_bytes())?, declares)?;
    Some((at.to_string(), name, declared))
}

fn each(document: &Document, c: &xxmi_eval::Computed<'_>) -> Vec<Vec<(String, String, Option<super::Buffer>)>> {
    let whole = |held: &Vec<(&str, &str)>| c.bound.iter().all(|one| held.contains(one));
    if c.ways.iter().all(|(_, held)| whole(held)) {
        return Vec::new();
    }
    c.ways.iter().map(|(_, held)| held.iter().map(|&(at, held)| (at.to_string(), held.to_string(), xxmi_world::buffer_named(document, held))).collect()).collect()
}

fn copies(document: &Document, passes: &[super::Pass], pass: &str, others: &[Vec<(&str, Binding<'_>)>]) -> Vec<(String, super::Buffer)> {
    let Some((_, reads, _)) = passes.iter().find(|(name, ..)| name.eq_ignore_ascii_case(pass)) else { return Vec::new() };
    let game = |register: &str| others.iter().flatten().any(|(at, held)| *at == register && matches!(held, Binding::Saved(..) | Binding::Game));
    let copy = |&(at, ref resource): &(u32, String)| {
        let register = Register::Texture(Stage::Compute).name(at);
        let section = document.section_named(resource.as_bytes())?;
        game(&register).then(|| (register, xxmi_world::buffer_at(document, section)))
    };
    reads.iter().filter_map(copy).collect()
}

fn wearing<'w>(drawn: impl Iterator<Item = &'w Walked>, entries: &BTreeMap<u32, Option<usize>>, rendered: &xxmi_program::Rendered, (conditions, shading): (&Conditions, &xxmi_shaded::Beside)) -> xxmi_shaded::Wearing {
    let marks: Vec<(Option<u32>, Option<u32>)> = rendered.at.iter().map(|at| (conditions.slot(&xxmi_program::wearing(at)), conditions.slot(at))).collect();
    let texture = |slot: u32| matches!(conditions.named(slot).and_then(xxmi_syntax::slot), Some((Register::Texture(_), Some(_))));
    let mut wearing = xxmi_shaded::Wearing::default();
    for Walked { call, line, .. } in drawn {
        let runs = conditions.runs(entries.get(&call.component).copied().flatten(), *line);
        if runs.is_empty() {
            wearing.others.push((call.condition.clone(), None));
        }
        for run in &runs {
            let way = conditions.condition(&run.when);
            let held = |slot: Option<u32>| slot.and_then(|slot| run.bound.iter().find(|(at, _)| *at == slot)).map(|(_, held)| held);
            let file = |held: Option<&Binding>| match held {
                Some(Binding::Resource(name)) => shading.file(name),
                _ => None,
            };
            let worn: Vec<Option<String>> = marks.iter().filter(|(mark, _)| matches!(held(*mark), Some(Binding::Resource(name)) if *name == rendered.target)).map(|&(_, register)| file(held(register))).collect();
            if !worn.is_empty() {
                wearing.worn.extend(worn.into_iter().map(|file| (way.clone(), file)));
                continue;
            }
            for (_, held) in run.bound.iter().filter(|(slot, _)| texture(*slot)) {
                match held {
                    Binding::Resource(name) => wearing.others.push((way.clone(), Some(shading.file(name).unwrap_or_default()))),
                    Binding::Unknown => wearing.others.push((way.clone(), None)),
                    Binding::Game | Binding::Null | Binding::Saved(..) | Binding::Kept(..) | Binding::Merged { .. } => {}
                }
            }
        }
    }
    wearing
}

fn built(out: &Draws, walked: &[Walked], written: &BTreeSet<String>, namespace: Option<&str>) -> Vec<String> {
    let framework = |palette: &str| {
        out.skeleton.as_deref() == Some(palette)
            || out.components.iter().any(|c| c.merges.iter().any(|m| m.skeleton == palette) || c.unranged.iter().any(|s| s == palette))
            || out.remaps.gathers.iter().any(|g| g.palette == palette || g.name == palette)
            || out.remaps.unread_gathers.iter().any(|g| g == palette)
    };
    let drawn = walked.iter().filter(|one| one.call.count != 0 && one.draws()).map(|one| &one.call);
    let found: BTreeSet<&str> = drawn.filter_map(|call| call.skeleton.as_deref()).filter(|palette| !framework(palette) && written.contains(&xxmi_program::across(namespace, palette))).collect();
    found.into_iter().map(str::to_string).collect()
}

#[cfg(test)]
mod tests;
