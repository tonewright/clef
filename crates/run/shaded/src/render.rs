// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A pass of the mod's own that draws its files into a texture its draws wear, read as a render where the ini alone
//! says it can be one, stating whole what the ini binds when it draws.

use xxmi_eval::{Conditions, Run};
use xxmi_host::Host;
use xxmi_program::Rendered;
use xxmi_logic::Condition;
use xxmi_syntax::{Document, Kind, Register};

use super::rowed::Left;
use super::whole::{whole, Whole};
use super::{Beside, Input};
pub use xxmi_answer::shaded::{Render, Refused, Drawn};

/// What the draws of a mod wear, by the way to each draw, as the draw walk reads it.
#[derive(Debug, Clone, Default)]
pub struct Wearing {
    /// Each way to a draw wearing the pass's texture, and the file of the mod its register held; `None` where it held
    /// none or the reader cannot tell.
    pub worn: Vec<(Condition, Option<String>)>,
    /// Each way to any other draw, and a file it wears; `None` where the reader cannot tell what it wears.
    pub others: Vec<(Condition, Option<String>)>,
}

/// The pass `rendered` names read as a render over `runs`, every way to its draw, in the ini `source` parsed as
/// `document`, where the mod's draws wear what `wearing` says.
pub fn render(runs: &[Run], rendered: &Rendered, (conditions, host): (&Conditions, &dyn Host), beside: &Beside, (source, document): (&str, &Document), wearing: &Wearing) -> Result<Render, Refused> {
    if !rendered.alone {
        return Err(Refused::Shared(rendered.target.clone()));
    }
    let text = |span: xxmi_syntax::Span| source[span.from as usize..span.to as usize].trim();
    let entries = |at: u32| document.body(at).filter_map(move |(_, line)| if let Kind::Entry { key, value } = line.kind { Some((text(key), text(value))) } else { None });
    let at = document.section_named(rendered.shader.as_bytes()).ok_or(Refused::Unreached)?;
    let lines = entries(at).collect::<Vec<_>>();
    let drawn = drawn(&lines, &conditions.drawn_beside(&rendered.shader))?;
    unfilled(&lines, &[&rendered.target])?;
    if drawn.instances != 1 {
        return Err(Refused::Instances(drawn.instances));
    }
    let declared_at = document.section_named(rendered.target.as_bytes()).ok_or_else(|| Refused::Undeclared(rendered.target.clone()))?;
    let (size, format) = super::whole::declared(&xxmi_syntax::resource_at(document, declared_at))?;
    let Whole { section, vertex, pixel, when, inputs, params, left } = whole(runs, (conditions, host), beside, (&[0], input_left))?;
    let replaces = match wearing.worn.as_slice() {
        [(_, Some(file)), rest @ ..] if rest.iter().all(|(_, other)| other.as_ref() == Some(file)) => file.clone(),
        _ => return Err(Refused::Replaces),
    };
    if wearing.worn.iter().any(|(way, _)| !way.and(&when.not()).is_never()) {
        return Err(Refused::Stale);
    }
    if wearing.others.iter().any(|(drawn, file)| file.as_ref().is_none_or(|file| *file == replaces) && drawn.meets(&when)) {
        return Err(Refused::Worn(replaces));
    }
    Ok(Render { section, vertex, pixel, target: rendered.target.clone(), size, srgb: dxgi_family::is_srgb(format), drawn, replaces, when, inputs, params, left })
}

pub(super) fn input_left(input: &Input) -> Option<Left> {
    match input {
        Input::File(_) | Input::Off => None,
        Input::Buffer(..) => Some(Left::Buffer),
        Input::Game(..) => Some(Left::Game),
        Input::Computed(_) => Some(Left::Computed),
        Input::Picture(_) => Some(Left::Picture),
        Input::Worn(_) | Input::Scene(_) | Input::Unknown => Some(Left::Unread),
    }
}

pub(super) fn unfilled(lines: &[(&str, &str)], targets: &[&str]) -> Result<(), Refused> {
    let target = |word: &str| targets.iter().any(|target| target.eq_ignore_ascii_case(word));
    let fills = |key: &str, value: &str| {
        let mut words = value.split_whitespace();
        target(key) || key == "clear" && words.clone().any(target) && words.any(|word| word.parse().is_ok_and(|n: f64| n != 0.0))
    };
    match lines.iter().find(|(key, value)| fills(xxmi_syntax::statement::unphased(&key.to_ascii_lowercase()).trim(), value)) {
        Some((key, value)) => Err(Refused::Writes(format!("{key} = {value}"))),
        None => Ok(()),
    }
}

// D3D counts `SV_VertexID` and `SV_InstanceID` from 0 whatever vertex and instance a draw starts at, so where it starts is
// read by its buffers alone, and a draw of none draws the same from any.
pub(super) fn drawn(lines: &[(&str, &str)], beside: &[&str]) -> Result<Drawn, Refused> {
    let keyed: Vec<(String, &str, &str)> = lines.iter().map(|&(key, value)| (xxmi_syntax::statement::unphased(&key.to_ascii_lowercase()).trim().to_string(), key, value)).collect();
    for (key, spelled, value) in &keyed {
        match xxmi_syntax::slot(key).map(|(register, _)| register) {
            Some(Register::Vertex) => return Err(Refused::VertexBuffer),
            Some(_) if beside.contains(&key.as_str()) && !value.eq_ignore_ascii_case("null") => return Err(Refused::Writes(format!("{spelled} = {value}"))),
            _ => {}
        }
    }
    let draws: Vec<&(String, &str, &str)> = keyed.iter().filter(|(key, _, _)| key.starts_with("draw")).collect();
    let [(key, spelled, value)] = draws.as_slice() else { return Err(Refused::Draws(draws.len())) };
    let numbers: Vec<Option<u32>> = value.split(',').map(|n| n.trim().parse().ok()).collect();
    let counted = match (key.as_str(), numbers.as_slice()) {
        ("draw", [Some(vertices)] | [Some(vertices), _]) => Some((*vertices, 1)),
        ("drawinstanced", [Some(vertices), Some(instances), _, _]) => Some((*vertices, *instances)),
        _ => None,
    };
    let (vertices, instances) = counted.filter(|&(vertices, instances)| vertices != 0 && instances != 0).ok_or_else(|| Refused::DrawnBy(format!("{spelled} = {value}")))?;
    let topology = keyed.iter().rev().find(|(key, _, _)| key == "topology").map(|(_, _, value)| *value);
    let strip = match topology.map(|value| (value, super::Topology::of(value))) {
        None | Some((_, Some(super::Topology::List))) => false,
        Some((_, Some(super::Topology::Strip))) => true,
        Some((other, _)) => return Err(Refused::Topology(other.to_ascii_lowercase())),
    };
    Ok(Drawn { vertices, instances, strip })
}
