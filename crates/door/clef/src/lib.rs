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
//! let hat = Mod::open(&xxmi_frameworks::WWMI, vec![Ini::own(r"Mods\Hat\mod.ini", ini)]);
//!
//! let whole = hat.ask(&Whole { inis: &[r"Mods\Hat\mod.ini"] }, &Silent)?;
//! let call = &whole.said.draws[0].calls[0];
//! assert_eq!(call.condition.variables(), ["hat"]);
//! assert!(whole.asked.is_empty(), "nothing in it tests what the game draws");
//! # Ok::<(), clef::NotHere>(())
//! ```

mod asks;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use xxmi_eval::load_set::Worked;
use xxmi_gathered::Gathered;

pub use asks::{Clicked, Draws, Held, Pressed, Presses, Shape, State, Whole};
pub use xxmi_facts::{Bound, Range, Seen, Texture};
pub use xxmi_framework_table::Framework;
pub use xxmi_gathered::{Ini, Whose};
pub use xxmi_host::Weighs;
pub use xxmi_ini::Together as Read;
pub use xxmi_key::Key;
pub use xxmi_rest::{Holds, Layer, Places, Stream};
pub use xxmi_settle::{Click, Named};
pub use xxmi_world::{Asked, Buffer, Laying, Question, Reply, Replying, Silent, World};

/// What an answer is made of.
pub mod answer {
    pub use xxmi_eval::{Menu, Program, Taken, Value};
    pub use xxmi_ini::{Condition, DrawCall, Draws};
    pub use xxmi_kinds::Variable;
}

/// A mod, open: its inis read once, and what its asks worked out for each other.
#[derive(Debug)]
pub struct Mod {
    gathered: Gathered,
    worked: Worked,
    wholes: Mutex<BTreeMap<Vec<usize>, Arc<asks::Kept>>>,
}

/// What an ask was answered.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer<T> {
    /// The answer.
    pub said: T,
    /// Every question it rests on, with the reply given. It holds for as long as each is replied the same.
    pub asked: Asked,
}

/// An ask named an ini that is none of the mod's own, by this path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotHere(pub String);

impl std::fmt::Display for NotHere {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} is no ini of the mod", self.0)
    }
}

impl std::error::Error for NotHere {}

/// Something a mod is asked. Those there are: [`Whole`], [`Draws`], [`Shape`], [`Held`], [`Clicked`], [`Pressed`].
pub trait Ask: asks::Sealed {
    /// What it is answered.
    type Said;

    #[doc(hidden)]
    fn said(&self, call: asks::Call<'_>) -> Result<Self::Said, NotHere>;
}

impl Mod {
    /// Opens a mod made for `framework` from every ini of it, in any order, with those of other mods it may use and what
    /// stands for mods that are not here ([`Ini::lent`], [`Ini::stating`]). Each path is given once.
    ///
    /// Nothing is run until something is asked. An ini that does not read as the loader reads one opens all the same: a
    /// line the loader refuses is refused, and the rest stands.
    pub fn open(framework: &'static Framework, inis: Vec<Ini>) -> Mod {
        Mod { gathered: Gathered::of(framework, inis), worked: Worked::keeping(), wholes: Mutex::default() }
    }

    /// Asks the mod `ask`, asking `world` what its inis cannot say.
    ///
    /// Asks may run side by side, and what one works out the next takes. The work spreads over the hands its thread was
    /// lent, and the answer is the same at any number of them.
    ///
    /// # Errors
    ///
    /// [`NotHere`] where `ask` names an ini that is none of the mod's own.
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
    /// let own = Mod::open(&xxmi_frameworks::WWMI, vec![Ini::own(r"Mods\A\mod.ini", ini)]);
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
    /// # Ok::<(), clef::NotHere>(())
    /// ```
    pub fn ask<A: Ask>(&self, ask: &A, world: &dyn World) -> Result<Answer<A::Said>, NotHere> {
        let asking = xxmi_world::Asking::new(world);
        let said = ask.said(asks::Call { of: self, asking: &asking })?;
        Ok(Answer { said, asked: asking.asked() })
    }

    /// The namespaces none of its inis declares that the mod names, each with the variables read in it, and those a
    /// resource or a list is named in, a lent ini's among them: what may be lent or stated for it. One lent may want
    /// more, so a mod is opened again with it until nothing is wanted that can be found.
    pub fn wants(&self) -> BTreeMap<String, BTreeSet<String>> {
        self.gathered.wants()
    }

    /// Lets go of what its asks worked out, where the mod is kept open and nothing more is asked for now.
    pub fn forget(&mut self) {
        self.worked.forget();
        self.wholes = Mutex::default();
    }
}
