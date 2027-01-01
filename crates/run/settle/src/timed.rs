// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A parameter of a mod's own shader that its `[Present]` moves as time passes: its runs, a pass's or a draw's, replayed with every part
//! drawn and nothing the mod watches for on screen, over frames of uneven length one of which draws nothing, and what the parameter holds read as
//! one rate, a count of frames or a frame's length. The same is asked at each value of a key it is worked out from.

use std::collections::{BTreeMap, BTreeSet};

use xxmi_answer::moving::Moving;
use xxmi_host::{Host, Scene};
use xxmi_logic::expr::Value;
use xxmi_program::Program;

use super::concrete::{column, ticked, Column, Frame, Listening, Ran};
use super::growth::{Grows, Lines, FRAMES_A_SECOND, LONGEST};
use super::lanes::{rows_of, runs, Replays};

/// What a parameter of a custom shader comes to as time passes.
#[derive(Debug, Clone, PartialEq)]
pub enum Timed {
    /// One number, once the mod has run for a while.
    Number(f64),
    Moving(Moving),
}

/// The parameters asked of a custom shader.
#[derive(Debug, Clone)]
pub struct Asked<'a> {
    /// Its section, as an answer names it.
    pub shader: &'a str,
    /// Whether its draws are asked about, and not its dispatches.
    pub drawn: bool,
    /// The part whose sections reach the runs asked about, or every run.
    pub part: Option<u32>,
    pub params: Vec<&'a str>,
}

// Uneven, so a count of frames is no rate of the clock's; whole in binary, so the clock adds no rounding of its own.
const STEPS: [f64; 5] = [4.0 / 256.0, 2.0 / 256.0, 3.0 / 256.0, LONGEST, 5.0 / 256.0];
// When the other replay starts, by the clock. A number that is not the same in both was caught from a frame of its own,
// as the first one's length is, and is none of the mod's.
const LATER: f64 = 0.5;
// The frames run before one is read: a value handed from variable to variable a frame late has arrived by then.
const SETTLING: usize = 16;
// The frames a law is read over, which meet each of the steps, the one that draws nothing left out.
const READ: usize = 8;
// The frame that draws nothing: what then jumps follows what was drawn, not the clock.
const AWAY: usize = SETTLING + READ / 2;
// Longer than any length of a frame a mod lets through.
const HITCH: f64 = 2.0;
// The last frame a law is read over.
const LAST: usize = SETTLING + READ - 1;
// A part's draw reads what `[Present]` left the frame before, and a parameter its section sets no more what another
// section left there the frame before that.
const LATE: usize = 3;
// The most replays one question is worth: each runs the whole mod for every frame above.
const REPLAYS: usize = 64;

// What is asked of one custom shader: where it is heard, the parameters first and then what moves them.
struct Ask {
    at: Listening,
    params: Vec<Param>,
    moved: Vec<u32>,
}

struct Param {
    // Its place among those asked.
    asked: usize,
    feeding: BTreeSet<u32>,
    name: u32,
}

// What is found of each parameter of each shader asked about.
type Found = Vec<Vec<Option<Timed>>>;

// A parameter still followed: the ask it is of, and its place there.
type Followed = (usize, usize);

impl Replays<'_> {
    /// Each parameter of each of `asked` of `programs[home]`, `parts` naming each part by section; `None` where it
    /// follows none of these, or what a player chooses moves it. All are heard in one replay, and in one more for each
    /// way the keys moving one of them stand together.
    pub fn timed(&self, home: usize, parts: &BTreeMap<String, u32>, asked: &[Asked<'_>]) -> Vec<Vec<Option<Timed>>> {
        let mut out: Found = asked.iter().map(|one| vec![None; one.params.len()]).collect();
        let untold = self.untold();
        let asks: Vec<(usize, Ask)> = asked.iter().enumerate().filter_map(|(k, one)| Some((k, self.ask((home, parts), one, &untold)?))).collect();
        if asks.is_empty() {
            return out;
        }
        let lines = Lines::of(self.inis(), &self.flows().flow);
        let frames = Frames::of(self, &lines, clock(0.0, STEPS));
        let every: Vec<&Ask> = asks.iter().map(|(_, ask)| ask).collect();
        for ((k, ask), ran) in asks.iter().zip(frames.run(&[], &every)) {
            if ran.iter().any(Option::is_some) {
                let heard: Vec<usize> = (0..ask.params.len()).collect();
                ask.params.iter().zip(frames.told(&ran, ask, &heard)).for_each(|(param, law)| out[*k][param.asked] = law);
            }
        }
        let found: Vec<&(usize, Ask)> = asks.iter().filter(|(k, _)| out[*k].iter().any(Option::is_some)).collect();
        if !found.is_empty() {
            let mut steps = STEPS;
            steps.reverse();
            let other = Frames::of(self, &lines, clock(LATER, steps));
            for ((k, ask), ran) in found.iter().zip(other.run(&[], &found.iter().map(|(_, ask)| ask).collect::<Vec<_>>())) {
                for (heard, param) in ask.params.iter().enumerate() {
                    let had = &mut out[*k][param.asked];
                    *had = had.take().filter(|had| law(&ran, heard, &other.clock).is_some_and(|law| had.is(&law)));
                }
            }
        }
        self.held_by_keys(&frames, &asks, &mut out);
        out
    }

    fn ask(&self, (home, parts): (usize, &BTreeMap<String, u32>), asked: &Asked<'_>, untold: &BTreeSet<u32>) -> Option<Ask> {
        let flows = self.flows();
        let flow = &flows.flow;
        let slot_of = |name: &str| std::iter::once(home).chain(0..self.programs.len()).find_map(|p| Some((p, *flows.params[p].get(&name.to_ascii_lowercase())?)));
        let (params, mut slots): (Vec<Param>, Vec<_>) = asked.params.iter().enumerate().filter_map(|(asked, name)| {
            let slot = slot_of(name)?;
            let name = flow.slot(slot);
            let feeding = flow.feeding(name);
            feeding.is_disjoint(untold).then_some((Param { asked, feeding, name }, slot))
        }).unzip();
        let moved: Vec<u32> = params.iter().flat_map(|param| &param.feeding).copied().collect::<BTreeSet<_>>().into_iter().collect();
        slots.extend(moved.iter().filter_map(|&name| flow.place(name)));
        let program = self.programs[home];
        let at = program.section(&asked.shader.to_ascii_lowercase())?;
        let at = Listening { program: home, lines: runs(&program.sections[at].body, asked.drawn), slots, under: asked.part.map(|part| rows_of(program, parts, part)) };
        (!params.is_empty()).then_some(Ask { at, params, moved })
    }

    // Takes back from `out` what does not stay so at every way the keys moving it stand together, the fewest ways first.
    fn held_by_keys(&self, frames: &Frames<'_>, asks: &[(usize, Ask)], out: &mut Found) {
        let keys = self.keyed();
        let mut groups: BTreeMap<Vec<u32>, Vec<Followed>> = BTreeMap::new();
        for (at, (k, ask)) in asks.iter().enumerate() {
            for (heard, param) in ask.params.iter().enumerate().filter(|(_, param)| out[*k][param.asked].is_some()) {
                let moving: Vec<u32> = keys.keys().filter(|key| param.feeding.contains(key)).copied().collect();
                if !moving.is_empty() {
                    groups.entry(moving).or_default().push((at, heard));
                }
            }
        }
        let ways = |moving: &[u32]| moving.iter().fold(1usize, |n, key| n.saturating_mul(keys[key].len()));
        let mut groups: Vec<(usize, Vec<u32>, Vec<Followed>)> = groups.into_iter().map(|(moving, followed)| (ways(&moving), moving, followed)).collect();
        groups.sort_by_key(|(ways, ..)| *ways);
        let mut left = REPLAYS;
        for (ways, moving, followed) in groups {
            if ways > left {
                followed.iter().for_each(|&(at, heard)| out[asks[at].0][asks[at].1.params[heard].asked] = None);
                continue;
            }
            left -= ways;
            let mut by_ask: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
            followed.iter().for_each(|&(at, heard)| by_ask.entry(at).or_default().push(heard));
            let listening: Vec<&Ask> = by_ask.keys().map(|&at| &asks[at].1).collect();
            for way in 0..ways {
                for ((&at, heard), ran) in by_ask.iter().zip(frames.run(&standing(&keys, &moving, way), &listening)) {
                    if ran.iter().all(Option::is_none) {
                        continue;
                    }
                    let (k, ask) = &asks[at];
                    for (&heard, law) in heard.iter().zip(frames.told(&ran, ask, heard)) {
                        let had = &mut out[*k][ask.params[heard].asked];
                        *had = had.take().filter(|had| law.as_ref() == Some(had));
                    }
                }
            }
        }
    }

    // Each variable a key steps through values, and those values.
    fn keyed(&self) -> BTreeMap<u32, Vec<f64>> {
        let mut out: BTreeMap<u32, Vec<f64>> = BTreeMap::new();
        for (p, program) in self.programs.iter().enumerate() {
            for (slot, values) in program.keys().iter().flat_map(|key| &key.lists) {
                let had = out.entry(self.flows().flow.slot((p, *slot))).or_default();
                had.extend(values);
                had.sort_by(f64::total_cmp);
                had.dedup();
            }
        }
        out
    }

    // What a player moves to values not known here: a choice saved that no key steps, one a key moves by what is no
    // number, and all a key's list writes.
    fn untold(&self) -> BTreeSet<u32> {
        let (flow, stepped) = (&self.flows().flow, self.keyed());
        let programs = || self.programs.iter().enumerate();
        let persist = programs().flat_map(|(p, program)| program.persist.iter().enumerate().filter(|(_, persist)| **persist).map(move |(slot, _)| (p, slot)));
        let mut out: BTreeSet<u32> = persist.map(|slot| flow.slot(slot)).filter(|slot| !stepped.contains_key(slot)).collect();
        for (p, key) in programs().flat_map(|(p, program)| program.keys().iter().map(move |key| (p, key))) {
            out.extend(key.unread.iter().map(|(slot, _)| flow.slot((p, *slot))));
            let here = key.runs.iter().flatten().map(|&at| (p, at));
            let away = key.away.iter().flatten().flat_map(|name| programs().filter_map(move |(p, program)| Some((p, program.section(&name.to_ascii_lowercase())?))));
            here.chain(away).for_each(|section| out.extend(flow.written(section)));
        }
        out
    }
}

// What each of the keys `moving` holds in the `way`th way they stand together.
fn standing(keys: &BTreeMap<u32, Vec<f64>>, moving: &[u32], mut way: usize) -> Vec<(u32, f64)> {
    let mut each = |key: &u32| {
        let values = &keys[key];
        let value = values[way % values.len()];
        way /= values.len();
        (*key, value)
    };
    moving.iter().map(&mut each).collect()
}

// The frames every question is replayed over, each at its time, and the mod as it stands in each.
struct Frames<'r> {
    replays: &'r Replays<'r>,
    clock: Vec<f64>,
    drawn: Vec<Scene<'r>>,
    columns: Vec<Vec<Column>>,
    sections: [Vec<(usize, usize, bool)>; 2],
    lines: &'r Lines<'r>,
}

impl<'r> Frames<'r> {
    fn of(replays: &'r Replays<'r>, lines: &'r Lines<'r>, clock: Vec<f64>) -> Self {
        let programs = replays.programs;
        let [drawn, blank] = [Scene::undetected, Scene::blank].map(|scene| programs.iter().map(|program| scene(replays.framework, program)).collect::<Vec<Scene>>());
        let hosts = [&drawn, &blank].map(|scenes| hosts(scenes));
        let still = hosts.each_ref().map(|hosts| programs.iter().zip(hosts).map(|(program, host)| column(programs, program, *host)).collect::<Vec<Column>>());
        let sections = hosts.each_ref().map(|hosts| xxmi_host::order(programs, hosts, false));
        let columns = clock.iter().enumerate().map(|(frame, &time)| still[away(frame)].iter().zip(programs).map(|(column, program)| at_time(column, program, time)).collect()).collect();
        Frames { replays, clock, drawn, columns, sections, lines }
    }

    // What each of `asks` hears, each variable `pins` names held at its value.
    fn run(&self, pins: &[(u32, f64)], asks: &[&Ask]) -> Vec<Ran> {
        let programs = self.replays.programs;
        let mut pinned = vec![BTreeMap::new(); programs.len()];
        for &(name, value) in pins {
            if let Some((p, slot)) = self.replays.flows().flow.place(name) {
                pinned[p].insert(programs[p].index.names[slot].clone(), value);
            }
        }
        let frames: Vec<Frame> = self.columns.iter().enumerate().map(|(frame, columns)| Frame { columns: columns.iter().collect(), sections: self.sections[away(frame)].clone() }).collect();
        let listening: Vec<Listening> = asks.iter().map(|ask| ask.at.clone()).collect();
        ticked(self.replays.wired(), programs, &hosts(&self.drawn), (&frames, &pinned.iter().collect::<Vec<_>>()), &listening)
    }

    // What the parameters `heard` of `ask` follow in `ran`, and go on following past its frames.
    fn told(&self, ran: &Ran, ask: &Ask, heard: &[usize]) -> Vec<Option<Timed>> {
        let found: Vec<Option<Timed>> = heard.iter().map(|&at| followed(ran, at, &self.clock)).collect();
        if found.iter().all(Option::is_none) {
            return found;
        }
        let moves: BTreeMap<u32, Grows> = ask.moved.iter().enumerate().map(|(at, &name)| (name, grows(ran, ask.params.len() + at, &self.clock))).collect();
        let mut reading = self.lines.reading(&moves, self.clock[LAST]);
        let holds = |(at, law): (&usize, Option<Timed>)| law.filter(|law| reading.hold(ask.params[*at].name, law.grows(&self.clock)));
        heard.iter().zip(found).map(holds).collect()
    }
}

fn hosts<'s>(scenes: &'s [Scene]) -> Vec<&'s dyn Host> {
    scenes.iter().map(|scene| scene as &dyn Host).collect()
}

fn away(frame: usize) -> usize {
    usize::from(frame == AWAY)
}

impl Timed {
    // Whether two replays tell one law: where a clock a mod adds up starts is when its first frame came.
    fn is(&self, other: &Timed) -> bool {
        match (self, other) {
            (Timed::Moving(Moving::Clock { scale, .. }), Timed::Moving(Moving::Clock { scale: other, .. })) => near(*scale, *other),
            _ => self == other,
        }
    }

    fn grows(&self, clock: &[f64]) -> Grows {
        match *self {
            Timed::Number(n) => Grows::still(Some(n)),
            Timed::Moving(Moving::Clock { scale, plus }) => Grows { value: Some(scale * clock[LAST] + plus), rate: Some(scale) },
            Timed::Moving(Moving::Frames(by)) => Grows { value: Some(by * LAST as f64), rate: Some(by * FRAMES_A_SECOND) },
            Timed::Moving(Moving::Step { .. }) => Grows::still(None),
        }
    }
}

fn grows(ran: &Ran, heard: usize, clock: &[f64]) -> Grows {
    let value = |frame: usize| match ran[frame].as_ref().map(|values| values[heard]) {
        Some(Value::Num(n)) => Some(n),
        _ => None,
    };
    if (SETTLING..=LAST).filter(|&frame| frame != AWAY).all(|frame| value(frame).is_none()) {
        return Grows::still(None);
    }
    let moves = law(ran, heard, clock).map(|law| law.grows(clock).rate);
    Grows { value: value(LAST), rate: moves.flatten() }
}

fn clock(from: f64, steps: [f64; 5]) -> Vec<f64> {
    let (mut now, mut out) = (from, vec![from]);
    for frame in 1..SETTLING + READ + 1 + LATE {
        now += if frame == SETTLING + READ { HITCH } else { steps[frame % steps.len()] };
        out.push(now);
    }
    out
}

fn at_time(column: &Column, program: &Program, time: f64) -> Column {
    let mut column = column.clone();
    if let Some(at) = program.index.atoms.iter().position(|atom| atom == "time") {
        column.iter_mut().flatten().for_each(|set| set[at] = Value::Num(time));
    }
    column
}

fn followed(ran: &Ran, heard: usize, clock: &[f64]) -> Option<Timed> {
    // A count is of the frames since the mod loaded, and a description has no word for one from elsewhere.
    law(ran, heard, clock).filter(|law| !matches!(law, Timed::Moving(Moving::Frames(by)) if counted(ran, heard).is_none_or(|from| (from - by * SETTLING as f64).abs() > by.abs() * LATE as f64)))
}

fn counted(ran: &Ran, heard: usize) -> Option<f64> {
    match ran[SETTLING].as_ref()?[heard] {
        Value::Num(n) => Some(n),
        Value::Unknown => None,
    }
}

fn law(ran: &Ran, heard: usize, clock: &[f64]) -> Option<Timed> {
    let all: Vec<(usize, f64)> = ran.iter().enumerate().skip(SETTLING).filter(|&(frame, _)| frame != AWAY).map(|(frame, values)| match values.as_ref()?[heard] {
        Value::Num(n) => Some((frame, n)),
        Value::Unknown => None,
    }).collect::<Option<_>>()?;
    let (held, after) = all.split_at(READ - 1);
    let ((first, from), (last, to)) = (held[0], held[held.len() - 1]);
    if all.iter().all(|&(_, value)| value == from) {
        return Some(Timed::Number(from));
    }
    let rate = |late: usize| {
        let scale = rounded((to - from) / (clock[last - late] - clock[first - late]));
        let plus = rounded(from - scale * clock[first - late]);
        held.iter().all(|&(frame, value)| near(value, scale * clock[frame - late] + plus)).then_some(Moving::Clock { scale, plus })
    };
    let count = || {
        let by = held[1].1 - from;
        (by.fract() == 0.0 && held.iter().all(|&(frame, value)| value == from + by * (frame - first) as f64)).then_some(Moving::Frames(by))
    };
    let step = |late: usize| {
        let length = |frame: usize| clock[frame - late] - clock[frame - late - 1];
        let scale = rounded(from / length(first));
        held.iter().all(|&(frame, value)| near(value, scale * length(frame))).then(|| {
            let most = after[late].1;
            Moving::Step { scale, most: (!near(most, scale * HITCH)).then_some(rounded(most)) }
        })
    };
    (0..LATE).find_map(rate).or_else(count).or_else(|| (0..LATE).find_map(step)).map(Timed::Moving)
}

// The loader holds its variables in single precision, whose rounding a rate worked out of many frames carries.
fn rounded(value: f64) -> f64 {
    (value * 1e5).round() / 1e5 + 0.0
}

// Single precision holds some seven digits, and a sum over these frames loses two.
const ROUNDING: f64 = 1e-5;

fn near(value: f64, other: f64) -> bool {
    (value - other).abs() <= ROUNDING * (1.0 + value.abs())
}
