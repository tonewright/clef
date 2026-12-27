// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A pass of the mod's own that draws into textures of the mod's own which stand from one frame to the next, read as
//! what its last run drew at each state.

use serde::{Deserialize, Serialize};

use xxmi_eval::{Conditions, Run};
use xxmi_host::Host;
use xxmi_program::Program;
use xxmi_logic::{Condition, Rows};
use xxmi_syntax::{Resource, Document, Kind, SectionKind};

use super::render::{drawn, unfilled};
use super::rowed::Left;
use super::whole::{declared, whole, Whole};
use super::{Beside, Drawn, Input, Param, Refused};

/// A pass composing textures, as its own ini states it, before any way to it is read.
#[derive(Debug, Clone)]
pub struct Composing {
    /// Its section, as its ini spells it.
    pub section: String,
    composed: xxmi_program::Composed,
    lines: Vec<(usize, String, String)>,
    targets: Vec<(String, Option<Resource>)>,
}

/// A pass of the mod's own that composes textures its draws and its other passes read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Composed {
    /// Its section, as its ini spells it.
    pub section: String,
    /// The file of its vertex stage, from the ini's folder.
    pub vertex: String,
    /// The file of its pixel stage, from the ini's folder.
    pub pixel: String,
    /// Each texture it draws into, by its render target's number, from 0 and with no gap.
    pub into: Vec<(u32, Made)>,
    /// What its one draw draws.
    pub drawn: Drawn,
    /// Where some run of it was the last to draw.
    pub when: Condition,
    /// Each register of its two stages the ini binds when it last drew, by the name the ini gives it, and what it holds.
    pub inputs: Vec<(String, Rows<Input>)>,
    /// Each ini parameter set when it last drew, and what it holds.
    pub params: Vec<(String, Rows<Param>)>,
    /// Each register and parameter the ini sets when it draws that a description cannot state, and why.
    pub left: Vec<(String, Left)>,
}

/// A texture a pass composes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Made {
    /// Its name, its section's as its ini spells it, with `-` where that would read as a file's.
    pub name: String,
    /// `[width, height]`, as its section states them.
    pub size: [u32; 2],
    /// Its DXGI format.
    pub format: u32,
}

/// Each pass of `program` that composes textures, as its ini `source`, parsed as `document`, states it.
pub fn composing(program: &Program, (source, document): (&str, &Document)) -> Vec<Composing> {
    let text = |span: xxmi_syntax::Span| source[span.from as usize..span.to as usize].trim();
    let of = |composed: &xxmi_program::Composed| {
        let at = document.section_named(composed.shader.as_bytes())?;
        let id = |line: u32| program.index.lines.get(line as usize).map_or(usize::MAX, |&id| id as usize);
        let lines = document.body(at).filter_map(|(no, line)| if let Kind::Entry { key, value } = line.kind { Some((id(no), text(key).to_string(), text(value).to_string())) } else { None });
        let target = |(_, resource): &(u32, String)| {
            let at = document.section_named(resource.as_bytes());
            let spelled = at.map_or(resource.as_str(), |at| text(document.sections()[at as usize].name));
            (xxmi_texture::bared(SectionKind::split(spelled).1), at.map(|at| Resource::declared(document, at)))
        };
        Some(Composing { section: text(document.sections()[at as usize].name).to_string(), composed: composed.clone(), lines: lines.collect(), targets: composed.targets.iter().map(target).collect() })
    };
    program.index.composed.iter().filter_map(of).collect()
}

impl Composing {
    /// Each texture it draws into, a resource lowercased as its ini names it, and the name a description reads it by.
    pub fn textures(&self) -> impl Iterator<Item = (&str, &str)> {
        self.composed.targets.iter().zip(&self.targets).map(|((_, resource), (name, _))| (resource.as_str(), name.as_str()))
    }

    pub(super) fn reached(&self, away: Option<usize>, conditions: &Conditions) -> bool {
        conditions.composes(away, &self.composed.draws)
    }

    /// This pass read at each state some run of it last drew at, its ini this one's, or the one at `away` among those
    /// read together; `None` where no way of this ini's parts reaches it.
    pub fn read(&self, away: Option<usize>, (conditions, host): (&Conditions, &dyn Host), beside: &Beside) -> Option<Result<Composed, Refused>> {
        let last = conditions.composed(away, &self.composed.draws);
        (!last.is_empty()).then(|| self.composed(&last, (conditions, host), beside))
    }

    fn composed(&self, last: &[(usize, Vec<Run>)], at: (&Conditions, &dyn Host), beside: &Beside) -> Result<Composed, Refused> {
        if !self.composed.alone {
            return Err(Refused::Shared(self.targets.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>().join(", ")));
        }
        let reached = |id: &usize| last.iter().any(|(draw, _)| draw == id);
        let lines: Vec<(&str, &str)> = self.lines.iter().filter(|(id, ..)| !self.composed.draws.contains(id) || reached(id)).map(|(_, key, value)| (key.as_str(), value.as_str())).collect();
        let drawn = drawn(&lines, &[])?;
        let resources: Vec<&str> = self.composed.targets.iter().map(|(_, resource)| resource.as_str()).collect();
        unfilled(&lines, &resources)?;
        if drawn.instances != 1 {
            return Err(Refused::Instances(drawn.instances));
        }
        let into = self.composed.targets.iter().zip(&self.targets).map(|((number, _), (name, resource))| {
            let (size, format) = declared(resource.as_ref().ok_or_else(|| Refused::Undeclared(name.clone()))?)?;
            if !drawn_in(format) {
                return Err(Refused::Format(dxgi_family::format_name(format)));
            }
            Ok((*number, Made { name: name.clone(), size, format }))
        });
        let into = into.collect::<Result<Vec<_>, Refused>>()?;
        let numbers: Vec<u32> = into.iter().map(|(number, _)| *number).collect();
        if let Some(gap) = (0..).zip(&numbers).find_map(|(at, number)| (at != *number).then_some(at)) {
            return Err(Refused::Gap(gap));
        }
        let runs: Vec<Run> = last.iter().flat_map(|(_, runs)| runs).cloned().collect();
        let Whole { section, vertex, pixel, when, inputs, params, left } = whole(&runs, at, beside, (&numbers, input_left))?;
        Ok(Composed { section, vertex, pixel, into, drawn, when, inputs, params, left })
    }
}

/// Whether a sheet the mod draws may be of this DXGI format.
pub fn drawn_in(format: u32) -> bool {
    matches!(format, 10 | 11 | 28 | 29 | 35 | 49 | 61 | 87 | 91)
}

fn input_left(input: &Input) -> Option<Left> {
    match input {
        Input::Picture(_) | Input::Buffer(_, super::ShaderBuffer::Typed(_)) => None,
        other => super::render::input_left(other),
    }
}
