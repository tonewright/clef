// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Each thing a mod is asked, and how it is answered.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock, PoisonError};

use key_chord::Key;
use crate::replay::{Control, Kept, Sequence, State};
use xxmi_host::Scene;
use xxmi_program::Program;
use xxmi_settle::{Click, Named};
use xxmi_world::Asking;

use serde::{Deserialize, Serialize};

use crate::{answer, Ask, Mod, Read, Refused, Whose};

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

/// What each run of key presses leaves after each press, every run from the mod at rest with the model drawn.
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
    /// The mod at rest, before any press.
    pub start: State,
    /// By run, what each press left.
    pub runs: Vec<Vec<State>>,
}

impl Mod {
    /// The original inputs selected by an ask, in request order and with the loader's path spelling.
    /// Fails for a missing or borrowed path, exactly as a whole read does.
    pub fn sources(&self, paths: &[&str]) -> Result<Vec<&crate::Ini>, Refused> {
        Ok(self.places(paths)?.into_iter().map(|at| &self.gathered.inis()[at]).collect())
    }

    pub(crate) fn places(&self, inis: &[&str]) -> Result<Vec<usize>, Refused> {
        let own = |path: &&str| self.gathered.place(path).filter(|&at| self.gathered.inis()[at].whose == Whose::Own);
        inis.iter().map(|path| own(path).ok_or_else(|| Refused::NotHere(path.to_string()))).collect()
    }

    fn whole(&self, inis: &[&str], asking: &Asking<'_>) -> Result<(Read, Vec<Program>), Refused> {
        let read = self.gathered.together(&self.places(inis)?, asking, &self.worked);
        let xxmi_ini::Together { draws, keys, programs, variables, menus, tagged } = read;
        let stated = programs.iter().zip(&menus).map(|(program, menu)| xxmi_stated::stated(self.gathered.framework(), program, menu)).collect();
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
        let (_, programs) = self.whole(inis, &trial)?;
        let asked = trial.asked();
        asking.keep(asked.clone());
        Ok(self.keep(places, programs, asked))
    }

    fn keep(&self, places: Vec<usize>, programs: Vec<Program>, asked: crate::Asked) -> Arc<Kept> {
        let loaded = places.iter().map(|&at| self.gathered.inis()[at].path.clone()).collect();
        let kept = Arc::new(Kept { framework: self.gathered.framework(), loaded, programs, others: OnceLock::new(), asked });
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
        of.keep(of.places(self.inis)?, programs, asked);
        Ok(read)
    }
}

impl Sealed for Draws<'_> {
    fn spelled(&self) -> Vec<u8> {
        packed(&("Draws", self))
    }
}

impl Ask for Draws<'_> {
    type Said = Vec<answer::draws::Draws>;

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
    type Said = answer::draws::Draws;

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
        let facts = asking.facts(xxmi_program::foreseen(&programs, gathered.framework().tags()));
        let program = programs.into_iter().next().unwrap_or_default().seeing(facts);
        let scene = Scene::drawing(gathered.framework(), &program);
        let lines = xxmi_syntax::draw_line_numbers(text);
        let shape = xxmi_ini::shape(gathered.framework(), text);
        let drawn = |state: &BTreeMap<String, f64>| {
            let settled = xxmi_settle::settle(&program, &scene, state);
            let ran = |call: &answer::call::DrawCall| {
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
        let controls = of.controls_for(self.inis, asking)?;
        crate::replay::clicks(&controls.iter().collect::<Vec<_>>(), self.clicks).ok_or(Refused::TooLarge)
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
        let controls = of.controls_for(self.inis, asking)?;
        let Some(start) = Sequence::start(&controls.iter().collect::<Vec<&Control>>()) else {
            return if controls.is_empty() { Ok(Presses { start: State::default(), runs: self.runs.iter().map(|run| vec![State::default(); run.len()]).collect() }) } else { Err(Refused::TooLarge) };
        };
        let run = |chords: &Vec<Key>| -> Option<Vec<State>> {
            let mut now = start.clone();
            chords.iter().map(|&key| now.press(key, self.guarding).cloned()).collect()
        };
        Ok(Presses { start: start.state().clone(), runs: self.runs.iter().map(run).collect::<Option<_>>().ok_or(Refused::TooLarge)? })
    }
}

impl Mod {
    /// Return the whole answer and controls from the same world, reusing stored answers without running the draws.
    /// Fails for paths outside this mod or when reading the selection exceeds its work limit.
    pub fn interactive(&self, whole: &Whole<'_>, world: &dyn crate::World, store: Option<&dyn crate::Store>) -> Result<(crate::Answer<Read>, Vec<Control>), Refused> {
        let answer = match store {
            Some(store) => self.ask_kept(whole, world, store)?,
            None => self.ask(whole, world)?,
        };
        let places = self.places(whole.inis)?;
        let saved = self.wholes.lock().unwrap_or_else(PoisonError::into_inner).get(&places).cloned();
        let set = match saved.filter(|s| s.asked == answer.asked) {
            Some(set) => set,
            None => {
                let replay = Asking::new(world);
                replay.keep(answer.asked.clone());
                let programs = xxmi_gathered::bounded(|| self.gathered.linked(&places, &replay)).ok_or(Refused::TooLarge)?;
                self.keep(places.clone(), programs, answer.asked.clone())
            }
        };
        Ok((answer, self.controls(&places, &set)?))
    }

    fn controls(&self, places: &[usize], set: &Arc<Kept>) -> Result<Vec<Control>, Refused> {
        if set.others.get().is_none() {
            let others = xxmi_gathered::bounded(|| self.gathered.others(places)).ok_or(Refused::TooLarge)?;
            set.others.get_or_init(|| others);
        }
        Ok((0..places.len()).map(|at| Control { set: Arc::clone(set), at }).collect())
    }

    fn controls_for(&self, inis: &[&str], asking: &Asking<'_>) -> Result<Vec<Control>, Refused> {
        self.controls(&self.places(inis)?, &self.kept(inis, asking)?)
    }
}
