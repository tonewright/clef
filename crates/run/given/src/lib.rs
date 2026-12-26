// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a run of an ini's program is given: the variables somebody moves, and what the others of its load set hold; and
//! what it leaves them once it is at rest.

use fx_hash::{FxMap, FxSet};
use xxmi_logic::symbolic::Sym;
use xxmi_logic::{Diagram, Reach};

mod exported;
mod held;

pub use exported::{agreed, exported, fixed, settle_posts, starts, ITSELF};
pub use held::{given, rest};

/// What a resource holds, by the name each resource goes by across the load set.
pub type Holds = Diagram<String>;

/// What the others of a load set leave a program.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Given {
    /// What each variable another works out holds, by its name across the load set.
    pub variables: FxMap<String, Sym>,
    /// What each resource another fills holds.
    pub held: FxMap<String, Holds>,
    /// Where a variable another declares starts.
    pub starts: FxMap<String, f64>,
}

/// The variables somebody moves, and what each can hold.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Inputs {
    /// Each variable somebody moves, and the values it is known to hold.
    pub values: FxMap<String, Vec<f64>>,
    /// The variables whose [`Self::values`] are all they ever hold: an arm no state of them reaches is never run.
    pub closed: FxSet<String>,
    /// Detected and not kept: what is on screen this frame, which a key's `condition` asks and nobody chooses.
    pub watching: FxSet<String>,
    /// The variables the loader's own registry holds, which no ini decides.
    pub hosted: FxSet<String>,
    /// Counters, an animation's clock, and menu choices nothing drawn needs: a run at rest takes none of their steps,
    /// only a number written to one, and a frame worked out from `time` as it is at 0.
    pub resting: FxSet<String>,
    /// Set by the frame to two numbers or more, under what the frame moves and by no switch: the loader reads it in
    /// play, so a key's guard leaves it unjudged where it rests at one number.
    pub framed: FxSet<String>,
    /// Each copy, by the variable it copies: a copy of a switch is read as that switch; another stands in for what it
    /// copies, held as one except after a run that surely makes it.
    pub copies: FxMap<String, String>,
    /// Variables no line reads before writing them, which a run joins only where a line still to come reads them.
    pub scratch: FxSet<String>,
    /// Variables no line of the mod reads: a write of one changes nothing it draws.
    pub unread: FxSet<String>,
    /// Variables of another mod whose namespace an ini read beside declares: none takes what that ini works out for it.
    pub theirs: FxSet<String>,
    /// A resource bound under a test only partly of game state holds what the way that writes it gave it, as under one
    /// wholly of it: where a draw that test leaves unknown is read again.
    pub takes_written: bool,
}

impl Inputs {
    /// These with nothing said of a variable `names` does not hold, nor a copy of one it does.
    pub fn only(&self, names: &FxSet<&str>) -> Self {
        let copies: FxMap<String, String> = self.copies.iter().filter(|(name, _)| names.contains(name.as_str())).map(|(name, of)| (name.clone(), of.clone())).collect();
        let names: FxSet<&str> = names.iter().copied().chain(copies.values().map(String::as_str)).collect();
        let kept = |set: &FxSet<String>| set.iter().filter(|name| names.contains(name.as_str())).cloned().collect();
        let values = self.values.iter().filter(|(name, _)| names.contains(name.as_str())).map(|(name, values)| (name.clone(), values.clone())).collect();
        let (watching, hosted, resting, framed) = (kept(&self.watching), kept(&self.hosted), kept(&self.resting), kept(&self.framed));
        let (scratch, unread, theirs, closed) = (kept(&self.scratch), kept(&self.unread), kept(&self.theirs), kept(&self.closed));
        Self { values, closed, watching, hosted, resting, framed, copies, scratch, unread, theirs, takes_written: self.takes_written }
    }

    /// The values `name` holds, where somebody moves it and no registry does.
    pub fn switch(&self, name: &str) -> Option<&Vec<f64>> {
        self.values.get(name).filter(|_| !self.hosted.contains(name))
    }

    /// What `name` copies, where that is one [`Self::switch`] gives values for.
    pub fn switch_copied(&self, name: &str) -> Option<&String> {
        self.copies.get(name).filter(|source| self.switch(source).is_some())
    }

    /// The states the closed ones reach: an arm no state of them reaches, an `else` past every value a key cycles
    /// through, is never taken by the loader, and a run never forks on it.
    pub fn reach(&self) -> Reach {
        let whole = |values: &Vec<f64>| values.iter().map(|&v| (v.fract() == 0.0 && v.abs() < f64::from(i32::MAX)).then_some(v as i32)).collect::<Option<Vec<i32>>>();
        Reach::new(self.closed.iter().filter_map(|name| Some((name.clone(), whole(self.switch(name)?)?))))
    }
}
