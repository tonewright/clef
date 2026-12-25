// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Each thing a mod is asked, and how it is answered.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, PoisonError};

use xxmi_eval::{Host, Program, Scene, Taken};
use xxmi_key::Key;
use xxmi_press::Loaded;
use xxmi_settle::{Click, Named};
use xxmi_syntax::link::walked;
use xxmi_world::{Asked, Asking};

use serde::{Deserialize, Serialize};

use crate::{answer, Ask, Mod, Read, Refused, Stated, Whose};

pub trait Sealed {
    // What a kept answer is named by, beside the inis.
    fn spelled(&self) -> Vec<u8>;
}

fn packed(ask: &(impl Serialize + ?Sized)) -> Vec<u8> {
    packed::pack(ask).expect("an ask's lists know their lengths")
}

pub struct Call<'a> {
    pub(crate) of: &'a Mod,
    pub(crate) asking: &'a Asking<'a>,
}

/// Everything these inis of the mod do, by their paths, read as the loader loads them beside the mod's others: what each
/// draws and wears, its keys, its menu and every variable. Answered in the order they are named.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Whole<'a> {
    pub inis: &'a [&'a str],
}

/// What these inis draw, as [`Whole`] says it, without the work the keys and menus take: for one more of the pipelines
/// the game draws a part with.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Draws<'a> {
    pub inis: &'a [&'a str],
}

/// What this ini declares to draw, with no condition worked out: every call, texture and removal reads as always, and a
/// draw whose range a variable gives is left out.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Shape<'a> {
    pub ini: &'a str,
}

/// Which calls this ini, run alone, draws once it rests with some variables held: for each state, places among [`Shape`]'s
/// calls. A call drawn either way through something unknown is one.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Held<'a> {
    pub ini: &'a str,
    /// By state, each variable held, by the name a [`Whole`]'s conditions give it; one of no such name holds nothing.
    pub states: &'a [BTreeMap<String, f64>],
}

/// What clicks on a menu leave, each taken from rest: what every variable holds before the last place is clicked and
/// after, by ini; none where the inis never rest.
#[derive(Debug, Serialize)]
pub struct Clicked<'a> {
    pub inis: &'a [&'a str],
    pub clicks: &'a [Click<'a>],
}

/// What each run of key presses leaves after each press, every run from the mod as declared.
#[derive(Debug, Serialize)]
pub struct Pressed<'a> {
    pub inis: &'a [&'a str],
    pub runs: &'a [Vec<Key>],
    /// The variables whose guards are held to: a key a guard on any other keeps back is taken.
    pub guarding: &'a BTreeSet<String>,
}

/// What [`Pressed`] is answered.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Presses {
    /// The mod as declared, before any press.
    pub start: State,
    /// By run, what each press left.
    pub runs: Vec<Vec<State>>,
}

/// What a mod's keys left.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct State {
    /// What each variable the keys move holds.
    pub values: BTreeMap<String, f64>,
    /// How many key sections the last press stepped each variable it wrote with.
    pub stepped: BTreeMap<String, usize>,
}

impl State {
    fn of(loaded: &Loaded) -> State {
        State { values: loaded.held(), stepped: loaded.stepped.clone() }
    }
}

/// What clicks and presses are asked of, kept from a [`Whole`] with the questions it rests on.
#[derive(Debug)]
pub(crate) struct Kept {
    programs: Vec<Program>,
    keys: Vec<BTreeMap<String, Vec<Taken>>>,
    asked: Asked,
}

type Inis<'a> = &'a [(&'a str, &'a str)];

impl Mod {
    fn places(&self, inis: &[&str]) -> Result<Vec<usize>, Refused> {
        let own = |path: &&str| self.gathered.place(path).filter(|&at| self.gathered.inis()[at].whose == Whose::Own);
        inis.iter().map(|path| own(path).ok_or_else(|| Refused::NotHere(path.to_string()))).collect()
    }

    fn texts(&self, places: &[usize]) -> Vec<(&str, &str)> {
        places.iter().map(|&at| &self.gathered.inis()[at]).map(|ini| (ini.path.as_str(), ini.text.as_str())).collect()
    }

    // The loader's order decides which of two inis' names wins, and the answers go back in the order they were asked in.
    fn loaded<T>(&self, inis: &[&str], read: impl FnOnce(&[usize], Inis, Inis) -> T) -> Result<T, Refused> {
        let places = self.places(inis)?;
        let mut own = places.clone();
        own.sort_by_cached_key(|&at| (walked(&self.gathered.inis()[at].path), at));
        own.dedup();
        let order: Vec<usize> = places.iter().filter_map(|at| own.iter().position(|one| one == at)).collect();
        Ok(read(&order, &self.texts(&own), &self.texts(&self.gathered.around(&own))))
    }
}

impl Mod {
    fn whole(&self, inis: &[&str], asking: &Asking<'_>) -> Result<(Read, Vec<Program>), Refused> {
        let Mod { gathered, worked, .. } = self;
        self.loaded(inis, |order, own, beside| {
            let named = |path: &str, variable: &str| gathered.named(path, variable);
            let read = xxmi_ini::read_together_named(gathered.framework(), &gathered.beside(), (own, beside), (asking, gathered.drawn()), &named, worked, &gathered.theirs());
            let xxmi_ini::Together { draws, keys, programs, variables, menus, tagged } = read;
            let stated = programs.iter().zip(&menus).map(|(program, menu)| Stated::of(gathered.framework(), program, menu)).collect();
            let read = Read { draws: as_asked(order, draws), keys: as_asked(order, keys), stated: as_asked(order, stated), menus: as_asked(order, menus), variables, tagged };
            (read, as_asked(order, programs))
        })
    }

    // What was kept answers another world too, where that one replies to each of its questions the same.
    fn kept(&self, inis: &[&str], asking: &Asking<'_>) -> Result<Arc<Kept>, Refused> {
        let places = self.places(inis)?;
        let kept = self.wholes.lock().unwrap_or_else(PoisonError::into_inner).get(&places).cloned();
        let trial = asking.trial();
        if let Some(kept) = kept.filter(|kept| kept.asked.iter().all(|(question, reply)| trial.reply(question.clone()) == *reply)) {
            asking.keep(trial.asked());
            return Ok(kept);
        }
        let trial = asking.trial();
        let (Read { keys, .. }, programs) = self.whole(inis, &trial)?;
        let asked = trial.asked();
        asking.keep(asked.clone());
        Ok(self.keep(places, Kept { programs, keys, asked }))
    }

    fn keep(&self, places: Vec<usize>, kept: Kept) -> Arc<Kept> {
        let kept = Arc::new(kept);
        self.wholes.lock().unwrap_or_else(PoisonError::into_inner).insert(places, Arc::clone(&kept));
        kept
    }
}

fn as_asked<T: Clone>(order: &[usize], read: Vec<T>) -> Vec<T> {
    let mut read: Vec<Option<T>> = read.into_iter().map(Some).collect();
    let mut out: Vec<T> = Vec::with_capacity(order.len());
    for at in order {
        let one = read[*at].take().or_else(|| Some(out[order.iter().position(|earlier| earlier == at)?].clone()));
        out.extend(one);
    }
    out
}

impl Sealed for Whole<'_> {
    fn spelled(&self) -> Vec<u8> {
        packed(&("Whole", self))
    }
}

impl Ask for Whole<'_> {
    type Said = Read;

    fn said(&self, Call { of, asking }: Call<'_>) -> Result<Self::Said, Refused> {
        let trial = asking.trial();
        let (read, programs) = of.whole(self.inis, &trial)?;
        let asked = trial.asked();
        asking.keep(asked.clone());
        of.keep(of.places(self.inis)?, Kept { programs, keys: read.keys.clone(), asked });
        Ok(read)
    }
}

impl Sealed for Draws<'_> {
    fn spelled(&self) -> Vec<u8> {
        packed(&("Draws", self))
    }
}

impl Ask for Draws<'_> {
    type Said = Vec<answer::Draws>;

    fn said(&self, Call { of, asking }: Call<'_>) -> Result<Self::Said, Refused> {
        let Mod { gathered, worked, .. } = of;
        of.loaded(self.inis, |order, own, beside| {
            let named = |path: &str, variable: &str| gathered.named(path, variable);
            as_asked(order, xxmi_ini::draws_together_named(gathered.framework(), &gathered.beside(), (own, beside), (asking, gathered.drawn()), &named, worked, &gathered.theirs()))
        })
    }
}

impl Sealed for Shape<'_> {
    fn spelled(&self) -> Vec<u8> {
        packed(&("Shape", self))
    }
}

impl Ask for Shape<'_> {
    type Said = answer::Draws;

    fn said(&self, Call { of, .. }: Call<'_>) -> Result<Self::Said, Refused> {
        let at = of.places(&[self.ini])?[0];
        Ok(xxmi_ini::shape(of.gathered.framework(), &of.gathered.inis()[at].text))
    }
}

impl Sealed for Held<'_> {
    fn spelled(&self) -> Vec<u8> {
        packed(&("Held", self))
    }
}

impl Ask for Held<'_> {
    type Said = Vec<BTreeSet<usize>>;

    fn said(&self, Call { of, asking }: Call<'_>) -> Result<Self::Said, Refused> {
        let at = of.places(&[self.ini])?[0];
        let (gathered, inis) = (&of.gathered, of.texts(&[at]));
        let programs = vec![Program::read_beside(&gathered.beside(), &inis).remove(0).renamed(&|variable| gathered.named(inis[0].0, variable))];
        let facts = asking.facts(xxmi_program::foreseen(&programs, xxmi_eval::filters(Some(gathered.framework()))));
        let program = programs.into_iter().next().unwrap_or_default().seeing(facts);
        let scene = Scene::drawing(gathered.framework(), &program);
        let lines = xxmi_ini::draw_line_numbers(inis[0].1);
        let shape = xxmi_ini::shape(gathered.framework(), inis[0].1);
        let drawn = |state: &BTreeMap<String, f64>| {
            let settled = xxmi_settle::settle(&program, &scene, state);
            let ran = |call: &answer::DrawCall| {
                let sections = shape.parts.iter().filter(|(_, part)| **part == call.component);
                let at: Vec<usize> = call.ordinal.iter().chain(&call.ordinals).filter_map(|o| lines.get(*o).copied()).collect();
                sections.flat_map(|(section, _)| at.iter().map(move |line| (section, *line))).any(|(section, line)| settled.ran(section, line))
            };
            shape.calls.iter().enumerate().filter(|(_, call)| ran(call)).map(|(k, _)| k).collect()
        };
        Ok(self.states.iter().map(drawn).collect())
    }
}

impl Sealed for Clicked<'_> {
    fn spelled(&self) -> Vec<u8> {
        packed(&("Clicked", self))
    }
}

impl Ask for Clicked<'_> {
    type Said = Vec<Option<[Named; 2]>>;

    fn said(&self, Call { of, asking }: Call<'_>) -> Result<Self::Said, Refused> {
        let kept = of.kept(self.inis, asking)?;
        let programs: Vec<&Program> = kept.programs.iter().collect();
        let scenes: Vec<Scene> = programs.iter().map(|program| Scene::drawing(of.gathered.framework(), program)).collect();
        let hosts: Vec<&dyn Host> = scenes.iter().map(|scene| scene as &dyn Host).collect();
        let pressed: Vec<Vec<usize>> = programs.iter().map(|program| xxmi_press::clicked(program)).collect();
        Ok(xxmi_settle::clicked(&programs, &hosts, &pressed, self.clicks))
    }
}

impl Sealed for Pressed<'_> {
    fn spelled(&self) -> Vec<u8> {
        packed(&("Pressed", self))
    }
}

impl Ask for Pressed<'_> {
    type Said = Presses;

    fn said(&self, Call { of, asking }: Call<'_>) -> Result<Self::Said, Refused> {
        let (places, kept) = (of.places(self.inis)?, of.kept(self.inis, asking)?);
        let inis: Vec<xxmi_press::Ini> = places.iter().zip(&kept.programs).map(|(&at, program)| xxmi_press::Ini { loaded: &of.gathered.inis()[at].path, path: of.gathered.under(at), program }).collect();
        let taken: Vec<_> = kept.keys.iter().collect();
        let start = Loaded::declared(&inis, &taken);
        let run = |chords: &Vec<Key>| {
            let mut now = start.clone();
            let mut press = |chord: &Key| {
                xxmi_press::pressed(&inis, &taken, *chord, &mut now, &|variable| !self.guarding.contains(variable));
                State::of(&now)
            };
            chords.iter().map(&mut press).collect()
        };
        Ok(Presses { start: State::of(&start), runs: self.runs.iter().map(run).collect() })
    }
}
