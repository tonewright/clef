// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The scene a program is run in: a mod on screen under a framework, as the [`Host`] the run asks.

use serde::{Deserialize, Serialize};

use xxmi_framework_table::{Framework, Importer, Merger, Writes};
use xxmi_syntax::namespace::within;

use xxmi_program::{Program, Role};

use super::Host;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Drawn<'s> {
    Shown,
    Watching,
    Nothing,
    Only(&'s std::collections::BTreeSet<String>),
}

/// The ini params that weigh a pass's keys: key 0's by its lane of `t120`, as `index * 4 + lane`, the next key's `step`
/// lanes on; `within` where only the section naming the pass's shader states them, so another's are another pass's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Weighs {
    pub first: u32,
    pub step: u32,
    pub within: bool,
}

impl Weighs {
    /// The lane that weighs `key`.
    pub fn lane(self, key: u32) -> u32 {
        self.first.saturating_add(key.saturating_mul(self.step))
    }

    /// The key the ini param `param` (`x88`) weighs.
    pub fn key(self, param: &str) -> Option<u32> {
        let past = xxmi_syntax::ini_param_lane(param.as_bytes())?.checked_sub(self.first)?;
        past.is_multiple_of(self.step).then(|| past / self.step)
    }
}

/// A mod on screen under a loader that works: registered, its resources created, no cursor over it. A constant
/// buffer and `time` are unknown; an override that only watches may or may not draw.
#[derive(Debug, Clone, Copy)]
pub struct Scene<'f> {
    framework: &'f Framework,
    slot: Option<f64>,
    drawn: Drawn<'f>,
    lanes: &'f [(String, Weighs)],
}

impl<'f> Scene<'f> {
    /// The scene a description is of when nothing is known of the program: drawn, in no slot.
    pub fn at_rest(framework: &'f Framework) -> Self {
        Self { framework, slot: None, drawn: Drawn::Shown, lanes: &[] }
    }

    /// [`Self::at_rest`] with each ini param one of `lanes`, each by the section naming its shader, lowercased, gives a
    /// key weighing that key, the nearest of them where several do.
    pub fn laned(framework: &'f Framework, lanes: &'f [(String, Weighs)]) -> Self {
        Self { lanes, ..Self::at_rest(framework) }
    }

    /// The scene `program` is drawn in: in the manager slot it declares, so a guard on it holds.
    ///
    /// Left unknown, such a guard runs both ways and leaves every flag inside it unknown.
    pub fn drawing(framework: &'f Framework, program: &Program) -> Self {
        let slot = framework.libraries.iter().find_map(|l| l.slot.as_ref()).and_then(|slot| program.declared(slot.declared));
        Self { framework, slot, drawn: Drawn::Shown, lanes: &[] }
    }

    /// [`Self::drawing`] with nothing a watching override looks for on screen.
    pub fn undetected(framework: &'f Framework, program: &Program) -> Self {
        Self { drawn: Drawn::Watching, ..Self::drawing(framework, program) }
    }

    /// [`Self::drawing`] with the overrides named in `seen` on screen and no other: what a scene shows the game draws
    /// of some of the meshes a mod watches for ([`Program::sections_of`]).
    pub fn sighted(framework: &'f Framework, program: &Program, seen: &'f std::collections::BTreeSet<String>) -> Self {
        Self { drawn: Drawn::Only(seen), ..Self::drawing(framework, program) }
    }

    /// [`Self::drawing`] with no override drawn at all.
    pub fn blank(framework: &'f Framework, program: &Program) -> Self {
        Self { drawn: Drawn::Nothing, ..Self::drawing(framework, program) }
    }
}

impl Host for Scene<'_> {
    fn variable(&self, name: &str) -> Option<f64> {
        if let Some((namespace, rest)) = xxmi_syntax::namespace::of_variable(name) {
            let manager = self.framework.libraries.iter().find(|l| within(namespace, l.namespace)).and_then(|l| l.slot.as_ref());
            if manager.is_some_and(|slot| rest == slot.active) {
                return self.slot;
            }
        }
        self.framework.constants.iter().find(|(constant, _)| *constant == name).map(|(_, value)| *value)
    }

    fn atom(&self, name: &str) -> Option<f64> {
        match name {
            "null" => Some(0.0),
            // The model walks a part's colour pass, whose `o0` is the game's target: none of the mod's resources, and
            // not null, which names a pass drawing depth alone, a shadow's.
            "o0" => Some(xxmi_program::Program::BOUND_TARGET),
            "cursor_x" | "cursor_y" | "cursor_screen_x" | "cursor_screen_y" => Some(-1.0),
            "res_width" | "window_width" => Some(1920.0),
            "res_height" | "window_height" => Some(1080.0),
            _ if xxmi_syntax::is_resource(name) => Some(1.0),
            _ => None,
        }
    }

    fn raises_first(&self) -> bool {
        matches!(self.drawn, Drawn::Only(_))
    }

    fn drawn(&self, section: &str, shows: bool) -> Option<bool> {
        match self.drawn {
            Drawn::Nothing => Some(false),
            Drawn::Watching => Some(shows),
            Drawn::Shown => shows.then_some(true),
            Drawn::Only(seen) => Some(seen.contains(section)),
        }
    }

    fn registry(&self, name: &str) -> bool {
        self.framework.owns(name)
    }

    fn enabled(&self, name: &str) -> bool {
        self.framework.enabled.is_some_and(|flag| xxmi_syntax::namespace::bare(name).trim_start_matches('$') == flag)
    }

    fn writes(&self, name: &str) -> Option<Writes> {
        if let Some(param) = xxmi_program::parameter_of(name) {
            let by = self.lanes.iter().filter(|(_, weighs)| !weighs.within).filter_map(|(_, weighs)| Some((weighs.first, weighs.key(param)?)));
            return by.max_by_key(|&(first, _)| first).map(|(_, key)| Writes::Lane(key));
        }
        self.framework.drives.iter().find(|(written, _)| *written == name).map(|(_, writes)| *writes)
    }

    fn weighs(&self, section: &str, name: &str) -> Option<u32> {
        let (_, weighs) = self.lanes.iter().find(|(within, weighs)| weighs.within && within == section)?;
        weighs.key(xxmi_program::parameter_of(name)?)
    }

    fn importer(&self, pass: &str, register: u32) -> Option<Importer> {
        let (pass, _) = self.framework.importer_pass(pass)?;
        self.framework.importers.iter().find(|p| p.register == register && p.names.contains(&pass)).map(|p| p.reads)
    }

    fn sheet(&self, pass: &str, register: u32) -> Option<Role> {
        let (_, list) = self.framework.list_of(pass)?;
        list.reads.iter().find(|(at, _)| *at == register).map(|(_, role)| *role)
    }

    fn sets(&self, pass: &str) -> Option<(&'static str, &'static [Role])> {
        let (library, list) = self.framework.list_of(pass)?;
        (!list.sets.is_empty()).then_some((library.namespace, list.sets))
    }

    fn sets_at(&self, pass: &str) -> &'static [u32] {
        self.framework.list_of(pass).map_or(&[], |(_, list)| list.at)
    }

    fn role(&self, namespace: &str, spelled: &str) -> Option<Role> {
        self.framework.role_of(namespace, spelled)
    }

    fn dresses(&self) -> bool {
        self.framework.dresses
    }

    fn composites(&self, pass: &str) -> Option<&'static str> {
        self.framework.composites.iter().find(|c| c.list == pass).map(|c| c.opacity)
    }

    fn merger(&self) -> Option<&Merger> {
        self.framework.merger.as_ref()
    }

    fn framework(&self) -> Option<&Framework> {
        Some(self.framework)
    }
}
