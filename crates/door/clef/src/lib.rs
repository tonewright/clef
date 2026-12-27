// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an XXMI mod's inis do, in every state of the mod's switches at once.
//!
//! A mod is opened from all of its inis, then asked. What the inis cannot say is asked of a [`World`], and every answer
//! comes with the questions it rests on: the same inis and the same replies give the same answer, on any machine.
//!
//! ```
//! use clef::{Ini, Mod, Silent, Whole};
//!
//! let ini = "[Constants]\nglobal persist $hat = 1\n[KeyHat]\nkey = H\ntype = cycle\n$hat = 0,1\n\
//!     [TextureOverrideComponent0]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 900\n\
//!     if $hat == 1\n    drawindexed = 900, 0, 0\nendif\n";
//! let hat = Mod::open(&xxmi_frameworks::WWMI, vec![Ini::own(r"Mods\Hat\mod.ini", ini)])?;
//!
//! let whole = hat.ask(&Whole { inis: &[r"Mods\Hat\mod.ini"] }, &Silent)?;
//! let call = &whole.said.draws[0].calls[0];
//! assert_eq!(call.condition.variables(), ["hat"]);
//! assert!(whole.asked.is_empty(), "nothing in it tests what the game draws");
//! # Ok::<(), clef::Refused>(())
//! ```

mod asks;
mod kept;
mod replay;
mod probe;
pub use probe::Probe;

pub use replay::{clicks, Control, Participant, Sequence, State};

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use xxmi_eval::load_set::Worked;
use xxmi_gathered::{bounded, Gathered};

pub use asks::{Clicked, Draws, Held, Pressed, Presses, Shape, Whole};
pub use xxmi_facts::{Bound, Range, Seen, Texture};
pub use xxmi_framework_table::Framework;
pub use xxmi_gathered::{wanted, Ini, Wanted, Whose};
pub use xxmi_host::Weighs;
pub use kept::{Store, READING};
pub use key_chord::Key;
pub use xxmi_rest::{Holds, Layer, Places, Stream};
pub use xxmi_settle::{Click, Named};
pub use xxmi_stated::{KeySection, Stated};
pub use xxmi_world::{Asked, Buffer, Laying, Question, Reply, Replying, Silent, World};

/// What an answer is made of.
pub mod answer {
    pub use xxmi_answer::*;
    pub use xxmi_answer::call::DrawCall;
    pub use xxmi_answer::draws::Draws;
    pub use xxmi_answer::key::Taken;
    pub use xxmi_answer::menu::Menu;
    pub use xxmi_answer::variable::Variable;
    pub use xxmi_logic::expr::Value;
    pub use xxmi_logic::{Condition, Diagram, Rows};
}

/// A mod, open: its inis read once, and what its asks worked out for each other.
#[derive(Debug)]
pub struct Mod {
    gathered: Gathered,
    worked: Worked,
    wholes: Mutex<BTreeMap<Vec<usize>, Arc<replay::Kept>>>,
    digest: kept::Digest,
}

/// What [`Whole`] is answered, by ini where a list is.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Read {
    /// What each ini draws and wears.
    pub draws: Vec<answer::Draws>,
    /// Each position of each `[Key*]`, by lowercased section, where one is not always taken or runs a list.
    pub keys: Vec<BTreeMap<String, Vec<answer::Taken>>>,
    /// What each ini states that no run of it says.
    pub stated: Vec<Stated>,
    /// Every variable of the mod, a detected one's default at rest.
    pub variables: Vec<answer::Variable>,
    /// The menu the mod draws itself, a button at a time.
    pub menus: Vec<answer::Menu>,
    /// Each texture an ini, or one read beside it, tags by hash, at each register it tests the tag at.
    pub tagged: BTreeSet<(u32, u32)>,
}

/// What an ask was answered.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer<T> {
    /// The answer.
    pub said: T,
    /// Every question it rests on, with the reply given. It holds for as long as each is replied the same.
    pub asked: Asked,
}

/// Why a mod is not opened or an ask has no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// It names an ini that is none of the mod's own, by this path.
    NotHere(String),
    /// Its inis, or those they are read beside, ask for more work than any real mod comes near: deeper nesting, more
    /// statements run, or draws joined under a condition larger than is worked out. The count is the same on every
    /// machine.
    TooLarge,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotHere(path) => write!(f, "{path} is no ini of the mod"),
            Self::TooLarge => write!(f, "the mod's inis ask for more work than is done for one mod"),
        }
    }
}

impl std::error::Error for Refused {}

/// Something a mod is asked. Those there are: [`Whole`], [`Draws`], [`Shape`], [`Held`], [`Clicked`], [`Pressed`].
pub trait Ask: asks::Sealed {
    /// What it is answered.
    type Said;

    #[doc(hidden)]
    fn said(&self, call: asks::Call<'_>) -> Result<Self::Said, Refused>;
}

impl Mod {
    /// Opens a mod made for `framework` from every ini of it, in any order, with those of other mods it may use and what
    /// stands for mods that are not here ([`Ini::lent`], [`Ini::stating`]). Each path is given once.
    ///
    /// Nothing is run until something is asked. An ini that does not read as the loader reads one opens all the same: a
    /// line the loader refuses is refused, and the rest stands.
    ///
    /// # Errors
    ///
    /// [`Refused::TooLarge`] where reading how the inis stand to each other already asks for more work than is done for
    /// one mod.
    pub fn open(framework: &'static Framework, inis: Vec<Ini>) -> Result<Mod, Refused> {
        let gathered = Gathered::open(framework, inis).ok_or(Refused::TooLarge)?;
        Ok(Mod { gathered, worked: Worked::keeping(), wholes: Mutex::default(), digest: kept::Digest::new() })
    }

    /// Asks the mod `ask`, asking `world` what its inis cannot say.
    ///
    /// Asks may run side by side, and what one works out the next takes. The work spreads over the hands its thread was
    /// lent, and the answer is the same at any number of them.
    ///
    /// # Errors
    ///
    /// [`Refused::NotHere`] where `ask` names an ini that is none of the mod's own, [`Refused::TooLarge`] where the inis
    /// ask for more work than is done for one mod. A condition alone too large to follow refuses nothing: it reads as
    /// unknown, and the answer names where it stands.
    ///
    /// # Examples
    ///
    /// A test of the game's texture is asked of the world, and the answer says so.
    ///
    /// ```
    /// use clef::{Draws, Ini, Mod, Question, Reply, Replying};
    ///
    /// let ini = "[TextureOverrideComponent0]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 900\n\
    ///     if ps-t1->format == 98\n    drawindexed = 900, 0, 0\nendif\n";
    /// let own = Mod::open(&xxmi_frameworks::WWMI, vec![Ini::own(r"Mods\A\mod.ini", ini)])?;
    /// let draws = |format| {
    ///     let world = Replying(move |question: &Question| match question {
    ///         Question::Texture { register: 1, .. } => Reply::Texture(clef::Texture { binds: true, shifted: false, format: Some(format) }),
    ///         _ => Reply::Unknown,
    ///     });
    ///     own.ask(&Draws { inis: &[r"Mods\A\mod.ini"] }, &world)
    /// };
    /// let part = Question::Texture { part: (Some(0), Some(900)), register: 1 };
    /// assert!(draws(98)?.asked.contains_key(&part));
    /// assert!(draws(98)?.said[0].calls[0].condition.is_always());
    /// assert!(draws(71)?.said[0].calls[0].condition.is_never());
    /// # Ok::<(), clef::Refused>(())
    /// ```
    pub fn ask<A: Ask<Said: Send> + Sync>(&self, ask: &A, world: &dyn World) -> Result<Answer<A::Said>, Refused> {
        let asking = xxmi_world::Asking::new(world);
        let said = self.said(ask, &asking)?;
        Ok(Answer { said, asked: asking.asked() })
    }

    fn said<A: Ask<Said: Send> + Sync>(&self, ask: &A, asking: &xxmi_world::Asking<'_>) -> Result<A::Said, Refused> {
        bounded(|| ask.said(asks::Call { of: self, asking })).ok_or(Refused::TooLarge)?
    }

    /// The inis lent to the mod that ask for more work than is done for one, by their paths: each is read for the
    /// variables it declares and nothing else.
    pub fn cut(&self) -> &[String] {
        self.gathered.cut()
    }

    /// The namespaces none of its inis declares that the mod names, and how: what may be lent or stated for it. One lent
    /// may want more, so a mod is opened again with it until nothing is wanted that can be found.
    pub fn wants(&self) -> BTreeMap<String, Wanted> {
        self.gathered.wants()
    }

    /// Lets go of what its asks worked out, where the mod is kept open and nothing more is asked for now.
    pub fn forget(&mut self) {
        self.worked.forget();
        self.wholes = Mutex::default();
    }
}
