// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Each thing a mod is asked, and how it is answered.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, PoisonError};

use key_chord::Key;
use xxmi_eval::{Program, Scene, Taken};
use xxmi_press::Loaded;
use xxmi_settle::{Click, Named};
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
    pub(crate) fn of(loaded: &Loaded) -> State {
        State { values: loaded.held(), stepped: loaded.stepped.clone() }
    }
}

/// What clicks and presses are asked of, kept from a [`Whole`] with the questions it rests on.
#[derive(Debug)]
pub(crate) struct Kept {
    pub(crate) programs: Vec<Program>,
    pub(crate) keys: Vec<BTreeMap<String, Vec<Taken>>>,
    pub(crate) asked: Asked,
}

impl Mod {
    pub(crate) fn places(&self, inis: &[&str]) -> Result<Vec<usize>, Refused> {
        let own = |path: &&str| self.gathered.place(path).filter(|&at| self.gathered.inis()[at].whose == Whose::Own);
        inis.iter().map(|path| own(path).ok_or_else(|| Refused::NotHere(path.to_string()))).collect()
    }

    fn whole(&self, inis: &[&str], asking: &Asking<'_>) -> Result<(Read, Vec<Program>), Refused> {
        let read = self.gathered.together(&self.places(inis)?, asking, &self.worked);
        let xxmi_ini::Together { draws, keys, programs, variables, menus, tagged } = read;
        let stated = programs.iter().zip(&menus).map(|(program, menu)| Stated::of(self.gathered.framework(), program, menu)).collect();
        Ok((Read { draws, keys, stated, menus, variables, tagged }, programs))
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
        Ok(of.gathered.draws(&of.places(self.inis)?, asking, &of.worked))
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
        let gathered = &of.gathered;
        let (text, programs) = (&gathered.inis()[at].text, gathered.programs(&[at]));
        let facts = asking.facts(xxmi_program::foreseen(&programs, xxmi_eval::filters(Some(gathered.framework()))));
        let program = programs.into_iter().next().unwrap_or_default().seeing(facts);
        let scene = Scene::drawing(gathered.framework(), &program);
        let lines = xxmi_ini::draw_line_numbers(text);
        let shape = xxmi_ini::shape(gathered.framework(), text);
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
        Ok(crate::replay::clicked(of.gathered.framework(), &programs, self.clicks))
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
        let places = of.places(self.inis)?;
        let controls = of.controls_for(self.inis, asking)?;
        let parts: Vec<_> = places.iter().zip(&controls).map(|(&at, control)| crate::Participant {
            loaded: &of.gathered.inis()[at].path, path: of.gathered.under(at), control,
        }).collect();
        let start = crate::Sequence::start(&parts);
        let run = |chords: &Vec<Key>| {
            let mut now = start.clone();
            chords.iter().map(|&key| now.press(key, self.guarding)).collect()
        };
        Ok(Presses { start: start.state(), runs: self.runs.iter().map(run).collect() })
    }
}

impl Mod {
    /// Return the whole answer and controls from the same world, reusing stored answers without running the draws.
    /// Fails for paths outside this mod or when reading the selection exceeds its work limit.
    pub fn interactive(&self, whole: &Whole<'_>, world: &dyn crate::World, store: Option<&dyn crate::Store>) -> Result<(crate::Answer<Read>, Vec<crate::Control>), Refused> {
        let answer = match store {
            Some(store) => self.ask_kept(whole, world, store)?,
            None => self.ask(whole, world)?,
        };
        let places = self.places(whole.inis)?;
        let saved = self.wholes.lock().unwrap_or_else(PoisonError::into_inner).get(&places).cloned();
        let set = match saved.filter(|s| s.asked == answer.asked) {
            Some(set) => set,
            None => {
                let programs = xxmi_gathered::bounded(|| self.gathered.linked(&places, &Asking::new(world))).ok_or(Refused::TooLarge)?;
                self.keep(places, Kept { programs, keys: answer.said.keys.clone(), asked: answer.asked.clone() })
            }
        };
        let controls = (0..set.programs.len()).map(|at| crate::Control { set: set.clone(), at }).collect();
        Ok((answer, controls))
    }

    fn controls_for(&self, inis: &[&str], asking: &Asking<'_>) -> Result<Vec<crate::Control>, Refused> {
        let set = self.kept(inis, asking)?;
        Ok((0..inis.len()).map(|at| crate::Control { set: set.clone(), at }).collect())
    }

    /// Retain the controls for a later replay across several selections, in request order.
    /// Fails for unknown or lent paths or when the work limit is exceeded.
    pub fn controls(&self, inis: &[&str], world: &dyn crate::World) -> Result<crate::Answer<Vec<crate::Control>>, Refused> {
        let asking = Asking::new(world);
        let said = xxmi_gathered::bounded(|| self.controls_for(inis, &asking)).ok_or(Refused::TooLarge)??;
        Ok(crate::Answer { said, asked: asking.asked() })
    }
}
