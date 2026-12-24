// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What every way to a pass of the mod's own says when it draws, read whole: its two stages, each register and each
//! parameter by condition, and what of it no description states.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use xxmi_blend::{Blend, Factors, Target};
use xxmi_eval::{Conditions, Host, Run};
use xxmi_logic::diagram::Union;
use xxmi_logic::{Condition, Rows};
use xxmi_syntax::Stage;

use super::rowed::{grouped, rowed, Left};
use super::{Beside, Input, Outside, Param, Refused, Shaded};

pub(super) struct Whole {
    pub(super) section: String,
    pub(super) vertex: String,
    pub(super) pixel: String,
    pub(super) when: Condition,
    pub(super) inputs: Vec<(String, Rows<Input>)>,
    pub(super) params: Vec<(String, Rows<Param>)>,
    pub(super) left: Vec<(String, Left)>,
}

pub(super) type InputLeft = fn(&Input) -> Option<Left>;

pub(super) fn whole(runs: &[Run], (conditions, host): (&Conditions, &dyn Host), beside: &Beside, (targets, input_left): (&[u32], InputLeft)) -> Result<Whole, Refused> {
    let read: Vec<(Shaded, Outside, &Run)> = runs.iter().map(|run| super::read(run, conditions, host, beside, (&Default::default(), &[]), (&[], &[], &[])).filter(|(shaded, _)| shaded.ships()).map(|(shaded, outside)| (shaded, outside, run))).collect::<Option<_>>().ok_or(Refused::Stages)?;
    let (first, ..) = read.first().ok_or(Refused::Unreached)?;
    let (Some(vertex), Some(pixel)) = (first.vertex.clone(), first.pixel.clone()) else { return Err(Refused::Stages) };
    let mut left = BTreeMap::new();
    let (mut inputs, mut params) = (BTreeMap::new(), BTreeMap::new());
    let mut ways = Vec::with_capacity(read.len());
    for (at, (shaded, outside, run)) in read.iter().enumerate() {
        stated((shaded, targets), run)?;
        ways.push(conditions.condition(&run.when));
        for (register, why) in outside {
            inputs.remove(register);
            left.entry(register.clone()).or_insert(*why);
        }
        grouped(&mut inputs, &mut left, (at, &run.when), shaded.inputs.iter().map(|(key, value)| (key, value, None)), input_left);
        let rows = shaded.params.iter().flat_map(|(key, rows)| rows.rows().iter().map(move |(holds, value)| (key, value, Some(holds).filter(|holds| !holds.is_always()))));
        grouped(&mut params, &mut left, (at, &run.when), rows, param_left);
    }
    let set: BTreeSet<&String> = runs.iter().flat_map(|run| &run.shaders).map(|s| s.program).chain([super::HOME]).flat_map(|program| beside.set_in(program)).collect();
    for lane in set {
        let everywhere = read.iter().all(|(shaded, ..)| shaded.params.iter().any(|(key, _)| key == lane));
        if !everywhere && !left.contains_key(lane) {
            params.remove(lane);
            left.insert(lane.clone(), Left::Unset);
        }
    }
    let any = |at: &mut dyn Iterator<Item = &Condition>| Condition::of(&at.map(Condition::meaning).collect::<Union>().whole());
    let when = any(&mut ways.iter());
    let mut built: HashMap<Vec<usize>, Condition> = HashMap::new();
    let mut holds = |at: &[usize]| match at.len() == ways.len() {
        true => when.clone(),
        false => built.entry(at.to_vec()).or_insert_with(|| any(&mut at.iter().map(|&way| &ways[way]))).clone(),
    };
    let inputs = rowed(inputs, &mut left, &mut holds);
    let params = rowed(params, &mut left, &mut holds);
    Ok(Whole { section: first.section.clone(), vertex, pixel, when, inputs, params, left: left.into_iter().collect() })
}

fn param_left(param: &Param) -> Option<Left> {
    matches!(param, Param::Unknown).then_some(Left::Unread)
}

pub(super) fn declared(resource: &xxmi_program::Resource) -> Result<([u32; 2], u32), Refused> {
    let side = |said: &Option<String>| said.as_deref().and_then(|side| side.parse().ok()).filter(|side| (1..=MAX_SIDE).contains(side)).ok_or_else(|| Refused::Size(said.clone().unwrap_or_default()));
    let format = resource.format.clone().unwrap_or_default();
    let known = xxmi_syntax::expr::dxgi_format(format.as_bytes()).filter(|&known| known != 0 && xxmi_syntax::expr::dxgi_name(known).is_some()).ok_or_else(|| Refused::Format(format.clone()))?;
    Ok(([side(&resource.width)?, side(&resource.height)?], known))
}

fn stated((shaded, targets): (&Shaded, &[u32]), run: &Run) -> Result<(), Refused> {
    if let Some(stage) = other_stage(run) {
        return Err(Refused::Stage(stage));
    }
    for shader in &run.shaders {
        for (key, value) in shader.settings.iter().filter(|(key, _)| Target::of(key, "blend").is_some() || Target::of(key, "alpha").is_some()) {
            if Factors::read(value.trim()).is_none_or(|factors| Blend::of(&factors).is_some()) {
                return Err(Refused::Blends(format!("{} = {}", key.trim(), value.trim())));
            }
        }
    }
    if let Some(bits) = shaded.write.and_then(|write| targets.iter().filter_map(|&n| write.get(n as usize).copied()).find(|bits| *bits != 0xF)) {
        return Err(Refused::Masked(bits));
    }
    match shaded.unstated.iter().find(|line| line.split_once(" = ").is_none_or(|(key, _)| Target::of(key, "alpha").is_none())) {
        Some(line) => Err(Refused::States(line.clone())),
        None => Ok(()),
    }
}

pub(super) fn other_stage(run: &Run) -> Option<String> {
    let other = |key: &str| Stage::keyed(key).is_some_and(|stage| !matches!(stage, Stage::Vertex | Stage::Pixel));
    let named = run.shaders.iter().flat_map(|shader| &shader.settings).find(|(key, value)| other(key) && !value.trim().eq_ignore_ascii_case("null"));
    named.map(|(key, _)| key.to_ascii_lowercase())
}

/// The longest side of a texture a render draws into: the device's limit for a 2D texture.
pub const MAX_SIDE: u32 = 16384;
